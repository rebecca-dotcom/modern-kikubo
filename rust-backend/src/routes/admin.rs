// routes/admin.rs — endpoints used by the admin panel (admins only).

use actix_web::{web, HttpResponse};
use bcrypt::{hash, DEFAULT_COST};
use serde::Deserialize;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::{errors::AppError, middleware::auth::AuthUser};

#[derive(Deserialize)]
pub struct ActivateBody {
    pub is_active: bool,
}

/// Optional pagination query params.
/// When `page` is absent the endpoint returns a plain JSON array (backward-compatible).
/// When `page` is present it returns `{data, total, page, per_page, pages}`.
#[derive(Deserialize)]
pub struct PaginationParams {
    pub page:     Option<i64>,
    pub per_page: Option<i64>,
}

#[derive(Deserialize)]
pub struct RegisterBodaBody {
    pub name:     String,
    pub email:    String,
    pub phone:    Option<String>,
    pub password: String,
    pub plate_no: String,
}

// ── 1. Platform stats ────────────────────────────────────────────────────────
#[utoipa::path(
    get, path = "/api/admin/stats",
    responses(
        (status = 200, description = "Platform-wide counts and revenue figures"),
        (status = 403, description = "ADMIN role required"),
    ),
    security(("BearerAuth" = [])),
    tag = "Admin"
)]
// Totals for the overview page.
pub async fn stats(
    pool: web::Data<PgPool>,
    auth: AuthUser,
) -> Result<HttpResponse, AppError> {
    if auth.role != "ADMIN" {
        return Err(AppError::Forbidden);
    }

    let total_users = sqlx::query_scalar::<_, i64>(r#"SELECT COUNT(*) FROM "User""#)
        .fetch_one(pool.as_ref()).await?;
    let vendors = sqlx::query_scalar::<_, i64>(
        r#"SELECT COUNT(*) FROM "User" WHERE role = 'VENDOR'::"Role""#)
        .fetch_one(pool.as_ref()).await?;
    let buyers = sqlx::query_scalar::<_, i64>(
        r#"SELECT COUNT(*) FROM "User" WHERE role = 'BUYER'::"Role""#)
        .fetch_one(pool.as_ref()).await?;
    let boda_count = sqlx::query_scalar::<_, i64>(
        r#"SELECT COUNT(*) FROM "User" WHERE role = 'BODA'::"Role""#)
        .fetch_one(pool.as_ref()).await?;
    let listings = sqlx::query_scalar::<_, i64>(
        r#"SELECT COUNT(*) FROM "Product" WHERE "isAvailable" = true"#)
        .fetch_one(pool.as_ref()).await?;
    let orders = sqlx::query_scalar::<_, i64>(r#"SELECT COUNT(*) FROM "Order""#)
        .fetch_one(pool.as_ref()).await?;
    let active_subs = sqlx::query_scalar::<_, i64>(
        r#"SELECT COUNT(*) FROM "Subscription" WHERE status = 'ACTIVE'::"SubStatus""#)
        .fetch_one(pool.as_ref()).await?;

    // Revenue figures from Subscription table
    let sub_revenue_total = sqlx::query_scalar::<_, Option<i64>>(
        r#"SELECT SUM(amount)::bigint FROM "Subscription""#)
        .fetch_one(pool.as_ref()).await?.unwrap_or(0);

    let sub_revenue_monthly = sqlx::query_scalar::<_, Option<i64>>(
        r#"SELECT SUM(amount)::bigint FROM "Subscription"
           WHERE "paidAt" >= date_trunc('month', NOW())"#)
        .fetch_one(pool.as_ref()).await?.unwrap_or(0);

    let sub_revenue_quarterly = sqlx::query_scalar::<_, Option<i64>>(
        r#"SELECT SUM(amount)::bigint FROM "Subscription"
           WHERE "paidAt" >= NOW() - INTERVAL '90 days'"#)
        .fetch_one(pool.as_ref()).await?.unwrap_or(0);

    let sub_revenue_yearly = sqlx::query_scalar::<_, Option<i64>>(
        r#"SELECT SUM(amount)::bigint FROM "Subscription"
           WHERE "paidAt" >= NOW() - INTERVAL '365 days'"#)
        .fetch_one(pool.as_ref()).await?.unwrap_or(0);

    // Monthly revenue chart data — last 6 months
    let monthly_chart = sqlx::query(
        r#"SELECT TO_CHAR("paidAt", 'YYYY-MM') as month,
                  SUM(amount)::bigint as amount
           FROM "Subscription"
           WHERE "paidAt" >= NOW() - INTERVAL '6 months'
           GROUP BY TO_CHAR("paidAt", 'YYYY-MM')
           ORDER BY month"#,
    )
    .fetch_all(pool.as_ref()).await?
    .into_iter()
    .map(|r| serde_json::json!({
        "month":  r.get::<String, _>("month"),
        "amount": r.get::<i64, _>("amount"),
    }))
    .collect::<Vec<_>>();

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "total_users":           total_users,
        "vendors":               vendors,
        "buyers":                buyers,
        "boda_count":            boda_count,
        "listings":              listings,
        "orders":                orders,
        "active_subs":           active_subs,
        "sub_revenue_total":     sub_revenue_total,
        "sub_revenue_monthly":   sub_revenue_monthly,
        "sub_revenue_quarterly": sub_revenue_quarterly,
        "sub_revenue_yearly":    sub_revenue_yearly,
        "monthly_chart":         monthly_chart,
    })))
}

// ── 2. Users list ────────────────────────────────────────────────────────────
#[utoipa::path(
    get, path = "/api/admin/users",
    params(
        ("page"     = Option<i64>, Query, description = "Page number (1-based). Omit for full list."),
        ("per_page" = Option<i64>, Query, description = "Items per page (max 100, default 20)."),
    ),
    responses(
        (status = 200, description = "All users (array) or paginated object when ?page is supplied"),
        (status = 403, description = "ADMIN role required"),
    ),
    security(("BearerAuth" = [])),
    tag = "Admin"
)]
pub async fn list_users(
    pool:  web::Data<PgPool>,
    auth:  AuthUser,
    query: web::Query<PaginationParams>,
) -> Result<HttpResponse, AppError> {
    if auth.role != "ADMIN" {
        return Err(AppError::Forbidden);
    }

    // No `page` param → return plain array (backward-compatible with admin-py)
    if query.page.is_none() {
        let users = sqlx::query(
            r#"SELECT id, name, email, phone, role::text as role
               FROM "User" ORDER BY "createdAt" DESC"#,
        )
        .fetch_all(pool.as_ref()).await?
        .into_iter()
        .map(|r| serde_json::json!({
            "id":    r.get::<String, _>("id"),
            "name":  r.get::<String, _>("name"),
            "email": r.get::<String, _>("email"),
            "phone": r.get::<Option<String>, _>("phone").unwrap_or_default(),
            "role":  r.get::<Option<String>, _>("role").unwrap_or_default(),
        }))
        .collect::<Vec<_>>();
        return Ok(HttpResponse::Ok().json(users));
    }

    let page     = query.page.unwrap_or(1).max(1);
    let per_page = query.per_page.unwrap_or(20).clamp(1, 100);
    let offset   = (page - 1) * per_page;

    let rows = sqlx::query(
        r#"SELECT id, name, email, phone, role::text as role,
                  COUNT(*) OVER() as total
           FROM "User" ORDER BY "createdAt" DESC
           LIMIT $1 OFFSET $2"#,
    )
    .bind(per_page).bind(offset)
    .fetch_all(pool.as_ref()).await?;

    let total: i64 = rows.first().map(|r| r.get::<i64, _>("total")).unwrap_or(0);
    let pages = (total + per_page - 1) / per_page;
    let data  = rows.into_iter().map(|r| serde_json::json!({
        "id":    r.get::<String, _>("id"),
        "name":  r.get::<String, _>("name"),
        "email": r.get::<String, _>("email"),
        "phone": r.get::<Option<String>, _>("phone").unwrap_or_default(),
        "role":  r.get::<Option<String>, _>("role").unwrap_or_default(),
    })).collect::<Vec<_>>();

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "data":     data,
        "total":    total,
        "page":     page,
        "per_page": per_page,
        "pages":    pages,
    })))
}

// ── 3. Vendors (with product count) ─────────────────────────────────────────
pub async fn list_vendors(
    pool: web::Data<PgPool>,
    auth: AuthUser,
) -> Result<HttpResponse, AppError> {
    if auth.role != "ADMIN" { return Err(AppError::Forbidden); }

    let vendors = sqlx::query(r#"
        SELECT v.id, v."shopName", v.location, v."isActive",
               u.name as user_name, u.email as user_email, u.phone as user_phone,
               COUNT(p.id)::bigint as product_count
        FROM "Vendor" v
        JOIN  "User"    u ON u.id = v."userId"
        LEFT JOIN "Product" p ON p."vendorId" = v.id
        GROUP BY v.id, v."shopName", v.location, v."isActive",
                 u.name, u.email, u.phone, v."createdAt"
        ORDER BY v."createdAt" DESC
    "#)
    .fetch_all(pool.as_ref()).await?
    .into_iter()
    .map(|r| serde_json::json!({
        "id":           r.get::<String, _>("id"),
        "shopName":     r.get::<String, _>("shopName"),
        "location":     r.get::<String, _>("location"),
        "isActive":     r.get::<bool, _>("isActive"),
        "productCount": r.get::<i64, _>("product_count"),
        "user": {
            "name":  r.get::<String, _>("user_name"),
            "email": r.get::<String, _>("user_email"),
            "phone": r.get::<Option<String>, _>("user_phone"),
        },
    }))
    .collect::<Vec<_>>();

    Ok(HttpResponse::Ok().json(vendors))
}

// ── 4. Toggle vendor active/inactive ────────────────────────────────────────
// Activate or deactivate a shop.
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

// ── 5. Boda riders ───────────────────────────────────────────────────────────
pub async fn list_bodas(
    pool: web::Data<PgPool>,
    auth: AuthUser,
) -> Result<HttpResponse, AppError> {
    if auth.role != "ADMIN" { return Err(AppError::Forbidden); }

    let bodas = sqlx::query(r#"
        SELECT b.id, b."plateNo", b."isActive",
               u.name as user_name, u.phone as user_phone
        FROM "Boda" b JOIN "User" u ON u.id = b."userId"
        ORDER BY b.id DESC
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

// ── 6. Toggle boda active/inactive ──────────────────────────────────────────
pub async fn toggle_boda(
    pool: web::Data<PgPool>,
    auth: AuthUser,
    path: web::Path<String>,
    body: web::Json<ActivateBody>,
) -> Result<HttpResponse, AppError> {
    if auth.role != "ADMIN" { return Err(AppError::Forbidden); }
    let boda_id = path.into_inner();
    sqlx::query(r#"UPDATE "Boda" SET "isActive" = $1 WHERE id = $2"#)
        .bind(body.is_active)
        .bind(&boda_id)
        .execute(pool.as_ref()).await?;
    Ok(HttpResponse::Ok().json(serde_json::json!({ "success": true })))
}

// ── 7. Subscriptions (with paidAt) ──────────────────────────────────────────
pub async fn list_subscriptions(
    pool: web::Data<PgPool>,
    auth: AuthUser,
) -> Result<HttpResponse, AppError> {
    if auth.role != "ADMIN" { return Err(AppError::Forbidden); }

    let subs = sqlx::query(r#"
        SELECT s.id, s.plan, s.status::text as status,
               s.amount, s."paidAt", s."expiresAt",
               v."shopName", u.name as user_name, u.email as user_email
        FROM "Subscription" s
        JOIN "Vendor" v ON v.id = s."vendorId"
        JOIN "User"   u ON u.id = v."userId"
        ORDER BY s."paidAt" DESC
    "#)
    .fetch_all(pool.as_ref()).await?
    .into_iter()
    .map(|r| serde_json::json!({
        "id":        r.get::<String, _>("id"),
        "plan":      r.get::<String, _>("plan"),
        "status":    r.get::<Option<String>, _>("status").unwrap_or_default(),
        "amount":    r.get::<i32, _>("amount"),
        "paidAt":    r.get::<Option<chrono::NaiveDateTime>, _>("paidAt"),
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

// ── 8. Orders (with buyer / vendor / boda / payment JOINs) ──────────────────
#[utoipa::path(
    get, path = "/api/admin/orders",
    params(
        ("page"     = Option<i64>, Query, description = "Page number (1-based). Omit for full list."),
        ("per_page" = Option<i64>, Query, description = "Items per page (max 100, default 20)."),
    ),
    responses(
        (status = 200, description = "All orders with joins (array) or paginated object when ?page is supplied"),
        (status = 403, description = "ADMIN role required"),
    ),
    security(("BearerAuth" = [])),
    tag = "Admin"
)]
pub async fn list_orders(
    pool:  web::Data<PgPool>,
    auth:  AuthUser,
    query: web::Query<PaginationParams>,
) -> Result<HttpResponse, AppError> {
    if auth.role != "ADMIN" {
        return Err(AppError::Forbidden);
    }

    fn row_to_json(r: &sqlx::postgres::PgRow) -> serde_json::Value {
        let boda_plate = r.get::<Option<String>, _>("boda_plate");
        let boda_json = boda_plate.as_ref().map(|plate| serde_json::json!({
            "plateNo": plate,
            "user": { "name": r.get::<Option<String>, _>("boda_name").unwrap_or_default() },
        }));
        let pay_status = r.get::<Option<String>, _>("pay_status");
        let pay_json = pay_status.as_ref().map(|s| serde_json::json!({
            "status": s,
            "method": r.get::<Option<String>, _>("pay_method").unwrap_or_default(),
            "reference": r.get::<Option<String>, _>("pay_ref"),
        }));
        serde_json::json!({
            "id":              r.get::<String, _>("id"),
            "status":          r.get::<Option<String>, _>("status").unwrap_or_default(),
            "totalAmount":     r.get::<i32, _>("total_amount"),
            "deliveryFee":     r.get::<i32, _>("delivery_fee"),
            "deliveryAddress": r.get::<String, _>("delivery_address"),
            "createdAt":       r.get::<chrono::NaiveDateTime, _>("created_at"),
            "buyer":  { "name": r.get::<String, _>("buyer_name"), "email": r.get::<String, _>("buyer_email") },
            "vendor": { "shopName": r.get::<String, _>("vendor_shop") },
            "boda":    boda_json,
            "payment": pay_json,
        })
    }

    // No `page` param → return plain array (backward-compatible with admin-py)
    if query.page.is_none() {
        let orders = sqlx::query(r#"
            SELECT o.id,
                   o.status::text      as status,
                   o."totalAmount"     as total_amount,
                   o."deliveryFee"     as delivery_fee,
                   o."deliveryAddress" as delivery_address,
                   o."createdAt"       as created_at,
                   ub.name             as buyer_name,
                   ub.email            as buyer_email,
                   v."shopName"        as vendor_shop,
                   bd."plateNo"        as boda_plate,
                   uboda.name          as boda_name,
                   pay.status::text    as pay_status,
                   pay.method::text    as pay_method,
                   pay.reference       as pay_ref
            FROM "Order" o
            JOIN  "User"    ub    ON ub.id    = o."buyerId"
            JOIN  "Vendor"  v     ON v.id     = o."vendorId"
            LEFT JOIN "Boda"    bd    ON bd.id    = o."bodaId"
            LEFT JOIN "User"    uboda ON uboda.id = bd."userId"
            LEFT JOIN "Payment" pay   ON pay."orderId" = o.id
            ORDER BY o."createdAt" DESC
        "#)
        .fetch_all(pool.as_ref()).await?;
        let data: Vec<_> = orders.iter().map(row_to_json).collect();
        return Ok(HttpResponse::Ok().json(data));
    }

    let page     = query.page.unwrap_or(1).max(1);
    let per_page = query.per_page.unwrap_or(20).clamp(1, 100);
    let offset   = (page - 1) * per_page;

    let rows = sqlx::query(r#"
        SELECT o.id,
               o.status::text      as status,
               o."totalAmount"     as total_amount,
               o."deliveryFee"     as delivery_fee,
               o."deliveryAddress" as delivery_address,
               o."createdAt"       as created_at,
               ub.name             as buyer_name,
               ub.email            as buyer_email,
               v."shopName"        as vendor_shop,
               bd."plateNo"        as boda_plate,
               uboda.name          as boda_name,
               pay.status::text    as pay_status,
               pay.method::text    as pay_method,
               pay.reference       as pay_ref,
               COUNT(*) OVER()     as total
        FROM "Order" o
        JOIN  "User"    ub    ON ub.id    = o."buyerId"
        JOIN  "Vendor"  v     ON v.id     = o."vendorId"
        LEFT JOIN "Boda"    bd    ON bd.id    = o."bodaId"
        LEFT JOIN "User"    uboda ON uboda.id = bd."userId"
        LEFT JOIN "Payment" pay   ON pay."orderId" = o.id
        ORDER BY o."createdAt" DESC
        LIMIT $1 OFFSET $2
    "#)
    .bind(per_page).bind(offset)
    .fetch_all(pool.as_ref()).await?;

    let total: i64 = rows.first().map(|r| r.get::<i64, _>("total")).unwrap_or(0);
    let pages = (total + per_page - 1) / per_page;
    let data: Vec<_> = rows.iter().map(row_to_json).collect();

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "data":     data,
        "total":    total,
        "page":     page,
        "per_page": per_page,
        "pages":    pages,
    })))
}

// ── 9. Single order ──────────────────────────────────────────────────────────
pub async fn get_order(
    pool: web::Data<PgPool>,
    auth: AuthUser,
    path: web::Path<String>,
) -> Result<HttpResponse, AppError> {
    if auth.role != "ADMIN" { return Err(AppError::Forbidden); }
    let order_id = path.into_inner();

    let r = sqlx::query(r#"
        SELECT o.id,
               o.status::text      as status,
               o."totalAmount"     as total_amount,
               o."deliveryFee"     as delivery_fee,
               o."deliveryAddress" as delivery_address,
               o."createdAt"       as created_at,
               ub.name             as buyer_name,
               ub.email            as buyer_email,
               v."shopName"        as vendor_shop,
               bd."plateNo"        as boda_plate,
               uboda.name          as boda_name,
               pay.status::text    as pay_status,
               pay.method::text    as pay_method,
               pay.reference       as pay_ref
        FROM "Order" o
        JOIN  "User"    ub    ON ub.id    = o."buyerId"
        JOIN  "Vendor"  v     ON v.id     = o."vendorId"
        LEFT JOIN "Boda"    bd    ON bd.id    = o."bodaId"
        LEFT JOIN "User"    uboda ON uboda.id = bd."userId"
        LEFT JOIN "Payment" pay   ON pay."orderId" = o.id
        WHERE o.id = $1
    "#)
    .bind(&order_id)
    .fetch_optional(pool.as_ref()).await?
    .ok_or(AppError::NotFound)?;

    let boda_plate = r.get::<Option<String>, _>("boda_plate");
    let boda_json = boda_plate.as_ref().map(|plate| serde_json::json!({
        "plateNo": plate,
        "user": { "name": r.get::<Option<String>, _>("boda_name").unwrap_or_default() },
    }));
    let pay_status = r.get::<Option<String>, _>("pay_status");
    let pay_json = pay_status.as_ref().map(|s| serde_json::json!({
        "status": s,
        "method": r.get::<Option<String>, _>("pay_method").unwrap_or_default(),
        "reference": r.get::<Option<String>, _>("pay_ref"),
    }));

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "id":              r.get::<String, _>("id"),
        "status":          r.get::<Option<String>, _>("status").unwrap_or_default(),
        "totalAmount":     r.get::<i32, _>("total_amount"),
        "deliveryFee":     r.get::<i32, _>("delivery_fee"),
        "deliveryAddress": r.get::<String, _>("delivery_address"),
        "createdAt":       r.get::<chrono::NaiveDateTime, _>("created_at"),
        "buyer":  { "name": r.get::<String, _>("buyer_name"), "email": r.get::<String, _>("buyer_email") },
        "vendor": { "shopName": r.get::<String, _>("vendor_shop") },
        "boda":    boda_json,
        "payment": pay_json,
    })))
}

// ── 10. Payments list ─────────────────────────────────────────────────────────
pub async fn list_payments(
    pool: web::Data<PgPool>,
    auth: AuthUser,
) -> Result<HttpResponse, AppError> {
    if auth.role != "ADMIN" { return Err(AppError::Forbidden); }

    let payments = sqlx::query(r#"
        SELECT p.id, p.amount, p.method::text as method,
               p.status::text as status, p.reference, p."createdAt" as created_at,
               o."totalAmount" as order_amount, o."deliveryAddress" as delivery_address,
               u.name as buyer_name, u.email as buyer_email
        FROM "Payment" p
        JOIN "Order" o ON o.id = p."orderId"
        JOIN "User"  u ON u.id = o."buyerId"
        ORDER BY p."createdAt" DESC
    "#)
    .fetch_all(pool.as_ref()).await?
    .into_iter()
    .map(|r| serde_json::json!({
        "id":        r.get::<String, _>("id"),
        "amount":    r.get::<i32, _>("amount"),
        "method":    r.get::<Option<String>, _>("method").unwrap_or_default(),
        "status":    r.get::<Option<String>, _>("status").unwrap_or_default(),
        "reference": r.get::<Option<String>, _>("reference"),
        "createdAt": r.get::<chrono::NaiveDateTime, _>("created_at"),
        "order": {
            "totalAmount":     r.get::<i32, _>("order_amount"),
            "deliveryAddress": r.get::<String, _>("delivery_address"),
        },
        "buyer": {
            "name":  r.get::<String, _>("buyer_name"),
            "email": r.get::<String, _>("buyer_email"),
        },
    }))
    .collect::<Vec<_>>();

    Ok(HttpResponse::Ok().json(payments))
}

// ── 10. Admin: all products (including hidden) ───────────────────────────────
pub async fn list_products(
    pool: web::Data<PgPool>,
    auth: AuthUser,
) -> Result<HttpResponse, AppError> {
    if auth.role != "ADMIN" { return Err(AppError::Forbidden); }

    let products = sqlx::query(r#"
        SELECT p.id, p.title, p.price,
               p.category::text as category,
               p."isAvailable" as is_available,
               p."createdAt" as created_at,
               p.photos,
               v."shopName" as shop_name,
               u.name as vendor_name
        FROM "Product" p
        JOIN "Vendor" v ON v.id = p."vendorId"
        JOIN "User"   u ON u.id = v."userId"
        ORDER BY p."createdAt" DESC
    "#)
    .fetch_all(pool.as_ref()).await?
    .into_iter()
    .map(|r| serde_json::json!({
        "id":          r.get::<String, _>("id"),
        "title":       r.get::<String, _>("title"),
        "price":       r.get::<i32, _>("price"),
        "category":    r.get::<Option<String>, _>("category").unwrap_or_default(),
        "isAvailable": r.get::<bool, _>("is_available"),
        "createdAt":   r.get::<chrono::NaiveDateTime, _>("created_at"),
        "photos":      r.get::<Vec<String>, _>("photos"),
        "vendor": {
            "shopName": r.get::<String, _>("shop_name"),
            "user": { "name": r.get::<String, _>("vendor_name") },
        },
    }))
    .collect::<Vec<_>>();

    Ok(HttpResponse::Ok().json(products))
}

// ── 11. Toggle product visibility ─────────────────────────────────────────────
pub async fn toggle_product(
    pool: web::Data<PgPool>,
    auth: AuthUser,
    path: web::Path<String>,
) -> Result<HttpResponse, AppError> {
    if auth.role != "ADMIN" { return Err(AppError::Forbidden); }
    let product_id = path.into_inner();
    sqlx::query(r#"UPDATE "Product" SET "isAvailable" = NOT "isAvailable" WHERE id = $1"#)
        .bind(&product_id)
        .execute(pool.as_ref()).await?;
    Ok(HttpResponse::Ok().json(serde_json::json!({ "success": true })))
}

// ── 12. Register new boda rider (admin only) ─────────────────────────────────
// Only an admin can create rider accounts.
pub async fn register_boda(
    pool: web::Data<PgPool>,
    auth: AuthUser,
    body: web::Json<RegisterBodaBody>,
) -> Result<HttpResponse, AppError> {
    if auth.role != "ADMIN" { return Err(AppError::Forbidden); }

    let hashed = hash(&body.password, DEFAULT_COST)
        .map_err(|_| AppError::BadRequest("Password hashing failed".to_string()))?;
    let user_id = Uuid::new_v4().to_string();
    let boda_id = Uuid::new_v4().to_string();

    sqlx::query(r#"
        INSERT INTO "User" (id, name, email, phone, password, role)
        VALUES ($1, $2, $3, $4, $5, 'BODA'::"Role")
    "#)
    .bind(&user_id)
    .bind(&body.name)
    .bind(&body.email)
    .bind(&body.phone)
    .bind(&hashed)
    .execute(pool.as_ref()).await
    .map_err(|_| AppError::BadRequest("Email already registered".to_string()))?;

    sqlx::query(r#"INSERT INTO "Boda" (id, "userId", "plateNo") VALUES ($1, $2, $3)"#)
        .bind(&boda_id)
        .bind(&user_id)
        .bind(&body.plate_no)
        .execute(pool.as_ref()).await?;

    Ok(HttpResponse::Created().json(serde_json::json!({
        "success": true,
        "bodaId":  boda_id,
        "userId":  user_id,
    })))
}
