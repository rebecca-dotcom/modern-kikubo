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

use actix_web::{dev::Payload, FromRequest, HttpRequest};
use futures_util::future::{ready, Ready};
use jsonwebtoken::{decode, encode, Algorithm, DecodingKey, EncodingKey, Header, Validation};
use serde::{Deserialize, Serialize};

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

/// Actix-web extractor: validates the JWT and returns the AuthUser,
/// or rejects the request with 401 Unauthorized.
impl FromRequest for AuthUser {
    type Error  = AppError;
    type Future = Ready<Result<Self, Self::Error>>;

    fn from_request(req: &HttpRequest, _: &mut Payload) -> Self::Future {
        // Read JWT_SECRET from app-level config injected via web::Data.
        let secret = req
            .app_data::<actix_web::web::Data<Settings>>()
            .map(|s| s.jwt_secret.clone())
            .unwrap_or_default();

        // The client sends: "Authorization: Bearer <token>"
        // strip_prefix removes the "Bearer " part, leaving just the token string.
        let token = req
            .headers()
            .get("Authorization")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.strip_prefix("Bearer "))
            .map(|s| s.to_owned());

        match token {
            None => ready(Err(AppError::Unauthorized)),
            Some(t) => {
                let key = DecodingKey::from_secret(secret.as_bytes());
                // decode() verifies the signature AND the expiry (exp claim).
                // It returns Err if the token is tampered, expired, or malformed.
                match decode::<Claims>(&t, &key, &Validation::new(Algorithm::HS256)) {
                    Ok(data) => ready(Ok(AuthUser {
                        id:   data.claims.sub,
                        role: data.claims.role,
                    })),
                    Err(_) => ready(Err(AppError::Unauthorized)),
                }
            }
        }
    }
}
