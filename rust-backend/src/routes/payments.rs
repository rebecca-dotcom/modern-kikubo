// routes/payments.rs — Pesapal v3 payment integration (Rust)
//
// Three-step flow:
//   1. POST /api/payments/initiate
//      Buyer triggers checkout → we save an Order → authenticate with Pesapal
//      → submit the order → Pesapal returns a redirect_url for their hosted
//      Mobile Money checkout page (MTN or Airtel Uganda).
//
//   2. Browser redirect
//      Buyer is forwarded to Pesapal's page and completes payment.
//
//   3. GET /api/payments/verify/:tracking_id
//      Frontend calls this after Pesapal redirects back to /payment/callback.
//      We ask Pesapal for the definitive status and update Order + Payment records.
//
// All outbound HTTP calls use reqwest with async/await.
// The Pesapal access token and IPN id are cached in Mutex<Option<_>>
// shared across requests within the same process.

use actix_web::{web, HttpResponse};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use sqlx::PgPool;
use std::sync::Mutex;
use uuid::Uuid;

use crate::{
    config::Settings,
    errors::AppError,
    middleware::auth::AuthUser,
    models::order::CreateOrderInput,
};

const PESAPAL_BASE: &str = "https://cybqa.pesapal.com/pesapalv3/api";

// ── Token cache ───────────────────────────────────────────────────────────────

/// Cached Pesapal access token to avoid re-authenticating on every request.
/// A multi-instance deployment would store this in Redis instead.
struct CachedToken {
    token:  String,
    expiry: chrono::DateTime<chrono::Utc>,
}

static TOKEN_CACHE: Mutex<Option<CachedToken>> = Mutex::new(None);
static IPN_ID:      Mutex<Option<String>>      = Mutex::new(None);

// ── Pesapal response shapes ───────────────────────────────────────────────────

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

// ── Pesapal request shapes ────────────────────────────────────────────────────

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

// ── Helpers ───────────────────────────────────────────────────────────────────

/// Returns a valid Pesapal access token, refreshing if expired.
/// Tokens last ~5 minutes; we subtract 60 s as a safety buffer.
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

/// Registers the payment callback URL with Pesapal as an IPN endpoint.
/// The returned ipn_id is included in every order submission.
/// Cached after the first call — the same URL is reused across all orders.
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

// ── Route handlers ────────────────────────────────────────────────────────────

/// POST /api/payments/initiate
/// Step 1: Creates the Order + OrderItems, then submits to Pesapal.
/// Returns redirect_url so the React frontend can send the buyer to checkout.
pub async fn initiate(
    pool:     web::Data<PgPool>,
    settings: web::Data<Settings>,
    auth:     AuthUser,
    body:     web::Json<CreateOrderInput>,
) -> Result<HttpResponse, AppError> {
    // Create the Order record first so we have an id to pass to Pesapal.
    let order_id = Uuid::new_v4().to_string();
    sqlx::query!(
        r#"INSERT INTO "Order" (id, "buyerId", "vendorId", "totalAmount", "deliveryAddress", status)
           VALUES ($1, $2, $3, $4, $5, 'PENDING'::"OrderStatus")"#,
        order_id, auth.id, body.vendor_id, body.amount, body.delivery_address,
    )
    .execute(pool.as_ref()).await?;

    // Insert each cart item as an OrderItem row linked to this order.
    for item in &body.items {
        let item_id = Uuid::new_v4().to_string();
        sqlx::query!(
            r#"INSERT INTO "OrderItem" (id, "orderId", "productId", quantity, price)
               VALUES ($1, $2, $3, $4, $5)"#,
            item_id, order_id, item.product_id, item.quantity, item.price,
        )
        .execute(pool.as_ref()).await?;
    }

    // Fetch buyer name and email for the billing address Pesapal requires.
    let buyer = sqlx::query!(
        r#"SELECT name, email FROM "User" WHERE id = $1"#, auth.id
    )
    .fetch_one(pool.as_ref()).await?;

    let token  = get_token(&settings).await?;
    let ipn_id = get_ipn_id(&token, &settings).await?;

    let parts: Vec<&str> = buyer.name.splitn(2, ' ').collect();
    let first_name = parts.first().unwrap_or(&"Buyer").to_string();
    let last_name  = parts.get(1).unwrap_or(&"").to_string();

    // Submit the order to Pesapal's sandbox endpoint.
    let pesapal = Client::new()
        .post(format!("{}/Transactions/SubmitOrderRequest", PESAPAL_BASE))
        .header("Authorization", format!("Bearer {}", token))
        .header("Content-Type", "application/json")
        .header("Accept", "application/json")
        .json(&OrderRequest {
            id:              &order_id,
            currency:        "UGX",
            amount:          body.amount,
            description:     "Modern Kikubo order",
            callback_url:    format!("{}/payment/callback", settings.client_url),
            notification_id: ipn_id,
            billing_address: BillingAddress {
                phone_number:  body.phone.clone(),
                email_address: buyer.email,
                first_name,
                last_name,
            },
        })
        .send().await.map_err(|e| AppError::Internal(e.to_string()))?
        .json::<OrderResponse>().await.map_err(|e| AppError::Internal(e.to_string()))?;

    // Record the payment as PENDING with Pesapal's tracking id for later verification.
    let method = if body.network.to_uppercase() == "AIRTEL" { "AIRTEL" } else { "MTN" };
    let pay_id = Uuid::new_v4().to_string();
    // Uses query() (non-macro) — SQLx macro can't map Rust &str → Postgres "PayMethod" enum.
    sqlx::query(
        r#"INSERT INTO "Payment" (id, "orderId", amount, method, status, reference)
           VALUES ($1, $2, $3, $4::"PayMethod", 'PENDING'::"PayStatus", $5)"#,
    )
    .bind(&pay_id)
    .bind(&order_id)
    .bind(body.amount)
    .bind(method)
    .bind(&pesapal.order_tracking_id)
    .execute(pool.as_ref()).await?;

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "redirect_url": pesapal.redirect_url,
        "orderId":      order_id,
    })))
}

/// GET /api/payments/verify/:tracking_id
/// Step 3: Queries Pesapal for the definitive transaction status and updates
/// the Order and Payment records accordingly.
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
            // Mark payment successful and promote order to PAID.
            sqlx::query!(
                r#"UPDATE "Payment" SET status = 'SUCCESS'::"PayStatus" WHERE reference = $1"#,
                tracking_id
            ).execute(pool.as_ref()).await?;

            sqlx::query!(
                r#"UPDATE "Order" SET status = 'PAID'::"OrderStatus"
                   WHERE id = (SELECT "orderId" FROM "Payment" WHERE reference = $1)"#,
                tracking_id
            ).execute(pool.as_ref()).await?;

            Ok(HttpResponse::Ok().json(serde_json::json!({ "status": "successful" })))
        }
        "Failed" => {
            sqlx::query!(
                r#"UPDATE "Payment" SET status = 'FAILED'::"PayStatus" WHERE reference = $1"#,
                tracking_id
            ).execute(pool.as_ref()).await?;
            Ok(HttpResponse::Ok().json(serde_json::json!({ "status": "failed" })))
        }
        // Any other state means payment is still in progress.
        _ => Ok(HttpResponse::Ok().json(serde_json::json!({ "status": "pending" }))),
    }
}
