// routes/delivery.rs — Boda (motorcycle delivery) rider endpoints
//
// BODA riders see orders assigned to them and update delivery status.
// Orders in PAID state are visible to all riders so one can claim them.

use actix_web::{web, HttpResponse};
use sqlx::PgPool;

use crate::{
    errors::AppError,
    middleware::auth::AuthUser,
    models::order::UpdateOrderStatus,
};

/// GET /api/delivery/orders
/// Returns orders that are ready for pickup or already assigned to this rider.
pub async fn list_orders(
    pool: web::Data<PgPool>,
    auth: AuthUser,
) -> Result<HttpResponse, AppError> {
    if auth.role != "BODA" && auth.role != "ADMIN" {
        return Err(AppError::Forbidden);
    }

    // Look up the Boda record for this user.
    let boda = sqlx::query!(
        r#"SELECT id FROM "Boda" WHERE "userId" = $1"#, auth.id
    )
    .fetch_optional(pool.as_ref()).await?
    .ok_or(AppError::NotFound)?;

    // Orders that are PAID (available for pickup) or already assigned to this rider.
    let orders = sqlx::query!(r#"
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
    "#, boda.id)
    .fetch_all(pool.as_ref()).await?
    .into_iter()
    .map(|r| serde_json::json!({
        "id":              r.id,
        "buyerId":         r.buyer_id,
        "vendorId":        r.vendor_id,
        "bodaId":          r.boda_id,
        "status":          r.status,
        "totalAmount":     r.total_amount,
        "deliveryFee":     r.delivery_fee,
        "deliveryAddress": r.delivery_address,
        "createdAt":       r.created_at,
    }))
    .collect::<Vec<_>>();

    Ok(HttpResponse::Ok().json(orders))
}

/// PATCH /api/delivery/orders/:id
/// Rider assigns themselves to an order and advances its status.
pub async fn update_status(
    pool: web::Data<PgPool>,
    auth: AuthUser,
    path: web::Path<String>,
    body: web::Json<UpdateOrderStatus>,
) -> Result<HttpResponse, AppError> {
    if auth.role != "BODA" && auth.role != "ADMIN" {
        return Err(AppError::Forbidden);
    }

    let id = path.into_inner();

    // Look up the rider's id to assign them to the order.
    let boda = sqlx::query!(
        r#"SELECT id FROM "Boda" WHERE "userId" = $1"#, auth.id
    )
    .fetch_optional(pool.as_ref()).await?
    .ok_or(AppError::NotFound)?;

    // Uses query() (non-macro) — SQLx macro can't map Rust String → Postgres "OrderStatus" enum.
    sqlx::query(r#"UPDATE "Order" SET status = $1::"OrderStatus", "bodaId" = $2 WHERE id = $3"#)
        .bind(&body.status)
        .bind(&boda.id)
        .bind(&id)
        .execute(pool.as_ref()).await?;

    Ok(HttpResponse::Ok().json(serde_json::json!({ "success": true })))
}
