// routes/orders.rs — viewing and updating orders.

use actix_web::{web, HttpResponse};
use sqlx::{PgPool, Row};
use tokio::sync::broadcast;

use crate::{
    errors::AppError,
    middleware::auth::AuthUser,
    models::order::{Order, OrderLine, OrderProduct, UpdateOrderStatus},
};

fn row_to_order(r: &sqlx::postgres::PgRow) -> Order {
    Order {
        id:               r.get("id"),
        buyer_id:         r.get("buyer_id"),
        vendor_id:        r.get("vendor_id"),
        boda_id:          r.get("boda_id"),
        status:           r.get::<Option<String>, _>("status").unwrap_or_default(),
        total_amount:     r.get("total_amount"),
        delivery_fee:     r.get("delivery_fee"),
        delivery_address: r.get("delivery_address"),
        created_at:       r.get("created_at"),
        updated_at:       r.get("updated_at"),
        items:            Vec::new(),
    }
}

/// Adds each order's items.
async fn add_items(pool: &PgPool, orders: &mut [Order]) -> Result<(), sqlx::Error> {
    let ids: Vec<String> = orders.iter().map(|o| o.id.clone()).collect();
    let rows = sqlx::query(
        r#"SELECT i.id, i."orderId", i."productId", i.quantity, i.price, p.title
           FROM "OrderItem" i JOIN "Product" p ON p.id = i."productId"
           WHERE i."orderId" = ANY($1)"#,
    )
    .bind(&ids)
    .fetch_all(pool)
    .await?;
    for o in orders {
        o.items = rows.iter()
            .filter(|r| r.get::<String, _>("orderId") == o.id)
            .map(|r| OrderLine {
                id:         r.get("id"),
                product_id: r.get("productId"),
                quantity:   r.get("quantity"),
                price:      r.get("price"),
                product:    OrderProduct { title: r.get("title") },
            })
            .collect();
    }
    Ok(())
}

const ORDER_COLS: &str = r#"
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
    FROM "Order"
"#;

#[utoipa::path(
    get, path = "/api/orders",
    responses(
        (status = 200, description = "Orders filtered by role (BUYER sees own, VENDOR sees shop orders, ADMIN sees all)", body = Vec<Order>),
        (status = 401, description = "Unauthorized"),
    ),
    security(("BearerAuth" = [])),
    tag = "Orders"
)]
// Each role sees only the orders it should.
pub async fn list(
    pool: web::Data<PgPool>,
    auth: AuthUser,
) -> Result<HttpResponse, AppError> {
    let mut orders: Vec<Order> = match auth.role.as_str() {
        "ADMIN" => {
            let sql = format!("{} ORDER BY \"createdAt\" DESC", ORDER_COLS);
            sqlx::query(&sql)
                .fetch_all(pool.as_ref()).await?
                .iter().map(row_to_order).collect()
        }
        "VENDOR" => {
            let vendor_id: String = sqlx::query(
                r#"SELECT id FROM "Vendor" WHERE "userId" = $1"#,
            )
            .bind(&auth.id)
            .fetch_optional(pool.as_ref()).await?
            .map(|r| r.get("id"))
            .ok_or(AppError::NotFound)?;

            let sql = format!("{} WHERE \"vendorId\" = $1 ORDER BY \"createdAt\" DESC", ORDER_COLS);
            sqlx::query(&sql)
                .bind(&vendor_id)
                .fetch_all(pool.as_ref()).await?
                .iter().map(row_to_order).collect()
        }
        _ => {
            let sql = format!("{} WHERE \"buyerId\" = $1 ORDER BY \"createdAt\" DESC", ORDER_COLS);
            sqlx::query(&sql)
                .bind(&auth.id)
                .fetch_all(pool.as_ref()).await?
                .iter().map(row_to_order).collect()
        }
    };
    add_items(pool.as_ref(), &mut orders).await?;

    Ok(HttpResponse::Ok().json(orders))
}

#[utoipa::path(
    patch, path = "/api/orders/{id}",
    params(("id" = String, Path, description = "Order UUID")),
    request_body = UpdateOrderStatus,
    responses(
        (status = 200, description = "Status updated"),
        (status = 400, description = "Invalid status transition"),
        (status = 401, description = "Unauthorized"),
    ),
    security(("BearerAuth" = [])),
    tag = "Orders"
)]
// Moves an order along; buyers may only cancel.
pub async fn update_status(
    pool:      web::Data<PgPool>,
    broadcast: web::Data<broadcast::Sender<String>>,
    auth:      AuthUser,
    path:      web::Path<String>,
    body:      web::Json<UpdateOrderStatus>,
) -> Result<HttpResponse, AppError> {
    let id = path.into_inner();

    if auth.role == "BUYER" {
        if body.status != "CANCELLED" {
            return Err(AppError::Forbidden);
        }
        let affected = sqlx::query(
            r#"UPDATE "Order" SET status = 'CANCELLED'::"OrderStatus"
               WHERE id = $1 AND "buyerId" = $2 AND status = 'PENDING'::"OrderStatus""#,
        )
        .bind(&id)
        .bind(&auth.id)
        .execute(pool.as_ref()).await?
        .rows_affected();

        if affected == 0 {
            return Err(AppError::BadRequest("Order cannot be cancelled".to_string()));
        }
        let _ = broadcast.send(serde_json::json!({
            "type": "order_update", "orderId": &id, "status": "CANCELLED"
        }).to_string());
        return Ok(HttpResponse::Ok().json(serde_json::json!({ "success": true })));
    }

    sqlx::query(r#"UPDATE "Order" SET status = $1::"OrderStatus" WHERE id = $2"#)
        .bind(&body.status)
        .bind(&id)
        .execute(pool.as_ref()).await?;

    let _ = broadcast.send(serde_json::json!({
        "type": "order_update", "orderId": &id, "status": &body.status
    }).to_string());

    Ok(HttpResponse::Ok().json(serde_json::json!({ "success": true })))
}
