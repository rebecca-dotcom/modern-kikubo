/// Integration tests for the Modern Kikubo API.
///
/// Each test spins up a real Actix-web app connected to the local PostgreSQL
/// database (DATABASE_URL from .env). No mocking — if the DB is unreachable
/// the tests fail fast with a clear error.
///
/// Run with:  cargo test -- --test-threads=1
use actix_web::{test, web, App, middleware};
use serde_json::{json, Value};

// ── Helpers ──────────────────────────────────────────────────────────────────

/// Load .env and return a configured test service backed by the real DB.
macro_rules! build_app {
    () => {{
        dotenv::dotenv().ok();
        let settings = modern_kikubo_api::config::Settings::from_env()
            .expect("Missing env vars — copy .env.example to .env");
        let pool = modern_kikubo_api::db::create_pool(&settings.database_url)
            .await
            .expect("Cannot connect to PostgreSQL — is it running?");
        let pool_data     = web::Data::new(pool);
        let settings_data = web::Data::new(settings);
        test::init_service(
            App::new()
                .wrap(middleware::NormalizePath::trim())
                .app_data(pool_data)
                .app_data(settings_data)
                .route("/api/health", web::get().to(|| async {
                    actix_web::HttpResponse::Ok()
                        .json(json!({ "status": "ok" }))
                }))
                .configure(modern_kikubo_api::routes::configure),
        )
        .await
    }};
}

// ── Health ────────────────────────────────────────────────────────────────────

#[actix_web::test]
async fn test_health_check_returns_200() {
    let app = build_app!();
    let req = test::TestRequest::get().uri("/api/health").to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), 200);
}

// ── Products (public) ─────────────────────────────────────────────────────────

#[actix_web::test]
async fn test_product_list_is_public() {
    let app = build_app!();
    let req = test::TestRequest::get().uri("/api/products").to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), 200);
    let body: Value = test::read_body_json(resp).await;
    assert!(body.is_array(), "products endpoint should return a JSON array");
}

#[actix_web::test]
async fn test_product_detail_not_found() {
    let app = build_app!();
    let req = test::TestRequest::get()
        .uri("/api/products/00000000-0000-0000-0000-000000000000")
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), 404);
}

// ── Auth ──────────────────────────────────────────────────────────────────────

#[actix_web::test]
async fn test_login_with_wrong_password_returns_401() {
    let app = build_app!();
    let req = test::TestRequest::post()
        .uri("/api/auth/login")
        .set_json(json!({
            "email":    "nonexistent@example.com",
            "password": "wrongpassword"
        }))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), 401);
}

#[actix_web::test]
async fn test_register_missing_fields_returns_400() {
    let app = build_app!();
    let req = test::TestRequest::post()
        .uri("/api/auth/register")
        .set_json(json!({ "email": "test@example.com" })) // missing name, password, phone
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), 400);
}

// ── Protected routes — no token ───────────────────────────────────────────────

#[actix_web::test]
async fn test_orders_requires_auth() {
    let app = build_app!();
    let req = test::TestRequest::get().uri("/api/orders").to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), 401);
}

#[actix_web::test]
async fn test_vendor_me_requires_auth() {
    let app = build_app!();
    let req = test::TestRequest::get().uri("/api/vendors/me").to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), 401);
}

#[actix_web::test]
async fn test_admin_stats_requires_auth() {
    let app = build_app!();
    let req = test::TestRequest::get().uri("/api/admin/stats").to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), 401);
}

#[actix_web::test]
async fn test_create_product_requires_auth() {
    let app = build_app!();
    let req = test::TestRequest::post()
        .uri("/api/products")
        .set_json(json!({
            "title": "Test item", "price": 10000,
            "category": "WOMEN", "condition": "GOOD", "size": "M"
        }))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), 401);
}

// ── Auth flow ─────────────────────────────────────────────────────────────────

#[actix_web::test]
async fn test_me_endpoint_requires_auth() {
    let app = build_app!();
    let req = test::TestRequest::get().uri("/api/auth/me").to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), 401);
}
