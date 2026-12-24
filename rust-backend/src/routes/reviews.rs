// routes/reviews.rs — product reviews from buyers.

use actix_web::{web, HttpResponse};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::{errors::AppError, middleware::auth::AuthUser};

#[derive(Deserialize)]
pub struct CreateReview {
    pub order_id:   String,
    pub product_id: String,
    pub rating:     i32,
    pub comment:    Option<String>,
}

#[derive(Serialize)]
pub struct ReviewOut {
    pub id:         String,
    pub buyer_name: String,
    pub rating:     i32,
    pub comment:    Option<String>,
    pub created_at: String,
}

// A buyer reviews an item from a delivered order.
pub async fn create(
    pool: web::Data<PgPool>,
    auth: AuthUser,
    body: web::Json<CreateReview>,
) -> Result<HttpResponse, AppError> {
    if auth.role != "BUYER" {
        return Err(AppError::Forbidden);
    }

    if body.rating < 1 || body.rating > 5 {
        return Err(AppError::BadRequest("Rating must be between 1 and 5".into()));
    }

    // Verify buyer has a DELIVERED order containing this product
    let valid: bool = sqlx::query_scalar(r#"
        SELECT EXISTS (
            SELECT 1 FROM "Order" o
            JOIN "OrderItem" oi ON oi."orderId" = o.id
            WHERE o.id = $1
              AND o."buyerId" = $2
              AND oi."productId" = $3
              AND o.status::text = 'DELIVERED'
        )
    "#)
    .bind(&body.order_id)
    .bind(&auth.id)
    .bind(&body.product_id)
    .fetch_one(pool.as_ref())
    .await?;

    if !valid {
        return Err(AppError::BadRequest(
            "You can only review products from your delivered orders".into(),
        ));
    }

    let id = Uuid::new_v4().to_string();
    sqlx::query(r#"
        INSERT INTO "Review" (id, "orderId", "buyerId", "productId", rating, comment)
        VALUES ($1, $2, $3, $4, $5, $6)
    "#)
    .bind(&id)
    .bind(&body.order_id)
    .bind(&auth.id)
    .bind(&body.product_id)
    .bind(body.rating)
    .bind(&body.comment)
    .execute(pool.as_ref())
    .await
    .map_err(|e| {
        if e.to_string().contains("unique") || e.to_string().contains("duplicate") {
            AppError::BadRequest("You have already reviewed this product".into())
        } else {
            AppError::Database(e)
        }
    })?;

    Ok(HttpResponse::Created().json(serde_json::json!({ "id": id })))
}

// Reviews and average rating of one item.
pub async fn list_for_product(
    pool: web::Data<PgPool>,
    path: web::Path<String>,
) -> Result<HttpResponse, AppError> {
    let product_id = path.into_inner();

    let rows = sqlx::query(r#"
        SELECT r.id, u.name as buyer_name, r.rating, r.comment,
               r."createdAt"::text as created_at
        FROM "Review" r
        JOIN "User" u ON u.id = r."buyerId"
        WHERE r."productId" = $1
        ORDER BY r."createdAt" DESC
    "#)
    .bind(&product_id)
    .fetch_all(pool.as_ref())
    .await?;

    let reviews: Vec<ReviewOut> = rows.iter().map(|r| ReviewOut {
        id:         r.get("id"),
        buyer_name: r.get("buyer_name"),
        rating:     r.get("rating"),
        comment:    r.get("comment"),
        created_at: r.get("created_at"),
    }).collect();

    let avg: f64 = if reviews.is_empty() {
        0.0
    } else {
        reviews.iter().map(|r| r.rating as f64).sum::<f64>() / reviews.len() as f64
    };

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "reviews": reviews,
        "count":   reviews.len(),
        "average": (avg * 10.0).round() / 10.0,
    })))
}
