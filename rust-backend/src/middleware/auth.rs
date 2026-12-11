// middleware/auth.rs — JWT authentication extractor
//
// Implements Actix-web's FromRequest trait so route handlers can receive
// an authenticated user by simply declaring `auth: AuthUser` as a parameter.
// This is the idiomatic Actix-web pattern — no global middleware needed.
//
// When a handler includes `auth: AuthUser`, Actix calls from_request() before
// the handler runs. If the token is missing or invalid, the request is rejected
// with 401 before the handler is ever invoked.
//
// (Covers Point 8: Authentication from the INCO course criteria)

use std::{future::Future, pin::Pin};

use actix_web::{dev::Payload, web, FromRequest, HttpRequest};
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};
use sqlx::{PgPool, Row};

use crate::{config::Settings, errors::AppError};

/// Claims embedded inside every JWT access token.
/// Only the user's id and role are stored — no sensitive data.
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Claims {
    pub sub:  String, // user id (the "subject" claim — standard JWT field)
    pub role: String, // ADMIN | VENDOR | BUYER | BODA
    pub exp:  usize,  // expiry timestamp in Unix seconds
}

/// Verified user identity — available in route handlers as a parameter.
#[derive(Debug, Clone)]
pub struct AuthUser {
    pub id:   String,
    pub role: String,
}

/// Creates a signed JWT for the given user.
/// Token expires in 7 days (604 800 seconds).
/// HS256 is the algorithm — symmetric HMAC-SHA256.
pub fn create_token(id: &str, role: &str, secret: &str) -> Result<String, AppError> {
    let exp = chrono::Utc::now()
        .checked_add_signed(chrono::Duration::days(7))
        .unwrap()
        .timestamp() as usize;

    let claims = Claims { sub: id.to_string(), role: role.to_string(), exp };

    encode(
        &Header::default(),
        &claims,
        &EncodingKey::from_secret(secret.as_bytes()),
    )
    .map_err(|e| AppError::Internal(e.to_string()))
}

/// Actix-web extractor: validates the JWT signature, then fetches the
/// current role from the database so role changes take effect immediately.
/// Returns 401 if the token is missing/invalid or the user no longer exists.
impl FromRequest for AuthUser {
    type Error  = AppError;
    type Future = Pin<Box<dyn Future<Output = Result<Self, Self::Error>>>>;

    fn from_request(req: &HttpRequest, _: &mut Payload) -> Self::Future {
        let secret = req
            .app_data::<web::Data<Settings>>()
            .map(|s| s.jwt_secret.clone())
            .unwrap_or_default();

        let pool = req.app_data::<web::Data<PgPool>>().cloned();

        // "Authorization: Bearer <token>"
        let token = req
            .headers()
            .get("Authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.strip_prefix("Bearer "))
            .map(|s| s.to_owned());

        Box::pin(async move {
            let t = token.ok_or(AppError::Unauthorized)?;

            // Verify signature and expiry — if either fails, reject immediately.
            let key  = DecodingKey::from_secret(secret.as_bytes());
            let data = decode::<Claims>(&t, &key, &Validation::new(Algorithm::HS256))
                .map_err(|_| AppError::Unauthorized)?;
            let user_id = data.claims.sub;

            // Fetch current role from DB — ensures role/account changes are live.
            let pool = pool.ok_or(AppError::Unauthorized)?;
            let row  = sqlx::query(r#"SELECT role::text as role FROM "User" WHERE id = $1"#)
                .bind(&user_id)
                .fetch_optional(pool.as_ref())
                .await
                .map_err(|_| AppError::Unauthorized)?
                .ok_or(AppError::Unauthorized)?;

            let role = row.get::<Option<String>, _>("role")
                .unwrap_or_else(|| "BUYER".to_string());

            Ok(AuthUser { id: user_id, role })
        })
    }
}
