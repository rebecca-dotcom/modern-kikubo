// errors.rs — Centralised error type
//
// Using `thiserror` to derive std::error::Error from an enum, then implementing
// actix_web::ResponseError to convert our errors into HTTP responses automatically.
//
// This is the error-handling pattern from "Zero to Production in Rust":
// define one AppError enum, impl ResponseError once, and every handler
// can return Result<HttpResponse, AppError> without duplicating status-code logic.
// (Covers Point 7: Error Handling from the INCO course criteria)

use actix_web::HttpResponse;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum AppError {
    #[error("Resource not found")]
    NotFound,

    #[error("Unauthorized — missing or invalid token")]
    Unauthorized,

    #[error("Forbidden — insufficient role")]
    Forbidden,

    #[error("Bad request: {0}")]
    BadRequest(String),

    /// Wraps sqlx::Error so the ? operator works in handlers.
    #[error("Database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("Internal server error: {0}")]
    Internal(String),
}

/// Converts AppError into an HTTP response with the appropriate status code.
/// Actix-web calls this automatically when a handler returns Err(AppError).
/// Internal details (stack traces, SQL errors) are logged but not sent to
/// the client — exposing internals is a security vulnerability.
impl actix_web::ResponseError for AppError {
    fn error_response(&self) -> HttpResponse {
        // Log server-side errors with full context.
        match self {
            AppError::Database(e)  => tracing::error!("DB error: {e}"),
            AppError::Internal(e)  => tracing::error!("Internal error: {e}"),
            _ => {}
        }

        let body = serde_json::json!({ "error": self.to_string() });

        match self {
            AppError::NotFound      => HttpResponse::NotFound().json(body),
            AppError::Unauthorized  => HttpResponse::Unauthorized().json(body),
            AppError::Forbidden     => HttpResponse::Forbidden().json(body),
            AppError::BadRequest(_) => HttpResponse::BadRequest().json(body),
            AppError::Database(_)
            | AppError::Internal(_) => HttpResponse::InternalServerError()
                                           .json(serde_json::json!({ "error": "Internal server error" })),
        }
    }
}
