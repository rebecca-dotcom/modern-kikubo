// routes/delivery.rs — boda rider deliveries.

use actix_web::{web, HttpResponse};
use serde::Deserialize;
use sqlx::{PgPool, Row};
use tokio::sync::broadcast;

use crate::{
    errors::AppError,
    middleware::auth::AuthUser,
    models::order::UpdateOrderStatus,
};

#[derive(Deserialize)]
pub struct AssignBody {
    pub boda_id: String,
}

// The rider's delivery queue.
pub async fn list_orders(
    pool: web::Data<PgPool>,
    auth: AuthUser,
) -> Result<HttpResponse, AppError> {
    if auth.role != "BODA" && auth.role != "ADMIN" {
        return Err(AppError::Forbidden);
    }

    let boda_id: String = sqlx::query(
        r#"SELECT id FROM "Boda" WHERE "userId" = $1"#,
    )
    .bind(&auth.id)
    .fetch_optional(pool.as_ref()).await?
    .map(|r| r.get("id"))
    .ok_or(AppError::NotFound)?;

    let orders = sqlx::query(r#"
        SELECT id,
               "buyerId"         as buyer_id,
               "vendorId"        as vendor_id,
               "bodaId"          as boda_id,
               status::text      as status,
               "totalAmount"     as total_amount,
               "deliveryFee"     as delivery_fee,
               "deliveryAddress" as delivery_address,
               "createdAt"       as created_at
        FROM "Order"
        WHERE "bodaId" = $1 OR status = 'PAID'::"OrderStatus"
        ORDER BY "createdAt" DESC
    "#)
    .bind(&boda_id)
    .fetch_all(pool.as_ref()).await?
    .into_iter()
    .map(|r| serde_json::json!({
        "id":              r.get::<String, _>("id"),
        "buyerId":         r.get::<String, _>("buyer_id"),
        "vendorId":        r.get::<String, _>("vendor_id"),
        "bodaId":          r.get::<Option<String>, _>("boda_id"),
        "status":          r.get::<Option<String>, _>("status").unwrap_or_default(),
        "totalAmount":     r.get::<i32, _>("total_amount"),
        "deliveryFee":     r.get::<i32, _>("delivery_fee"),
        "deliveryAddress": r.get::<String, _>("delivery_address"),
        "createdAt":       r.get::<chrono::NaiveDateTime, _>("created_at"),
    }))
    .collect::<Vec<_>>();

    Ok(HttpResponse::Ok().json(orders))
}

// An admin gives an order to a rider.
pub async fn assign_boda(
    pool:      web::Data<PgPool>,
    broadcast: web::Data<broadcast::Sender<String>>,
    auth:      AuthUser,
    path:      web::Path<String>,
    body:      web::Json<AssignBody>,
) -> Result<HttpResponse, AppError> {
    if auth.role != "ADMIN" { return Err(AppError::Forbidden); }
    let order_id = path.into_inner();
    sqlx::query(
        r#"UPDATE "Order" SET "bodaId" = $1, status = 'PREPARING'::"OrderStatus" WHERE id = $2"#,
    )
    .bind(&body.boda_id)
    .bind(&order_id)
    .execute(pool.as_ref()).await?;
    let _ = broadcast.send(serde_json::json!({
        "type": "delivery_update", "orderId": &order_id, "status": "PREPARING"
    }).to_string());
    Ok(HttpResponse::Ok().json(serde_json::json!({ "success": true })))
}

// The rider marks progress on a delivery.
pub async fn update_status(
    pool:      web::Data<PgPool>,
    broadcast: web::Data<broadcast::Sender<String>>,
    auth:      AuthUser,
    path:      web::Path<String>,
    body:      web::Json<UpdateOrderStatus>,
) -> Result<HttpResponse, AppError> {
    if auth.role != "BODA" && auth.role != "ADMIN" {
        return Err(AppError::Forbidden);
    }

    let id = path.into_inner();

    let boda_id: String = sqlx::query(
        r#"SELECT id FROM "Boda" WHERE "userId" = $1"#,
    )
    .bind(&auth.id)
    .fetch_optional(pool.as_ref()).await?
    .map(|r| r.get("id"))
    .ok_or(AppError::NotFound)?;

    sqlx::query(r#"UPDATE "Order" SET status = $1::"OrderStatus", "bodaId" = $2 WHERE id = $3"#)
        .bind(&body.status)
        .bind(&boda_id)
        .bind(&id)
        .execute(pool.as_ref()).await?;

    let _ = broadcast.send(serde_json::json!({
        "type": "delivery_update", "orderId": &id, "status": &body.status
    }).to_string());

    Ok(HttpResponse::Ok().json(serde_json::json!({ "success": true })))
}
