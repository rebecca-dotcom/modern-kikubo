// routes/orders.rs — Order management endpoints
//
// Orders are created via POST /api/payments/initiate (which creates the order
// and submits it to Pesapal in one step). These handlers handle listing and
// status updates.
//
// Role-based filtering:
//   ADMIN  — sees all orders on the platform
//   VENDOR — sees orders placed at their own shop
//   BUYER  — sees only their own orders
//   BODA   — delivery handled separately in routes/delivery.rs

use actix_web::{web, HttpResponse};
use sqlx::PgPool;

use crate::{
    errors::AppError,
    middleware::auth::AuthUser,
    models::order::{Order, UpdateOrderStatus},
};

/// Converts a raw SQLx record from the Order query into our typed Order struct.
/// Column names are aliased in SQL to snake_case so the mapping is direct.
macro_rules! row_to_order {
    ($r:expr) => {
        Order {
            id:               $r.id,
            buyer_id:         $r.buyer_id,
            vendor_id:        $r.vendor_id,
            boda_id:          $r.boda_id,
            status:           $r.status.unwrap_or_default(),
            total_amount:     $r.total_amount,
            delivery_fee:     $r.delivery_fee,
            delivery_address: $r.delivery_address,
            created_at:       $r.created_at,
            updated_at:       $r.updated_at,
        }
    };
}

/// GET /api/orders — returns orders filtered by the caller's role.
pub async fn list(
    pool: web::Data<PgPool>,
    auth: AuthUser,
) -> Result<HttpResponse, AppError> {
    let orders: Vec<Order> = match auth.role.as_str() {

        "ADMIN" => {
            // Admin sees every order on the platform.
            sqlx::query!(r#"
                SELECT id,
                       "buyerId"         as buyer_id,
                       "vendorId"        as vendor_id,
                       "bodaId"          as boda_id,
                       status::text      as status,
                       "totalAmount"     as total_amount,
                       "deliveryFee"     as delivery_fee,
                       "deliveryAddress" as delivery_address,
                       "createdAt"       as created_at,
                       "updatedAt"       as updated_at
                FROM "Order" ORDER BY "createdAt" DESC
            "#)
            .fetch_all(pool.as_ref()).await?
            .into_iter().map(|r| row_to_order!(r)).collect()
        }

        "VENDOR" => {
            // Vendors only see orders placed at their shop.
            let vendor = sqlx::query!(
                r#"SELECT id FROM "Vendor" WHERE "userId" = $1"#, auth.id
            )
            .fetch_optional(pool.as_ref()).await?
            .ok_or(AppError::NotFound)?;

            sqlx::query!(r#"
                SELECT id,
                       "buyerId"         as buyer_id,
                       "vendorId"        as vendor_id,
                       "bodaId"          as boda_id,
                       status::text      as status,
                       "totalAmount"     as total_amount,
                       "deliveryFee"     as delivery_fee,
                       "deliveryAddress" as delivery_address,
                       "createdAt"       as created_at,
                       "updatedAt"       as updated_at
                FROM "Order" WHERE "vendorId" = $1 ORDER BY "createdAt" DESC
            "#, vendor.id)
            .fetch_all(pool.as_ref()).await?
            .into_iter().map(|r| row_to_order!(r)).collect()
        }

        _ => {
            // BUYER — only their own orders.
            sqlx::query!(r#"
                SELECT id,
                       "buyerId"         as buyer_id,
                       "vendorId"        as vendor_id,
                       "bodaId"          as boda_id,
                       status::text      as status,
                       "totalAmount"     as total_amount,
                       "deliveryFee"     as delivery_fee,
                       "deliveryAddress" as delivery_address,
                       "createdAt"       as created_at,
                       "updatedAt"       as updated_at
                FROM "Order" WHERE "buyerId" = $1 ORDER BY "createdAt" DESC
            "#, auth.id)
            .fetch_all(pool.as_ref()).await?
            .into_iter().map(|r| row_to_order!(r)).collect()
        }
    };

    Ok(HttpResponse::Ok().json(orders))
}

/// PATCH /api/orders/:id — advance the order through its lifecycle.
/// Vendors move: PENDING → PREPARING
/// Riders move:  PREPARING → PICKED_UP → DELIVERED
/// Admins can set any status.
pub async fn update_status(
    pool: web::Data<PgPool>,
    auth: AuthUser,
    path: web::Path<String>,
    body: web::Json<UpdateOrderStatus>,
) -> Result<HttpResponse, AppError> {
    if auth.role == "BUYER" {
        return Err(AppError::Forbidden);
    }
    let id = path.into_inner();
    // Uses query() (non-macro) — SQLx macro can't map Rust String → Postgres "OrderStatus" enum.
    sqlx::query(r#"UPDATE "Order" SET status = $1::"OrderStatus" WHERE id = $2"#)
        .bind(&body.status)
        .bind(&id)
        .execute(pool.as_ref()).await?;

    Ok(HttpResponse::Ok().json(serde_json::json!({ "success": true })))
}
