// routes/auth.rs — sign-up, login and current user.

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

#[utoipa::path(
    post, path = "/api/auth/register",
    request_body = RegisterInput,
    responses(
        (status = 201, description = "Account created", body = AuthResponse),
        (status = 400, description = "Validation error or duplicate email/phone"),
    ),
    tag = "Auth"
)]
// Passwords are stored only as bcrypt hashes.
pub async fn register(
    pool:     web::Data<PgPool>,
    settings: web::Data<Settings>,
    body:     web::Json<RegisterInput>,
) -> Result<HttpResponse, AppError> {
    body.validate().map_err(AppError::BadRequest)?;
    let hashed = hash(&body.password, DEFAULT_COST)
        .map_err(|e| AppError::Internal(e.to_string()))?;

    let role = body.role.clone().unwrap_or_else(|| "BUYER".to_string());
    let id   = Uuid::new_v4().to_string();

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

#[utoipa::path(
    post, path = "/api/auth/login",
    request_body = LoginInput,
    responses(
        (status = 200, description = "Login successful", body = AuthResponse),
        (status = 401, description = "Invalid credentials"),
    ),
    tag = "Auth"
)]
// Returns a signed token (JWT) that proves who the user is.
pub async fn login(
    pool:     web::Data<PgPool>,
    settings: web::Data<Settings>,
    body:     web::Json<LoginInput>,
) -> Result<HttpResponse, AppError> {
    let row = sqlx::query(
        r#"SELECT id, name, email, phone, password, role::text as role
           FROM "User" WHERE email = $1"#,
    )
    .bind(&body.email)
    .fetch_optional(pool.as_ref())
    .await?
    .ok_or(AppError::Unauthorized)?;

    let valid = verify(&body.password, &row.get::<String, _>("password"))
        .map_err(|e| AppError::Internal(e.to_string()))?;

    if !valid {
        return Err(AppError::Unauthorized);
    }

    let role: String = row.get::<Option<String>, _>("role").unwrap_or_else(|| "BUYER".to_string());
    let id: String   = row.get("id");
    let token = create_token(&id, &role, &settings.jwt_secret)?;

    Ok(HttpResponse::Ok().json(AuthResponse {
        token,
        user: UserPublic {
            id,
            name:  row.get("name"),
            email: row.get("email"),
            phone: row.get::<Option<String>, _>("phone").unwrap_or_default(),
            role,
        },
    }))
}

#[utoipa::path(
    get, path = "/api/auth/me",
    responses(
        (status = 200, description = "Current authenticated user", body = UserPublic),
        (status = 401, description = "Missing or invalid token"),
    ),
    security(("BearerAuth" = [])),
    tag = "Auth"
)]
// Returns the user the token belongs to.
pub async fn me(
    pool: web::Data<PgPool>,
    auth: AuthUser,
) -> Result<HttpResponse, AppError> {
    let row = sqlx::query(
        r#"SELECT id, name, email, phone, role::text as role
           FROM "User" WHERE id = $1"#,
    )
    .bind(&auth.id)
    .fetch_optional(pool.as_ref())
    .await?
    .ok_or(AppError::NotFound)?;

    Ok(HttpResponse::Ok().json(UserPublic {
        id:    row.get("id"),
        name:  row.get("name"),
        email: row.get("email"),
        phone: row.get::<Option<String>, _>("phone").unwrap_or_default(),
        role:  row.get::<Option<String>, _>("role").unwrap_or_else(|| "BUYER".to_string()),
    }))
}
