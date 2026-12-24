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
#[derive(Debug, Serialize, sqlx::FromRow, utoipa::ToSchema)]
pub struct UserPublic {
    pub id:    String,
    pub name:  String,
    pub email: String,
    pub phone: String,
    pub role:  String,
}

/// Request body for POST /api/auth/register
#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct RegisterInput {
    pub name:     String,
    pub email:    String,
    pub phone:    String,
    pub password: String,
    /// Defaults to BUYER when not supplied.
    pub role:     Option<String>,
}

impl RegisterInput {
    pub fn validate(&self) -> Result<(), String> {
        let name = self.name.trim();
        if name.len() < 2 || name.len() > 100 {
            return Err("Name must be 2–100 characters".to_string());
        }
        if !self.email.contains('@') || !self.email.contains('.') {
            return Err("Invalid email address".to_string());
        }
        if self.password.len() < 8 {
            return Err("Password must be at least 8 characters".to_string());
        }
        let phone = self.phone.trim();
        if !phone.is_empty() && (phone.len() < 7 || phone.len() > 20) {
            return Err("Phone must be 7–20 characters".to_string());
        }
        // Admin and rider accounts are never self-service.
        if !matches!(self.role.as_deref(), None | Some("BUYER") | Some("VENDOR")) {
            return Err("Role must be BUYER or VENDOR".to_string());
        }
        Ok(())
    }
}

/// Request body for POST /api/auth/login
#[derive(Debug, Deserialize, utoipa::ToSchema)]
pub struct LoginInput {
    pub email:    String,
    pub password: String,
}

/// Response returned after a successful register or login.
#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct AuthResponse {
    pub token: String,
    pub user:  UserPublic,
}
