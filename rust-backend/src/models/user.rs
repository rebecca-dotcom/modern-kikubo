// models/user.rs — User data structures
//
// Separate structs for the database row (User) vs API shapes (UserPublic,
// AuthResponse) prevent the password hash from ever leaking to clients.
// This separation is a security best practice — the compiler enforces it.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

/// Full database row — contains the bcrypt password hash.
/// Never serialized directly in API responses.
#[allow(dead_code)]
pub struct User {
    pub id:         String,
    pub name:       String,
    pub email:      String,
    pub phone:      String,
    pub password:   String,  // bcrypt hash — NEVER include in API responses
    pub role:       String,
    pub created_at: DateTime<Utc>,
}

/// Safe public representation — password hash intentionally excluded.
#[derive(Debug, Serialize, sqlx::FromRow)]
pub struct UserPublic {
    pub id:    String,
    pub name:  String,
    pub email: String,
    pub phone: String,
    pub role:  String,
}

/// Request body for POST /api/auth/register
#[derive(Debug, Deserialize)]
pub struct RegisterInput {
    pub name:     String,
    pub email:    String,
    pub phone:    String,
    pub password: String,
    /// Defaults to BUYER when not supplied.
    pub role:     Option<String>,
}

/// Request body for POST /api/auth/login
#[derive(Debug, Deserialize)]
pub struct LoginInput {
    pub email:    String,
    pub password: String,
}

/// Response returned after a successful register or login.
#[derive(Debug, Serialize)]
pub struct AuthResponse {
    pub token: String,
    pub user:  UserPublic,
}
