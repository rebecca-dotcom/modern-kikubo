// models/vendor.rs — Vendor profile and subscription data structures

use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};

/// A vendor profile row as stored in the database.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Vendor {
    pub id:          String,
    pub user_id:     String,
    pub shop_name:   String,
    pub location:    String,
    pub description: Option<String>,
    pub is_active:   bool,
    pub created_at:  NaiveDateTime,
}

/// A subscription record for a vendor.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Subscription {
    pub id:         String,
    pub vendor_id:  String,
    pub plan:       String,   // "MONTHLY" | "QUARTERLY" | "YEARLY"
    pub amount:     i32,
    pub status:     String,   // SubStatus as text
    pub expires_at: NaiveDateTime,
    pub paid_at:    NaiveDateTime,
}

/// Request body for POST /api/vendors/register
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateShopInput {
    pub shop_name:   String,
    pub location:    String,
    pub description: Option<String>,
}

/// Request body for POST /api/subscriptions/pay
#[derive(Debug, Deserialize)]
pub struct SubscriptionPayInput {
    pub plan:     String,  // "MONTHLY" | "QUARTERLY" | "YEARLY"
    pub phone:    String,
    pub provider: String,  // "MTN" | "AIRTEL"
}
