// routes/products.rs — Product catalogue endpoints
//
// Public reads (GET) require no authentication.
// Writes (POST, DELETE) require VENDOR or ADMIN role.
//
// Security: vendor_id on new products is taken from the JWT, not from the
// request body, so a vendor cannot create products for another vendor's shop.

use actix_web::{web, HttpResponse};
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    errors::AppError,
    middleware::auth::AuthUser,
    models::product::{CreateProductInput, Product},
};

/// GET /api/products — all available products, newest first.
/// No authentication required — buyers and anonymous users browse freely.
pub async fn list(pool: web::Data<PgPool>) -> Result<HttpResponse, AppError> {
    let products = sqlx::query!(
        r#"
        SELECT id, "vendorId" as vendor_id, title, description, price,
               category::text as category, size,
               condition::text as condition, photos, "isAvailable" as is_available,
               "createdAt" as created_at
        FROM "Product"
        WHERE "isAvailable" = true
        ORDER BY "createdAt" DESC
        "#
    )
    .fetch_all(pool.as_ref())
    .await?
    .into_iter()
    .map(|r| Product {
        id:           r.id,
        vendor_id:    r.vendor_id,
        title:        r.title,
        description:  r.description,
        price:        r.price,
        category:     r.category.unwrap_or_default(),
        size:         r.size,
        condition:    r.condition.unwrap_or_default(),
        photos:       r.photos.unwrap_or_default(),
        is_available: r.is_available.unwrap_or(true),
        created_at:   r.created_at,
    })
    .collect::<Vec<_>>();

    Ok(HttpResponse::Ok().json(products))
}

/// GET /api/products/:id — single product by id.
pub async fn get_one(
    pool: web::Data<PgPool>,
    path: web::Path<String>,
) -> Result<HttpResponse, AppError> {
    let id = path.into_inner();

    let r = sqlx::query!(
        r#"
        SELECT id, "vendorId" as vendor_id, title, description, price,
               category::text as category, size,
               condition::text as condition, photos, "isAvailable" as is_available,
               "createdAt" as created_at
        FROM "Product" WHERE id = $1
        "#,
        id
    )
    .fetch_optional(pool.as_ref())
    .await?
    .ok_or(AppError::NotFound)?;

    Ok(HttpResponse::Ok().json(Product {
        id:           r.id,
        vendor_id:    r.vendor_id,
        title:        r.title,
        description:  r.description,
        price:        r.price,
        category:     r.category.unwrap_or_default(),
        size:         r.size,
        condition:    r.condition.unwrap_or_default(),
        photos:       r.photos.unwrap_or_default(),
        is_available: r.is_available.unwrap_or(true),
        created_at:   r.created_at,
    }))
}

/// POST /api/products — vendor adds a product to their shop.
/// vendor_id is derived from the authenticated user's JWT, not the request body.
pub async fn create(
    pool: web::Data<PgPool>,
    auth: AuthUser,
    body: web::Json<CreateProductInput>,
) -> Result<HttpResponse, AppError> {
    if auth.role != "VENDOR" {
        return Err(AppError::Forbidden);
    }

    // Look up the vendor row for this authenticated user.
    let vendor = sqlx::query!(
        r#"SELECT id FROM "Vendor" WHERE "userId" = $1"#,
        auth.id
    )
    .fetch_optional(pool.as_ref())
    .await?
    .ok_or(AppError::NotFound)?;

    let id = Uuid::new_v4().to_string();

    // photos is a PostgreSQL text[] array.
    // Uses query() (non-macro) — SQLx macro can't map Rust String → Postgres "Category"/"Condition" enums.
    sqlx::query(
        r#"INSERT INTO "Product" (id, "vendorId", title, description, price,
                                  category, size, condition, photos)
           VALUES ($1, $2, $3, $4, $5, $6::"Category", $7, $8::"Condition", $9)"#,
    )
    .bind(&id)
    .bind(&vendor.id)
    .bind(&body.title)
    .bind(&body.description)
    .bind(body.price)
    .bind(&body.category)
    .bind(&body.size)
    .bind(&body.condition)
    .bind(&body.photos)
    .execute(pool.as_ref())
    .await?;

    let r = sqlx::query!(
        r#"
        SELECT id, "vendorId" as vendor_id, title, description, price,
               category::text as category, size,
               condition::text as condition, photos, "isAvailable" as is_available,
               "createdAt" as created_at
        FROM "Product" WHERE id = $1
        "#,
        id
    )
    .fetch_one(pool.as_ref())
    .await?;

    Ok(HttpResponse::Created().json(Product {
        id:           r.id,
        vendor_id:    r.vendor_id,
        title:        r.title,
        description:  r.description,
        price:        r.price,
        category:     r.category.unwrap_or_default(),
        size:         r.size,
        condition:    r.condition.unwrap_or_default(),
        photos:       r.photos.unwrap_or_default(),
        is_available: r.is_available.unwrap_or(true),
        created_at:   r.created_at,
    }))
}

/// DELETE /api/products/:id
/// Soft-delete: marks the product unavailable so order history is preserved.
pub async fn delete(
    pool: web::Data<PgPool>,
    auth: AuthUser,
    path: web::Path<String>,
) -> Result<HttpResponse, AppError> {
    if auth.role != "VENDOR" && auth.role != "ADMIN" {
        return Err(AppError::Forbidden);
    }
    let id = path.into_inner();
    sqlx::query!(
        r#"UPDATE "Product" SET "isAvailable" = false WHERE id = $1"#,
        id
    )
    .execute(pool.as_ref())
    .await?;

    Ok(HttpResponse::Ok().json(serde_json::json!({ "success": true })))
}
