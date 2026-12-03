use actix_web::{web, HttpResponse};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};

use crate::{errors::AppError, middleware::auth::AuthUser};

#[derive(Deserialize)]
pub struct ActivateBody {
    pub is_active: bool,
}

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

pub async fn list_vendors(
    pool: web::Data<PgPool>,
    auth: AuthUser,
) -> Result<HttpResponse, AppError> {
    if auth.role != "ADMIN" { return Err(AppError::Forbidden); }

    let vendors = sqlx::query(r#"
        SELECT v.id, v."shopName", v.location, v.description, v."isActive",
               u.name as user_name, u.email as user_email, u.phone as user_phone
        FROM "Vendor" v JOIN "User" u ON u.id = v."userId"
        ORDER BY v."createdAt" DESC
    "#)
    .fetch_all(pool.as_ref()).await?
    .into_iter()
    .map(|r| serde_json::json!({
        "id":       r.get::<String, _>("id"),
        "shopName": r.get::<String, _>("shopName"),
        "location": r.get::<String, _>("location"),
        "isActive": r.get::<bool, _>("isActive"),
        "user": {
            "name":  r.get::<String, _>("user_name"),
            "email": r.get::<String, _>("user_email"),
            "phone": r.get::<Option<String>, _>("user_phone"),
        },
    }))
    .collect::<Vec<_>>();

    Ok(HttpResponse::Ok().json(vendors))
}

pub async fn toggle_vendor(
    pool: web::Data<PgPool>,
    auth: AuthUser,
    path: web::Path<String>,
    body: web::Json<ActivateBody>,
) -> Result<HttpResponse, AppError> {
    if auth.role != "ADMIN" { return Err(AppError::Forbidden); }
    let vendor_id = path.into_inner();
    sqlx::query(r#"UPDATE "Vendor" SET "isActive" = $1 WHERE id = $2"#)
        .bind(body.is_active)
        .bind(&vendor_id)
        .execute(pool.as_ref()).await?;
    Ok(HttpResponse::Ok().json(serde_json::json!({ "success": true })))
}

pub async fn list_bodas(
    pool: web::Data<PgPool>,
    auth: AuthUser,
) -> Result<HttpResponse, AppError> {
    if auth.role != "ADMIN" { return Err(AppError::Forbidden); }

    let bodas = sqlx::query(r#"
        SELECT b.id, b."plateNo", b."isActive",
               u.name as user_name, u.phone as user_phone
        FROM "Boda" b JOIN "User" u ON u.id = b."userId"
        ORDER BY b."createdAt" DESC
    "#)
    .fetch_all(pool.as_ref()).await?
    .into_iter()
    .map(|r| serde_json::json!({
        "id":       r.get::<String, _>("id"),
        "plateNo":  r.get::<String, _>("plateNo"),
        "isActive": r.get::<bool, _>("isActive"),
        "user": {
            "name":  r.get::<String, _>("user_name"),
            "phone": r.get::<Option<String>, _>("user_phone"),
        },
    }))
    .collect::<Vec<_>>();

    Ok(HttpResponse::Ok().json(bodas))
}

pub async fn list_subscriptions(
    pool: web::Data<PgPool>,
    auth: AuthUser,
) -> Result<HttpResponse, AppError> {
    if auth.role != "ADMIN" { return Err(AppError::Forbidden); }

    let subs = sqlx::query(r#"
        SELECT s.id, s.plan::text as plan, s.status::text as status,
               s.amount, s."expiresAt",
               v."shopName", u.name as user_name, u.email as user_email
        FROM "Subscription" s
        JOIN "Vendor" v ON v.id = s."vendorId"
        JOIN "User"   u ON u.id = v."userId"
        ORDER BY s."createdAt" DESC
    "#)
    .fetch_all(pool.as_ref()).await?
    .into_iter()
    .map(|r| serde_json::json!({
        "id":        r.get::<String, _>("id"),
        "plan":      r.get::<Option<String>, _>("plan").unwrap_or_default(),
        "status":    r.get::<Option<String>, _>("status").unwrap_or_default(),
        "amount":    r.get::<i32, _>("amount"),
        "expiresAt": r.get::<Option<chrono::NaiveDateTime>, _>("expiresAt"),
        "vendor": {
            "shopName": r.get::<String, _>("shopName"),
            "user": {
                "name":  r.get::<String, _>("user_name"),
                "email": r.get::<String, _>("user_email"),
            },
        },
    }))
    .collect::<Vec<_>>();

    Ok(HttpResponse::Ok().json(subs))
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
