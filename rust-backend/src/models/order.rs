// models/order.rs — Order, cart item, and payment data structures

use chrono::NaiveDateTime;
use serde::{Deserialize, Serialize};

/// An order row as stored in the database.
#[derive(Debug, Serialize, sqlx::FromRow, utoipa::ToSchema)]
pub struct Order {
    pub id:               String,
    pub buyer_id:         String,
    pub vendor_id:        String,
    pub boda_id:          Option<String>,
    pub status:           String,  // OrderStatus enum as text
    pub total_amount:     i32,
    pub delivery_fee:     i32,
    pub delivery_address: String,
    pub created_at:       NaiveDateTime,
    pub updated_at:       NaiveDateTime,
}

/// An individual item within an order.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct OrderItem {
    pub id:         String,
    pub order_id:   String,
    pub product_id: String,
    pub quantity:   i32,
    pub price:      i32,
}

/// One item in the buyer's shopping cart (from the checkout request).
#[derive(Debug, Deserialize)]
pub struct CartItem {
    pub product_id: String,
    pub quantity:   i32,
    pub price:      i32,
}

/// Request body for POST /api/payments/initiate.
/// Creates an order AND submits it to Pesapal in one step.
#[derive(Debug, Deserialize)]
pub struct CreateOrderInput {
    pub phone:            String,
    pub network:          String,  // "MTN" or "AIRTEL"
    pub amount:           i32,
    pub vendor_id:        String,
    pub delivery_address: String,
    pub items:            Vec<CartItem>,
}

/// Request body for PATCH /api/orders/:id
#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct UpdateOrderStatus {
    pub status: String, // e.g. "PREPARING", "PICKED_UP", "DELIVERED"
}
