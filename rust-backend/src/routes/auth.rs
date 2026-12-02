// routes/auth.rs — Authentication handlers
//
// Three endpoints:
//   POST /api/auth/register — create account, return JWT
//   POST /api/auth/login    — verify credentials, return JWT
//   GET  /api/auth/me       — return authenticated user's profile
//
// Security notes:
//   - Passwords are hashed with bcrypt (cost 10) before storage.
//   - Login returns the same 401 error whether the email or password is wrong
//     to prevent credential enumeration (revealing which one failed).
//   - The SELECT in /me explicitly excludes the password hash column.

use actix_web::{web, HttpResponse};
use bcrypt::{hash, verify, DEFAULT_COST};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::{
    config::Settings,
    errors::AppError,
    middleware::auth::{create_token, AuthUser},
    models::user::{AuthResponse, LoginInput, RegisterInput, UserPublic},
};

/// POST /api/auth/register
/// Creates a new user and returns a signed JWT immediately,
/// so the user is logged in right after registration.
pub async fn register(
    pool:     web::Data<PgPool>,
    settings: web::Data<Settings>,
    body:     web::Json<RegisterInput>,
) -> Result<HttpResponse, AppError> {
    // Hash the password before storing it — storing plaintext is a security vulnerability.
    let hashed = hash(&body.password, DEFAULT_COST)
        .map_err(|e| AppError::Internal(e.to_string()))?;

    let role = body.role.clone().unwrap_or_else(|| "BUYER".to_string());
    let id   = Uuid::new_v4().to_string();

    // Insert the new user and return the public fields in one query.
    // Uses query() (non-macro) because SQLx macro can't map Rust String → Postgres "Role" enum.
    let result = sqlx::query(
        r#"
        INSERT INTO "User" (id, name, email, phone, password, role)
        VALUES ($1, $2, $3, $4, $5, $6::"Role")
        RETURNING id, name, email, phone, role::text as role
        "#,
    )
    .bind(&id)
    .bind(&body.name)
    .bind(&body.email)
    .bind(&body.phone)
    .bind(&hashed)
    .bind(&role)
    .fetch_one(pool.as_ref())
    .await
    .map_err(|e| {
        // PostgreSQL unique-constraint error means email or phone already registered.
        if e.to_string().contains("unique") || e.to_string().contains("duplicate") {
            AppError::BadRequest("Email or phone already registered".to_string())
        } else {
            AppError::Database(e)
        }
    })?;

    let user = UserPublic {
        id:    result.get("id"),
        name:  result.get("name"),
        email: result.get("email"),
        phone: result.get("phone"),
        role:  result.get::<Option<String>, _>("role").unwrap_or_else(|| "BUYER".to_string()),
    };
    let token = create_token(&user.id, &user.role, &settings.jwt_secret)?;

    Ok(HttpResponse::Created().json(AuthResponse { token, user }))
}

/// POST /api/auth/login
/// Verifies email + password and returns a fresh JWT.
pub async fn login(
    pool:     web::Data<PgPool>,
    settings: web::Data<Settings>,
    body:     web::Json<LoginInput>,
) -> Result<HttpResponse, AppError> {
    // Fetch the user row including the password hash for comparison.
    let row = sqlx::query!(
        r#"SELECT id, name, email, phone, password, role::text as role
           FROM "User" WHERE email = $1"#,
        body.email
    )
    .fetch_optional(pool.as_ref())
    .await?;

    let user = row.ok_or(AppError::Unauthorized)?;

    // bcrypt::verify compares the plaintext password against the stored hash.
    // Returns false if the password is wrong; Err if the hash is malformed.
    let valid = verify(&body.password, &user.password)
        .map_err(|e| AppError::Internal(e.to_string()))?;

    if !valid {
        // Same error as "user not found" — avoids leaking whether the email exists.
        return Err(AppError::Unauthorized);
    }

    let role  = user.role.unwrap_or_else(|| "BUYER".to_string());
    let token = create_token(&user.id, &role, &settings.jwt_secret)?;

    Ok(HttpResponse::Ok().json(AuthResponse {
        token,
        user: UserPublic { id: user.id, name: user.name, email: user.email, phone: user.phone, role },
    }))
}

/// GET /api/auth/me
/// Returns the authenticated user's own profile.
/// AuthUser extractor validates the JWT; req.user.id comes from the token.
pub async fn me(
    pool: web::Data<PgPool>,
    auth: AuthUser,
) -> Result<HttpResponse, AppError> {
    // SELECT explicitly excludes password — it is never sent to the client.
    let user = sqlx::query_as!(
        UserPublic,
        r#"SELECT id, name, email, phone, role::text as "role!"
           FROM "User" WHERE id = $1"#,
        auth.id
    )
    .fetch_optional(pool.as_ref())
    .await?
    .ok_or(AppError::NotFound)?;

    Ok(HttpResponse::Ok().json(user))
}
