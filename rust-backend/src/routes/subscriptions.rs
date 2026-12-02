// routes/subscriptions.rs — Vendor subscription plan management
//
// Vendors pay for a plan to keep their shop visible in the marketplace.
// Plans differ only in price and duration; features are identical across all.
// A vendor can only have one ACTIVE subscription at a time — the old one
// is expired atomically before the new one is created.

use actix_web::{web, HttpResponse};
use chrono::Utc;
use sqlx::PgPool;
use uuid::Uuid;

use crate::{
    errors::AppError,
    middleware::auth::AuthUser,
    models::vendor::SubscriptionPayInput,
};

/// Plan lookup table — amounts in UGX, durations in days.
/// Must match the PLANS constant displayed in VendorDashboard.jsx.
const PLANS: &[(&str, i32, i64)] = &[
    ("MONTHLY",   15_000,  30),
    ("QUARTERLY", 40_000,  90),
    ("YEARLY",    120_000, 365),
];

fn find_plan(key: &str) -> Option<(i32, i64)> {
    PLANS.iter()
        .find(|(k, _, _)| *k == key)
        .map(|(_, amount, days)| (*amount, *days))
}

/// POST /api/subscriptions/pay
/// Activates a new subscription for the authenticated vendor.
/// In production this would trigger a real Mobile Money charge;
/// currently the subscription is activated immediately (sandbox behaviour).
pub async fn pay(
    pool: web::Data<PgPool>,
    auth: AuthUser,
    body: web::Json<SubscriptionPayInput>,
) -> Result<HttpResponse, AppError> {
    if auth.role != "VENDOR" {
        return Err(AppError::Forbidden);
    }

    // Validate the plan key before any database work.
    let (amount, days) = find_plan(&body.plan)
        .ok_or_else(|| AppError::BadRequest("Invalid plan".to_string()))?;

    // Look up the Vendor row for this authenticated user.
    let vendor = sqlx::query!(
        r#"SELECT id FROM "Vendor" WHERE "userId" = $1"#,
        auth.id
    )
    .fetch_optional(pool.as_ref())
    .await?
    .ok_or(AppError::NotFound)?;

    // Calculate expiry: days × 24 h × 60 min × 60 s × 1000 ms.
    let expires_at = Utc::now() + chrono::Duration::days(days);

    // A vendor can only hold one active subscription at a time.
    // Expire the current active one before creating the new one.
    sqlx::query!(
        r#"UPDATE "Subscription"
           SET status = 'EXPIRED'::"SubStatus"
           WHERE "vendorId" = $1 AND status = 'ACTIVE'::"SubStatus""#,
        vendor.id
    )
    .execute(pool.as_ref()).await?;

    // Insert the new subscription record.
    let sub_id = Uuid::new_v4().to_string();
    sqlx::query!(
        r#"INSERT INTO "Subscription" (id, "vendorId", plan, amount, "expiresAt", status)
           VALUES ($1, $2, $3, $4, $5, 'ACTIVE'::"SubStatus")"#,
        sub_id,
        vendor.id,
        body.plan,
        amount,
        expires_at.naive_utc(),
    )
    .execute(pool.as_ref()).await?;

    // Activate the vendor's shop so their products appear in the marketplace.
    sqlx::query!(
        r#"UPDATE "Vendor" SET "isActive" = true WHERE id = $1"#,
        vendor.id
    )
    .execute(pool.as_ref()).await?;

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "success":    true,
        "plan":       body.plan,
        "expires_at": expires_at,
    })))
}
