// routes/vendors.rs — Vendor profile endpoints
//
// GET  /api/vendors/me         — vendor's full dashboard data
// POST /api/vendors/register   — create a new shop for the authenticated vendor user
// GET  /api/vendors/:id        — public vendor page

use actix_web::{web, HttpResponse};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::{
    errors::AppError,
    middleware::auth::AuthUser,
    models::vendor::CreateShopInput,
};

/// GET /api/vendors/me
/// Returns the authenticated vendor's full dashboard data:
/// shop info, products, recent orders, and active subscription.
/// Shape matches what the React VendorDashboard expects.
pub async fn my_profile(
    pool: web::Data<PgPool>,
    auth: AuthUser,
) -> Result<HttpResponse, AppError> {
    if auth.role != "VENDOR" {
        return Err(AppError::Forbidden);
    }

    let vr = sqlx::query(
        r#"SELECT id, "shopName" as shop_name, location, description, "isActive" as is_active
           FROM "Vendor" WHERE "userId" = $1"#,
    )
    .bind(&auth.id)
    .fetch_optional(pool.as_ref())
    .await?
    .ok_or(AppError::NotFound)?;

    let vendor_id: String = vr.get("id");

    let products = sqlx::query(
        r#"SELECT id, title, description, price,
                  category::text as category, size,
                  condition::text as condition,
                  photos, "isAvailable" as is_available
           FROM "Product" WHERE "vendorId" = $1 ORDER BY "createdAt" DESC"#,
    )
    .bind(&vendor_id)
    .fetch_all(pool.as_ref())
    .await?
    .into_iter()
    .map(|p| {
        let photos: Vec<String> = p.try_get("photos").unwrap_or_default();
        serde_json::json!({
            "id":          p.get::<String, _>("id"),
            "title":       p.get::<String, _>("title"),
            "description": p.get::<Option<String>, _>("description"),
            "price":       p.get::<i32, _>("price"),
            "category":    p.get::<Option<String>, _>("category").unwrap_or_default(),
            "size":        p.get::<Option<String>, _>("size"),
            "condition":   p.get::<Option<String>, _>("condition").unwrap_or_default(),
            "photos":      photos,
            "isAvailable": p.get::<bool, _>("is_available"),
        })
    })
    .collect::<Vec<_>>();

    let orders = sqlx::query(
        r#"SELECT id, status::text as status, "totalAmount" as total_amount
           FROM "Order" WHERE "vendorId" = $1 ORDER BY "createdAt" DESC LIMIT 20"#,
    )
    .bind(&vendor_id)
    .fetch_all(pool.as_ref())
    .await?
    .into_iter()
    .map(|o| serde_json::json!({
        "id":          o.get::<String, _>("id"),
        "status":      o.get::<Option<String>, _>("status").unwrap_or_default(),
        "totalAmount": o.get::<i32, _>("total_amount"),
    }))
    .collect::<Vec<_>>();

    let sub = sqlx::query(
        r#"SELECT id, plan, amount, status::text as status, "expiresAt" as expires_at
           FROM "Subscription"
           WHERE "vendorId" = $1 AND status = 'ACTIVE'::"SubStatus"
           ORDER BY "paidAt" DESC LIMIT 1"#,
    )
    .bind(&vendor_id)
    .fetch_optional(pool.as_ref())
    .await?
    .map(|s| {
        let expires_at: Option<chrono::NaiveDateTime> = s.try_get("expires_at").ok();
        serde_json::json!({
            "id":        s.get::<String, _>("id"),
            "plan":      s.get::<String, _>("plan"),
            "amount":    s.get::<i32, _>("amount"),
            "status":    s.get::<Option<String>, _>("status").unwrap_or_default(),
            "expiresAt": expires_at,
        })
    });

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "id":          vendor_id,
        "shopName":    vr.get::<String, _>("shop_name"),
        "location":    vr.get::<String, _>("location"),
        "description": vr.get::<Option<String>, _>("description"),
        "isActive":    vr.get::<bool, _>("is_active"),
        "products":    products,
        "orders":      orders,
        "subscriptions": sub.map(|s| vec![s]).unwrap_or_default(),
    })))
}

/// POST /api/vendors/register
/// Creates a Vendor shop record for the authenticated VENDOR user.
pub async fn create_shop(
    pool: web::Data<PgPool>,
    auth: AuthUser,
    body: web::Json<CreateShopInput>,
) -> Result<HttpResponse, AppError> {
    if auth.role != "VENDOR" {
        return Err(AppError::Forbidden);
    }
    let id = Uuid::new_v4().to_string();
    sqlx::query(
        r#"INSERT INTO "Vendor" (id, "userId", "shopName", location, description)
           VALUES ($1, $2, $3, $4, $5)"#,
    )
    .bind(&id)
    .bind(&auth.id)
    .bind(&body.shop_name)
    .bind(&body.location)
    .bind(&body.description)
    .execute(pool.as_ref())
    .await
    .map_err(|e| {
        if e.to_string().contains("unique") || e.to_string().contains("duplicate") {
            AppError::BadRequest("Shop already exists for this account".to_string())
        } else {
            AppError::Database(e)
        }
    })?;

    Ok(HttpResponse::Created().json(serde_json::json!({ "success": true, "id": id })))
}

/// GET /api/vendors/:id — public profile for any vendor by id.
pub async fn get_vendor(
    pool: web::Data<PgPool>,
    path: web::Path<String>,
) -> Result<HttpResponse, AppError> {
    let id = path.into_inner();

    let vr = sqlx::query(
        r#"SELECT id, "userId" as user_id, "shopName" as shop_name,
                  location, description, "isActive" as is_active
           FROM "Vendor" WHERE id = $1"#,
    )
    .bind(&id)
    .fetch_optional(pool.as_ref())
    .await?
    .ok_or(AppError::NotFound)?;

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "id":          vr.get::<String, _>("id"),
        "userId":      vr.get::<String, _>("user_id"),
        "shopName":    vr.get::<String, _>("shop_name"),
        "location":    vr.get::<String, _>("location"),
        "description": vr.get::<Option<String>, _>("description"),
        "isActive":    vr.get::<bool, _>("is_active"),
    })))
}
