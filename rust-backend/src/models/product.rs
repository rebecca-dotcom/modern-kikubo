// models/product.rs — Product catalogue data structures

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// A product row as stored in the database.
/// `photos` is a PostgreSQL text[] array mapped to Vec<String>.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct Product {
    pub id:           String,
    pub vendor_id:    String,
    pub title:        String,
    pub description:  Option<String>,
    pub price:        i32,
    pub category:     String,
    pub size:         Option<String>,
    pub condition:    String,
    pub photos:       Vec<String>,
    pub is_available: bool,
    pub created_at:   DateTime<Utc>,
}

/// Request body for POST /api/products
#[derive(Debug, Deserialize)]
pub struct CreateProductInput {
    pub title:       String,
    pub description: Option<String>,
    pub price:       i32,
    pub category:    String,   // "WOMEN" | "MEN" | "CHILDREN" | "SPORTS"
    pub size:        Option<String>,
    pub condition:   String,   // "NEW" | "LIKE_NEW" | "GOOD" | "FAIR"
    pub photos:      Vec<String>,
}
