// routes/subscriptions.rs — seller subscription plans.

use actix_web::{web, HttpResponse};
use chrono::Utc;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::{
    errors::AppError,
    middleware::auth::AuthUser,
    models::vendor::SubscriptionPayInput,
};

// Plan name, price in UGX, and length in days.
const PLANS: &[(&str, i32, i64)] = &[
    ("MONTHLY",   15_000,  30),
    ("QUARTERLY", 145_000,  90),
    ("YEARLY",    180_000, 365),
];

fn find_plan(key: &str) -> Option<(i32, i64)> {
    PLANS.iter()
        .find(|(k, _, _)| *k == key)
        .map(|(_, amount, days)| (*amount, *days))
}

// Records the payment and activates the shop.
pub async fn pay(
    pool: web::Data<PgPool>,
    auth: AuthUser,
    body: web::Json<SubscriptionPayInput>,
) -> Result<HttpResponse, AppError> {
    if auth.role != "VENDOR" {
        return Err(AppError::Forbidden);
    }

    let (amount, days) = find_plan(&body.plan)
        .ok_or_else(|| AppError::BadRequest("Invalid plan".to_string()))?;

    let vendor_id: String = sqlx::query(
        r#"SELECT id FROM "Vendor" WHERE "userId" = $1"#,
    )
    .bind(&auth.id)
    .fetch_optional(pool.as_ref())
    .await?
    .map(|r| r.get("id"))
    .ok_or(AppError::NotFound)?;

    let expires_at = Utc::now() + chrono::Duration::days(days);

    sqlx::query(
        r#"UPDATE "Subscription"
           SET status = 'EXPIRED'::"SubStatus"
           WHERE "vendorId" = $1 AND status = 'ACTIVE'::"SubStatus""#,
    )
    .bind(&vendor_id)
    .execute(pool.as_ref()).await?;

    let sub_id = Uuid::new_v4().to_string();
    sqlx::query(
        r#"INSERT INTO "Subscription" (id, "vendorId", plan, amount, "expiresAt", status)
           VALUES ($1, $2, $3, $4, $5, 'ACTIVE'::"SubStatus")"#,
    )
    .bind(&sub_id)
    .bind(&vendor_id)
    .bind(&body.plan)
    .bind(amount)
    .bind(expires_at.naive_utc())
    .execute(pool.as_ref()).await?;

    sqlx::query(
        r#"UPDATE "Vendor" SET "isActive" = true WHERE id = $1"#,
    )
    .bind(&vendor_id)
    .execute(pool.as_ref()).await?;

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "success":    true,
        "plan":       body.plan,
        "expires_at": expires_at,
    })))
}
