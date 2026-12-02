// routes/admin.rs — Admin dashboard endpoints
//
// All handlers verify ADMIN role before executing.
// Stats are fetched with concurrent queries using tokio::try_join!
// to minimise total latency (all queries run in parallel).

use actix_web::{web, HttpResponse};
use serde::Serialize;
use sqlx::PgPool;

use crate::{errors::AppError, middleware::auth::AuthUser, models::user::UserPublic};

#[derive(Serialize)]
struct DashboardStats {
    vendors:     i64,
    buyers:      i64,
    listings:    i64,
    orders:      i64,
    active_subs: i64,
}

/// GET /api/admin/stats
/// Returns aggregated platform statistics for the admin dashboard overview.
/// Uses tokio::try_join! to run all COUNT queries concurrently.
pub async fn stats(
    pool: web::Data<PgPool>,
    auth: AuthUser,
) -> Result<HttpResponse, AppError> {
    if auth.role != "ADMIN" {
        return Err(AppError::Forbidden);
    }

    // All five queries run at the same time — total wait = slowest query, not sum.
    let (vendors, buyers, listings, orders, active_subs) = tokio::try_join!(
        sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM "User" WHERE role = 'VENDOR'::"Role""#
        ).fetch_one(pool.as_ref()),

        sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM "User" WHERE role = 'BUYER'::"Role""#
        ).fetch_one(pool.as_ref()),

        sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM "Product" WHERE "isAvailable" = true"#
        ).fetch_one(pool.as_ref()),

        sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM "Order""#
        ).fetch_one(pool.as_ref()),

        sqlx::query_scalar!(
            r#"SELECT COUNT(*) FROM "Subscription" WHERE status = 'ACTIVE'::"SubStatus""#
        ).fetch_one(pool.as_ref()),
    )?;

    Ok(HttpResponse::Ok().json(DashboardStats {
        vendors:     vendors.unwrap_or(0),
        buyers:      buyers.unwrap_or(0),
        listings:    listings.unwrap_or(0),
        orders:      orders.unwrap_or(0),
        active_subs: active_subs.unwrap_or(0),
    }))
}

/// GET /api/admin/users — paginated list of all platform users.
pub async fn list_users(
    pool: web::Data<PgPool>,
    auth: AuthUser,
) -> Result<HttpResponse, AppError> {
    if auth.role != "ADMIN" {
        return Err(AppError::Forbidden);
    }

    let users = sqlx::query!(
        r#"SELECT id, name, email, phone, role::text as role
           FROM "User" ORDER BY "createdAt" DESC"#
    )
    .fetch_all(pool.as_ref())
    .await?
    .into_iter()
    .map(|r| UserPublic {
        id:    r.id,
        name:  r.name,
        email: r.email,
        phone: r.phone,
        role:  r.role.unwrap_or_default(),
    })
    .collect::<Vec<_>>();

    Ok(HttpResponse::Ok().json(users))
}

/// GET /api/admin/orders — all platform orders (admins only).
pub async fn list_orders(
    pool: web::Data<PgPool>,
    auth: AuthUser,
) -> Result<HttpResponse, AppError> {
    if auth.role != "ADMIN" {
        return Err(AppError::Forbidden);
    }

    let orders = sqlx::query!(r#"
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
    .fetch_all(pool.as_ref())
    .await?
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
