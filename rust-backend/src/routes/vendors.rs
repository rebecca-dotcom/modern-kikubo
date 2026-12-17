// routes/vendors.rs — Vendor profile endpoints
//
// GET  /api/vendors/me         — vendor's full dashboard data
// POST /api/vendors/register   — create a new shop for the authenticated vendor user
// GET  /api/vendors/:id        — public vendor page

use actix_web::{web, HttpResponse};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::{
    config::Settings,
    errors::AppError,
    middleware::auth::AuthUser,
    models::vendor::CreateShopInput,
    routes::products::generate_ai_fields,
};

/// GET /api/vendors/me
/// Returns the authenticated vendor's full dashboard data:
/// shop info, products, recent orders, and active subscription.
/// Shape matches what the React VendorDashboard expects.
pub async fn my_profile(
    pool: web::Data<PgPool>,
    auth: AuthUser,
    settings: web::Data<Settings>,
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
           FROM "Product" WHERE "vendorId" = $1 AND "isAvailable" = true ORDER BY "createdAt" DESC"#,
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

    // Auto-fill AI descriptions for any listing that has photos but no description
    {
        let needs_ai: Vec<(String, String, String, String)> = sqlx::query(
            r#"SELECT id, title, category::text as category, photos[1] as photo
               FROM "Product"
               WHERE "vendorId" = $1
                 AND "isAvailable" = true
                 AND (description IS NULL OR TRIM(description) = '')
                 AND array_length(photos, 1) > 0"#,
        )
        .bind(&vendor_id)
        .fetch_all(pool.as_ref())
        .await
        .unwrap_or_default()
        .into_iter()
        .filter_map(|r| {
            let id:       String = r.get("id");
            let title:    String = r.get("title");
            let category: String = r.get::<Option<String>, _>("category").unwrap_or_default();
            let photo:    Option<String> = r.try_get("photo").ok().flatten();
            photo.map(|p| (id, title, category, p))
        })
        .collect();

        if !needs_ai.is_empty() {
            let api_key = settings.gemini_api_key.clone();
            let pool2 = pool.clone();
            tokio::spawn(async move {
                for (pid, title, category, photo) in needs_ai {
                    if let Some(fields) = generate_ai_fields(&api_key, &photo, &title, &category).await {
                        let _ = sqlx::query(
                            r#"UPDATE "Product"
                               SET description = $1,
                                   size        = COALESCE(NULLIF(size,''), $2),
                                   material    = COALESCE(material, $3),
                                   length      = COALESCE(length, $4)
                               WHERE id = $5"#,
                        )
                        .bind(&fields.description)
                        .bind(&fields.size)
                        .bind(&fields.material)
                        .bind(&fields.length)
                        .bind(&pid)
                        .execute(pool2.as_ref())
                        .await;
                    }
                    tokio::time::sleep(std::time::Duration::from_secs(2)).await;
                }
            });
        }
    }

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

/// GET /api/vendors/:id — public trust profile for any vendor.
/// Increments the view counter, then returns shop info, active listings,
/// review stats, completed order count and recent reviews in one response.
pub async fn get_vendor(
    pool: web::Data<PgPool>,
    path: web::Path<String>,
) -> Result<HttpResponse, AppError> {
    let id = path.into_inner();

    // Increment view counter atomically and return the updated row.
    let vr = sqlx::query(
        r#"UPDATE "Vendor" SET views = views + 1
           WHERE id = $1
           RETURNING id, "userId" as user_id, "shopName" as shop_name,
                     location, description, "isActive" as is_active, views"#,
    )
    .bind(&id)
    .fetch_optional(pool.as_ref())
    .await?
    .ok_or(AppError::NotFound)?;

    let vendor_id: String = vr.get("id");

    // All product listings with full attributes — available and sold out.
    // isAvailable = false means the item is sold; frontend shows those sizes grayed out.
    let products = sqlx::query(
        r#"SELECT id, title, price, category::text as category,
                  size, material, length, condition::text as condition,
                  photos, "isAvailable" as is_available
           FROM "Product"
           WHERE "vendorId" = $1
           ORDER BY "isAvailable" DESC, "createdAt" DESC"#,
    )
    .bind(&vendor_id)
    .fetch_all(pool.as_ref()).await?
    .into_iter()
    .map(|p| {
        let photos: Vec<String> = p.try_get("photos").unwrap_or_default();
        serde_json::json!({
            "id":          p.get::<String, _>("id"),
            "title":       p.get::<String, _>("title"),
            "price":       p.get::<i32, _>("price"),
            "category":    p.get::<Option<String>, _>("category").unwrap_or_default(),
            "size":        p.get::<Option<String>, _>("size"),
            "material":    p.get::<Option<String>, _>("material"),
            "length":      p.get::<Option<String>, _>("length"),
            "condition":   p.get::<Option<String>, _>("condition").unwrap_or_default(),
            "photos":      photos,
            "isAvailable": p.get::<bool, _>("is_available"),
        })
    })
    .collect::<Vec<_>>();

    // Review stats across all this vendor's products.
    let stats_row = sqlx::query(
        r#"SELECT COUNT(r.id)::bigint                        as review_count,
                  COALESCE(AVG(r.rating)::float8, 0.0)       as avg_rating
           FROM "Review" r
           JOIN "Product" p ON p.id = r."productId"
           WHERE p."vendorId" = $1"#,
    )
    .bind(&vendor_id)
    .fetch_one(pool.as_ref()).await?;

    let review_count: i64 = stats_row.get("review_count");
    let avg_rating_raw: f64 = stats_row.get("avg_rating");
    let avg_rating = (avg_rating_raw * 10.0).round() / 10.0;

    // Completed (delivered) orders — a key trust signal.
    let completed_orders = sqlx::query_scalar::<_, i64>(
        r#"SELECT COUNT(*)::bigint FROM "Order"
           WHERE "vendorId" = $1 AND status::text = 'DELIVERED'"#,
    )
    .bind(&vendor_id)
    .fetch_one(pool.as_ref()).await?;

    // Five most recent reviews with buyer first-name only (privacy).
    let recent_reviews = sqlx::query(
        r#"SELECT r.rating, r.comment, r."createdAt"::text as created_at,
                  SPLIT_PART(u.name, ' ', 1) as buyer_first_name
           FROM "Review" r
           JOIN "Product" p ON p.id = r."productId"
           JOIN "User"    u ON u.id = r."buyerId"
           WHERE p."vendorId" = $1
           ORDER BY r."createdAt" DESC
           LIMIT 5"#,
    )
    .bind(&vendor_id)
    .fetch_all(pool.as_ref()).await?
    .into_iter()
    .map(|r| serde_json::json!({
        "rating":          r.get::<i32, _>("rating"),
        "comment":         r.get::<Option<String>, _>("comment"),
        "createdAt":       r.get::<String, _>("created_at"),
        "buyerFirstName":  r.get::<String, _>("buyer_first_name"),
    }))
    .collect::<Vec<_>>();

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "id":          vendor_id,
        "shopName":    vr.get::<String, _>("shop_name"),
        "location":    vr.get::<String, _>("location"),
        "description": vr.get::<Option<String>, _>("description"),
        "isActive":    vr.get::<bool, _>("is_active"),
        "views":       vr.get::<i32, _>("views"),
        "stats": {
            "productCount":     products.len(),
            "reviewCount":      review_count,
            "avgRating":        avg_rating,
            "completedOrders":  completed_orders,
        },
        "products":      products,
        "recentReviews": recent_reviews,
    })))
}
