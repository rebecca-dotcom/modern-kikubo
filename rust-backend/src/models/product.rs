// models/product.rs — Product catalogue data structures

use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};

/// A product row as stored in the database.
/// `photos` is a PostgreSQL text[] array mapped to Vec<String>.
#[derive(Debug, Serialize, sqlx::FromRow, utoipa::ToSchema)]
pub struct Product {
    pub id:           String,
    pub vendor_id:    String,
    pub title:        String,
    pub description:  Option<String>,
    pub price:        i32,
    pub category:     String,
    pub size:         Option<String>,
    pub material:     Option<String>,
    pub length:       Option<String>,
    pub condition:    String,
    pub photos:       Vec<String>,
    pub is_available: bool,
    pub created_at:   NaiveDateTime,
    /// Shop name and location, shown to buyers.
    #[sqlx(skip)]
    pub vendor:       Option<ProductVendor>,
}

/// The public part of a seller's shop.
#[derive(Debug, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct ProductVendor {
    pub shop_name: String,
    pub location:  String,
}

/// Request body for POST /api/products
#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct CreateProductInput {
    pub title:       String,
    pub description: Option<String>,
    pub price:       i32,
    pub category:    String,
    pub size:        Option<String>,
    pub condition:   String,
    pub photos:      Vec<String>,
}

/// Request body for PATCH /api/products/:id — all fields optional
#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct UpdateProductInput {
    pub title:       Option<String>,
    pub description: Option<String>,
    pub price:       Option<i32>,
    pub category:    Option<String>,
    pub size:        Option<String>,
    pub condition:   Option<String>,
    pub photos:      Option<Vec<String>>,
}
