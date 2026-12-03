use actix_web::{web, HttpResponse};
use serde::Serialize;
use sqlx::{PgPool, Row};

use crate::{errors::AppError, middleware::auth::AuthUser};

#[derive(Serialize)]
struct DashboardStats {
    vendors:     i64,
    buyers:      i64,
    listings:    i64,
    orders:      i64,
    active_subs: i64,
}

pub async fn stats(
    pool: web::Data<PgPool>,
    auth: AuthUser,
) -> Result<HttpResponse, AppError> {
    if auth.role != "ADMIN" {
        return Err(AppError::Forbidden);
    }

    let (vendors, buyers, listings, orders, active_subs) = tokio::try_join!(
        sqlx::query_scalar::<_, i64>(r#"SELECT COUNT(*) FROM "User" WHERE role = 'VENDOR'::"Role""#)
            .fetch_one(pool.as_ref()),
        sqlx::query_scalar::<_, i64>(r#"SELECT COUNT(*) FROM "User" WHERE role = 'BUYER'::"Role""#)
            .fetch_one(pool.as_ref()),
        sqlx::query_scalar::<_, i64>(r#"SELECT COUNT(*) FROM "Product" WHERE "isAvailable" = true"#)
            .fetch_one(pool.as_ref()),
        sqlx::query_scalar::<_, i64>(r#"SELECT COUNT(*) FROM "Order""#)
            .fetch_one(pool.as_ref()),
        sqlx::query_scalar::<_, i64>(r#"SELECT COUNT(*) FROM "Subscription" WHERE status = 'ACTIVE'::"SubStatus""#)
            .fetch_one(pool.as_ref()),
    )?;

    Ok(HttpResponse::Ok().json(DashboardStats {
        vendors,
        buyers,
        listings,
        orders,
        active_subs,
    }))
}

pub async fn list_users(
    pool: web::Data<PgPool>,
    auth: AuthUser,
) -> Result<HttpResponse, AppError> {
    if auth.role != "ADMIN" {
        return Err(AppError::Forbidden);
    }

    let users = sqlx::query(
        r#"SELECT id, name, email, phone, role::text as role
           FROM "User" ORDER BY "createdAt" DESC"#,
    )
    .fetch_all(pool.as_ref())
    .await?
    .into_iter()
    .map(|r| serde_json::json!({
        "id":    r.get::<String, _>("id"),
        "name":  r.get::<String, _>("name"),
        "email": r.get::<String, _>("email"),
        "phone": r.get::<String, _>("phone"),
        "role":  r.get::<Option<String>, _>("role").unwrap_or_default(),
    }))
    .collect::<Vec<_>>();

    Ok(HttpResponse::Ok().json(users))
}

pub async fn list_orders(
    pool: web::Data<PgPool>,
    auth: AuthUser,
) -> Result<HttpResponse, AppError> {
    if auth.role != "ADMIN" {
        return Err(AppError::Forbidden);
    }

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
        FROM "Order" ORDER BY "createdAt" DESC
    "#)
    .fetch_all(pool.as_ref())
    .await?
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
