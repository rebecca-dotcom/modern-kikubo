// main.rs — Modern Kikubo REST API (Rust / Actix-web)
//
// Architecture follows "Zero to Production in Rust" by Luca Palmieri:
//   - Configuration loaded from environment at startup (config.rs)
//   - Shared state (DB pool, settings) injected via web::Data
//   - Structured JSON logging via tracing + tracing-actix-web
//   - All routes registered through routes::configure()
//   - Errors mapped to HTTP responses via AppError (errors.rs)
//
// Stack:
//   actix-web 4   — async HTTP framework
//   SQLx 0.7      — compile-time-verified PostgreSQL queries
//   bcrypt 0.15   — password hashing
//   jsonwebtoken  — JWT signing / verification (HS256)
//   reqwest       — outbound HTTP (Pesapal, Cloudinary)
//   tracing       — structured telemetry / logging
//   actix-ws      — WebSocket real-time backend (Session 12)

use actix_cors::Cors;
use actix_web::{web, App, HttpServer};
use tokio::sync::broadcast;
use tracing_actix_web::TracingLogger;

mod config;
mod db;
mod email;
mod errors;
mod middleware;
mod models;
mod routes;

#[tokio::main]
async fn main() -> std::io::Result<()> {
    // Load environment variables from .env (no-op in production where real env vars exist).
    dotenv::dotenv().ok();

    // Load all settings from environment — panic early if required vars are missing.
    let settings = config::Settings::from_env()
        .expect("Failed to load configuration — check required env vars");

    // Initialise structured JSON logging (tracing).
    // LOG_LEVEL controls verbosity; defaults to "info".
    // In development, set LOG_LEVEL=debug for verbose output.
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| {
                    tracing_subscriber::EnvFilter::new(&settings.log_level)
                }),
        )
        .json()
        .init();

    tracing::info!("Connecting to database…");

    // Create a shared PostgreSQL connection pool.
    // max_connections(10) limits concurrent DB connections.
    let pool = db::create_pool(&settings.database_url)
        .await
        .expect("Failed to connect to PostgreSQL — check DATABASE_URL");

    tracing::info!(port = settings.port, "Starting Modern Kikubo API");

    // Wrap shared state in web::Data so Actix can inject it into handlers.
    let pool_data     = web::Data::new(pool);
    let settings_data = web::Data::new(settings.clone());
    let (broadcast_tx, _) = broadcast::channel::<String>(256);
    let broadcast_data    = web::Data::new(broadcast_tx);

    HttpServer::new(move || {
        // CORS: allow requests only from the configured frontend origin.
        // credentials: true lets the browser send the Authorization header.
        let cors = Cors::default()
            .allowed_origin(&settings.client_url)
            .allowed_methods(vec!["GET", "POST", "PUT", "PATCH", "DELETE", "OPTIONS"])
            .allowed_headers(vec![
                actix_web::http::header::AUTHORIZATION,
                actix_web::http::header::CONTENT_TYPE,
            ])
            .supports_credentials()
            .max_age(3600);

        App::new()
            // TracingLogger attaches a unique request_id and span to every request,
            // so log lines for a single request can be correlated in log aggregators.
            .wrap(TracingLogger::default())
            .wrap(cors)
            .wrap(actix_web::middleware::NormalizePath::trim())

            // Inject shared state into all handlers.
            .app_data(pool_data.clone())
            .app_data(settings_data.clone())
            .app_data(broadcast_data.clone())

            // Return a JSON error for malformed request bodies instead of plain text.
            .app_data(
                web::JsonConfig::default().error_handler(|err, _req| {
                    actix_web::error::InternalError::from_response(
                        err,
                        HttpResponse::BadRequest()
                            .json(serde_json::json!({ "error": "Invalid JSON in request body" })),
                    )
                    .into()
                }),
            )

            // Homepage — shows API info at the root URL.
            .route("/", web::get().to(|| async {
                HttpResponse::Ok().json(serde_json::json!({
                    "app":     "Modern Kikubo API",
                    "version": "1.0.0",
                    "stack":   "Rust / Actix-web 4 + SQLx + PostgreSQL",
                    "status":  "running",
                    "endpoints": {
                        "health":        "GET  /api/health",
                        "auth":          "POST /api/auth/register | /api/auth/login",
                        "products":      "GET  /api/products | /api/products/:id",
                        "orders":        "GET  /api/orders  | PATCH /api/orders/:id",
                        "vendors":       "GET  /api/vendors/me | /api/vendors/:id",
                        "subscriptions": "POST /api/subscriptions/pay",
                        "payments":      "POST /api/payments/initiate | GET /api/payments/verify/:id",
                        "delivery":      "GET  /api/delivery/orders | PATCH /api/delivery/orders/:id",
                        "websocket":     "GET  /ws"
                    }
                }))
            }))

            // Health check — used by Render's deployment checks and load balancers.
            .route("/api/health", web::get().to(|| async {
                HttpResponse::Ok().json(serde_json::json!({
                    "status": "ok",
                    "app":    "Modern Kikubo (Rust / Actix-web)"
                }))
            }))

            // Mount all API routes (auth, products, orders, vendors, admin, etc.)
            .configure(routes::configure)
    })
    .bind(format!("0.0.0.0:{}", settings.port))?
    .run()
    .await
}

// Re-export HttpResponse so routes/mod.rs can reference it without an extra use.
use actix_web::HttpResponse;
