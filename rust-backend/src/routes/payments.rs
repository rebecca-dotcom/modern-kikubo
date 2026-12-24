// routes/payments.rs — Mobile Money payments through Pesapal (test environment).

use actix_web::{web, HttpResponse};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};
use std::sync::Mutex;
use uuid::Uuid;

use crate::{
    config::Settings,
    email,
    errors::AppError,
    middleware::auth::AuthUser,
    models::order::CreateOrderInput,
};

const PESAPAL_BASE: &str = "https://cybqa.pesapal.com/pesapalv3/api";

struct CachedToken {
    token:  String,
    expiry: chrono::DateTime<chrono::Utc>,
}

static TOKEN_CACHE: Mutex<Option<CachedToken>> = Mutex::new(None);
static IPN_ID:      Mutex<Option<String>>      = Mutex::new(None);

#[derive(Deserialize)]
struct TokenResponse {
    token:       String,
    #[serde(rename = "expiryDate")]
    expiry_date: String,
}

#[derive(Deserialize)]
struct IpnResponse {
    ipn_id: String,
}

#[derive(Deserialize)]
struct OrderResponse {
    redirect_url:       String,
    order_tracking_id:  String,
}

#[derive(Deserialize)]
struct StatusResponse {
    payment_status_description: String,
}

#[derive(Serialize)]
struct OrderRequest<'a> {
    id:               &'a str,
    currency:         &'static str,
    amount:           i32,
    description:      &'static str,
    callback_url:     String,
    notification_id:  String,
    billing_address:  BillingAddress,
}

#[derive(Serialize)]
struct BillingAddress {
    phone_number:  String,
    email_address: String,
    first_name:    String,
    last_name:     String,
}

// Pesapal access token, cached until it expires.
async fn get_token(settings: &Settings) -> Result<String, AppError> {
    {
        let cache = TOKEN_CACHE.lock().unwrap();
        if let Some(ref c) = *cache {
            if c.expiry > chrono::Utc::now() + chrono::Duration::seconds(60) {
                return Ok(c.token.clone());
            }
        }
    }

    let resp = Client::new()
        .post(format!("{}/Auth/RequestToken", PESAPAL_BASE))
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .json(&serde_json::json!({
            "consumer_key":    settings.pesapal_consumer_key,
            "consumer_secret": settings.pesapal_consumer_secret,
        }))
        .send().await.map_err(|e| AppError::Internal(e.to_string()))?
        .json::<TokenResponse>().await.map_err(|e| AppError::Internal(e.to_string()))?;

    let expiry = chrono::DateTime::parse_from_rfc3339(&resp.expiry_date)
        .map(|dt| dt.with_timezone(&chrono::Utc))
        .unwrap_or_else(|_| chrono::Utc::now() + chrono::Duration::minutes(4));

    *TOKEN_CACHE.lock().unwrap() = Some(CachedToken { token: resp.token.clone(), expiry });
    Ok(resp.token)
}

// Registers the address Pesapal notifies.
async fn get_ipn_id(token: &str, settings: &Settings) -> Result<String, AppError> {
    {
        let cache = IPN_ID.lock().unwrap();
        if let Some(ref id) = *cache {
            return Ok(id.clone());
        }
    }

    let resp = Client::new()
        .post(format!("{}/URLSetup/RegisterIPN", PESAPAL_BASE))
        .header("Authorization", format!("Bearer {}", token))
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .json(&serde_json::json!({
            "url":                    format!("{}/payment/callback", settings.client_url),
            "ipn_notification_type":  "GET",
        }))
        .send().await.map_err(|e| AppError::Internal(e.to_string()))?
        .json::<IpnResponse>().await.map_err(|e| AppError::Internal(e.to_string()))?;

    *IPN_ID.lock().unwrap() = Some(resp.ipn_id.clone());
    Ok(resp.ipn_id)
}

// Creates the order and returns the Pesapal payment page.
pub async fn initiate(
    pool:     web::Data<PgPool>,
    settings: web::Data<Settings>,
    auth:     AuthUser,
    body:     web::Json<CreateOrderInput>,
) -> Result<HttpResponse, AppError> {
    // Seller and prices come from the database, never from the browser,
    // so a buyer cannot change what they pay.
    let mut vendor_id = String::new();
    let mut amount: i32 = 5000; // delivery fee in UGX
    let mut lines: Vec<(&str, i32, i32)> = Vec::new(); // (product, quantity, price)
    for item in &body.items {
        let row = sqlx::query(
            r#"SELECT "vendorId", price FROM "Product" WHERE id = $1 AND "isAvailable" = true"#,
        )
        .bind(&item.product_id)
        .fetch_optional(pool.as_ref()).await?
        .ok_or_else(|| AppError::BadRequest("This item is no longer available".to_string()))?;

        let seller: String = row.get("vendorId");
        if !vendor_id.is_empty() && vendor_id != seller {
            return Err(AppError::BadRequest("One order can only have one seller".to_string()));
        }
        if item.quantity < 1 || item.quantity > 100 {
            return Err(AppError::BadRequest("Invalid quantity".to_string()));
        }
        vendor_id = seller;
        let price: i32 = row.get("price");
        amount += price * item.quantity;
        lines.push((item.product_id.as_str(), item.quantity, price));
    }
    if lines.is_empty() {
        return Err(AppError::BadRequest("The order has no items".to_string()));
    }

    // Save the order first, then ask Pesapal for a payment page.
    let order_id = Uuid::new_v4().to_string();
    sqlx::query(
        r#"INSERT INTO "Order" (id, "buyerId", "vendorId", "totalAmount", "deliveryAddress", status)
           VALUES ($1, $2, $3, $4, $5, 'PENDING'::"OrderStatus")"#,
    )
    .bind(&order_id)
    .bind(&auth.id)
    .bind(&vendor_id)
    .bind(amount)
    .bind(&body.delivery_address)
    .execute(pool.as_ref()).await?;

    for &(product_id, quantity, price) in &lines {
        let item_id = Uuid::new_v4().to_string();
        sqlx::query(
            r#"INSERT INTO "OrderItem" (id, "orderId", "productId", quantity, price)
               VALUES ($1, $2, $3, $4, $5)"#,
        )
        .bind(&item_id)
        .bind(&order_id)
        .bind(product_id)
        .bind(quantity)
        .bind(price)
        .execute(pool.as_ref()).await?;
    }

    let buyer = sqlx::query(
        r#"SELECT name, email FROM "User" WHERE id = $1"#,
    )
    .bind(&auth.id)
    .fetch_one(pool.as_ref()).await?;

    let buyer_name: String  = buyer.get("name");
    let buyer_email: String = buyer.get("email");

    let token  = get_token(&settings).await?;
    let ipn_id = get_ipn_id(&token, &settings).await?;

    let parts: Vec<&str> = buyer_name.splitn(2, ' ').collect();
    let first_name = parts.first().unwrap_or(&"Buyer").to_string();
    let last_name  = parts.get(1).unwrap_or(&"").to_string();

    let pesapal = Client::new()
        .post(format!("{}/Transactions/SubmitOrderRequest", PESAPAL_BASE))
        .header("Authorization", format!("Bearer {}", token))
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .json(&OrderRequest {
            id:              &order_id,
            currency:        "UGX",
            amount,
            description:     "Modern Kikubo order",
            callback_url:    format!("{}/payment/callback", settings.client_url),
            notification_id: ipn_id,
            billing_address: BillingAddress {
                phone_number:  body.phone.clone(),
                email_address: buyer_email.clone(),
                first_name,
                last_name,
            },
        })
        .send().await.map_err(|e| AppError::Internal(e.to_string()))?
        .json::<OrderResponse>().await.map_err(|e| AppError::Internal(e.to_string()))?;

    // Fetch vendor info for the notification email.
    let vendor_row = sqlx::query(
        r#"SELECT u.name, u.email FROM "Vendor" v JOIN "User" u ON u.id = v."userId" WHERE v.id = $1"#,
    )
    .bind(&vendor_id)
    .fetch_optional(pool.as_ref()).await?;

    // Send order confirmation email (fire-and-forget — don't block the response).
    let item_titles: Vec<String> = body.items.iter()
        .map(|i| format!("{} × {}", i.quantity, i.product_id))
        .collect();
    {
        let settings_clone = settings.as_ref().clone();
        let email_to   = buyer_email.clone();
        let name_clone = buyer_name.clone();
        let oid        = order_id.clone();
        let addr       = body.delivery_address.clone();
        let amt        = amount;
        let titles     = item_titles.clone();
        tokio::spawn(async move {
            email::send_order_confirmation(
                &settings_clone, &email_to, &name_clone,
                &oid, amt, &titles, &addr,
            ).await;
        });
    }

    // Notify vendor of the new order (fire-and-forget).
    if let Some(v) = vendor_row {
        let settings_clone  = settings.as_ref().clone();
        let vendor_name: String  = v.get("name");
        let vendor_email: String = v.get("email");
        let oid   = order_id.clone();
        let buyer = buyer_name.clone();
        let addr  = body.delivery_address.clone();
        let amt   = amount;
        let titles = item_titles.clone();
        tokio::spawn(async move {
            email::send_vendor_new_order(
                &settings_clone, &vendor_email, &vendor_name,
                &oid, &buyer, amt, &titles, &addr,
            ).await;
        });
    }

    let method = if body.network.to_uppercase() == "AIRTEL" { "AIRTEL" } else { "MTN" };
    let pay_id = Uuid::new_v4().to_string();
    sqlx::query(
        r#"INSERT INTO "Payment" (id, "orderId", amount, method, status, reference)
           VALUES ($1, $2, $3, $4::"PayMethod", 'PENDING'::"PayStatus", $5)"#,
    )
    .bind(&pay_id)
    .bind(&order_id)
    .bind(amount)
    .bind(method)
    .bind(&pesapal.order_tracking_id)
    .execute(pool.as_ref()).await?;

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "redirect_url": pesapal.redirect_url,
        "orderId":      order_id,
    })))
}

// Asks Pesapal for the result and updates the order.
pub async fn verify(
    pool:     web::Data<PgPool>,
    settings: web::Data<Settings>,
    path:     web::Path<String>,
    _auth:    AuthUser,
) -> Result<HttpResponse, AppError> {
    let tracking_id = path.into_inner();
    let token = get_token(&settings).await?;

    let status = Client::new()
        .get(format!(
            "{}/Transactions/GetTransactionStatus?orderTrackingId={}",
            PESAPAL_BASE, tracking_id
        ))
        .header("Authorization", format!("Bearer {}", token))
        .header("Accept", "application/json")
        .send().await.map_err(|e| AppError::Internal(e.to_string()))?
        .json::<StatusResponse>().await.map_err(|e| AppError::Internal(e.to_string()))?;

    match status.payment_status_description.as_str() {
        "Completed" => {
            sqlx::query(
                r#"UPDATE "Payment" SET status = 'SUCCESS'::"PayStatus" WHERE reference = $1"#,
            )
            .bind(&tracking_id)
            .execute(pool.as_ref()).await?;

            sqlx::query(
                r#"UPDATE "Order" SET status = 'PAID'::"OrderStatus"
                   WHERE id = (SELECT "orderId" FROM "Payment" WHERE reference = $1)"#,
            )
            .bind(&tracking_id)
            .execute(pool.as_ref()).await?;

            // Send payment confirmed email (fire-and-forget).
            let buyer = sqlx::query(
                r#"SELECT u.name, u.email, o.id as order_id, o."totalAmount" as amount
                   FROM "User" u
                   JOIN "Order" o ON o."buyerId" = u.id
                   JOIN "Payment" p ON p."orderId" = o.id
                   WHERE p.reference = $1 LIMIT 1"#,
            )
            .bind(&tracking_id)
            .fetch_optional(pool.as_ref()).await?;

            if let Some(b) = buyer {
                let settings_clone = settings.as_ref().clone();
                let name:  String = b.get("name");
                let email: String = b.get("email");
                let oid:   String = b.get("order_id");
                let amt:   i32    = b.get("amount");
                tokio::spawn(async move {
                    crate::email::send_payment_confirmed(
                        &settings_clone, &email, &name, &oid, amt,
                    ).await;
                });
            }

            Ok(HttpResponse::Ok().json(serde_json::json!({ "status": "successful" })))
        }
        "Failed" => {
            sqlx::query(
                r#"UPDATE "Payment" SET status = 'FAILED'::"PayStatus" WHERE reference = $1"#,
            )
            .bind(&tracking_id)
            .execute(pool.as_ref()).await?;
            Ok(HttpResponse::Ok().json(serde_json::json!({ "status": "failed" })))
        }
        _ => Ok(HttpResponse::Ok().json(serde_json::json!({ "status": "pending" }))),
    }
}
