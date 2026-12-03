use actix_web::{web, HttpResponse};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::{
    errors::AppError,
    middleware::auth::AuthUser,
    models::product::{CreateProductInput, Product},
};

fn row_to_product(r: &sqlx::postgres::PgRow) -> Product {
    Product {
        id:           r.get("id"),
        vendor_id:    r.get("vendor_id"),
        title:        r.get("title"),
        description:  r.get("description"),
        price:        r.get("price"),
        category:     r.get::<Option<String>, _>("category").unwrap_or_default(),
        size:         r.get("size"),
        condition:    r.get::<Option<String>, _>("condition").unwrap_or_default(),
        photos:       r.try_get("photos").unwrap_or_default(),
        is_available: r.get("is_available"),
        created_at:   r.get("created_at"),
    }
}

const PRODUCT_COLS: &str = r#"
    SELECT id, "vendorId" as vendor_id, title, description, price,
           category::text as category, size,
           condition::text as condition, photos, "isAvailable" as is_available,
           "createdAt" as created_at
    FROM "Product"
"#;

pub async fn list(pool: web::Data<PgPool>) -> Result<HttpResponse, AppError> {
    let sql = format!("{} WHERE \"isAvailable\" = true ORDER BY \"createdAt\" DESC", PRODUCT_COLS);
    let products = sqlx::query(&sql)
        .fetch_all(pool.as_ref())
        .await?
        .iter()
        .map(row_to_product)
        .collect::<Vec<_>>();

    Ok(HttpResponse::Ok().json(products))
}

pub async fn get_one(
    pool: web::Data<PgPool>,
    path: web::Path<String>,
) -> Result<HttpResponse, AppError> {
    let id = path.into_inner();
    let sql = format!("{} WHERE id = $1", PRODUCT_COLS);
    let r = sqlx::query(&sql)
        .bind(&id)
        .fetch_optional(pool.as_ref())
        .await?
        .ok_or(AppError::NotFound)?;

    Ok(HttpResponse::Ok().json(row_to_product(&r)))
}

pub async fn create(
    pool: web::Data<PgPool>,
    auth: AuthUser,
    body: web::Json<CreateProductInput>,
) -> Result<HttpResponse, AppError> {
    if auth.role != "VENDOR" {
        return Err(AppError::Forbidden);
    }

    let vendor_id: String = sqlx::query(
        r#"SELECT id FROM "Vendor" WHERE "userId" = $1"#,
    )
    .bind(&auth.id)
    .fetch_optional(pool.as_ref())
    .await?
    .map(|r| r.get("id"))
    .ok_or(AppError::NotFound)?;

    let id = Uuid::new_v4().to_string();

    sqlx::query(
        r#"INSERT INTO "Product" (id, "vendorId", title, description, price,
                                  category, size, condition, photos)
           VALUES ($1, $2, $3, $4, $5, $6::"Category", $7, $8::"Condition", $9)"#,
    )
    .bind(&id)
    .bind(&vendor_id)
    .bind(&body.title)
    .bind(&body.description)
    .bind(body.price)
    .bind(&body.category)
    .bind(&body.size)
    .bind(&body.condition)
    .bind(&body.photos)
    .execute(pool.as_ref())
    .await?;

    let sql = format!("{} WHERE id = $1", PRODUCT_COLS);
    let r = sqlx::query(&sql)
        .bind(&id)
        .fetch_one(pool.as_ref())
        .await?;

    Ok(HttpResponse::Created().json(row_to_product(&r)))
}

pub async fn delete(
    pool: web::Data<PgPool>,
    auth: AuthUser,
    path: web::Path<String>,
) -> Result<HttpResponse, AppError> {
    if auth.role != "VENDOR" && auth.role != "ADMIN" {
        return Err(AppError::Forbidden);
    }
    let id = path.into_inner();
    sqlx::query(r#"UPDATE "Product" SET "isAvailable" = false WHERE id = $1"#)
        .bind(&id)
        .execute(pool.as_ref())
        .await?;

    Ok(HttpResponse::Ok().json(serde_json::json!({ "success": true })))
}
