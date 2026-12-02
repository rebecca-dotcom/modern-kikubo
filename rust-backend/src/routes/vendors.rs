// routes/vendors.rs — Vendor profile endpoints
//
// GET /api/vendors/me  — authenticated vendor's own profile + active subscription
// GET /api/vendors/:id — public vendor page with their shop info

use actix_web::{web, HttpResponse};
use serde::Serialize;
use sqlx::PgPool;

use crate::{
    errors::AppError,
    middleware::auth::AuthUser,
    models::vendor::{Subscription, Vendor},
};

#[derive(Serialize)]
struct VendorProfile {
    vendor:       Vendor,
    subscription: Option<Subscription>,
}

/// GET /api/vendors/me
/// Returns the authenticated vendor's profile and their active subscription,
/// if any. The subscription's expiry date is used to show the renewal prompt
/// in the VendorDashboard.
pub async fn my_profile(
    pool: web::Data<PgPool>,
    auth: AuthUser,
) -> Result<HttpResponse, AppError> {
    if auth.role != "VENDOR" {
        return Err(AppError::Forbidden);
    }

    let vr = sqlx::query!(
        r#"SELECT id, "userId" as user_id, "shopName" as shop_name,
                  location, description, "isActive" as is_active, "createdAt" as created_at
           FROM "Vendor" WHERE "userId" = $1"#,
        auth.id
    )
    .fetch_optional(pool.as_ref())
    .await?
    .ok_or(AppError::NotFound)?;

    let vendor = Vendor {
        id:          vr.id.clone(),
        user_id:     vr.user_id,
        shop_name:   vr.shop_name,
        location:    vr.location,
        description: vr.description,
        is_active:   vr.is_active,
        created_at:  vr.created_at,
    };

    // Fetch the most recent ACTIVE subscription for this vendor, if any.
    let subscription = sqlx::query!(
        r#"SELECT id, "vendorId" as vendor_id, plan, amount,
                  status::text as status, "expiresAt" as expires_at, "paidAt" as paid_at
           FROM "Subscription"
           WHERE "vendorId" = $1 AND status = 'ACTIVE'::"SubStatus"
           ORDER BY "paidAt" DESC LIMIT 1"#,
        vr.id
    )
    .fetch_optional(pool.as_ref())
    .await?
    .map(|s| Subscription {
        id:         s.id,
        vendor_id:  s.vendor_id,
        plan:       s.plan,
        amount:     s.amount,
        status:     s.status.unwrap_or_default(),
        expires_at: s.expires_at,
        paid_at:    s.paid_at,
    });

    Ok(HttpResponse::Ok().json(VendorProfile { vendor, subscription }))
}

/// GET /api/vendors/:id — public profile for any vendor by id.
pub async fn get_vendor(
    pool: web::Data<PgPool>,
    path: web::Path<String>,
) -> Result<HttpResponse, AppError> {
    let id = path.into_inner();

    let vr = sqlx::query!(
        r#"SELECT id, "userId" as user_id, "shopName" as shop_name,
                  location, description, "isActive" as is_active, "createdAt" as created_at
           FROM "Vendor" WHERE id = $1"#,
        id
    )
    .fetch_optional(pool.as_ref())
    .await?
    .ok_or(AppError::NotFound)?;

    Ok(HttpResponse::Ok().json(Vendor {
        id:          vr.id,
        user_id:     vr.user_id,
        shop_name:   vr.shop_name,
        location:    vr.location,
        description: vr.description,
        is_active:   vr.is_active,
        created_at:  vr.created_at,
    }))
}
