/// Integration tests for the Modern Kikubo API.
///
/// Each test spins up a real Actix-web app connected to the local PostgreSQL
/// database (DATABASE_URL from .env). No mocking — if the DB is unreachable
/// the tests fail fast with a clear error.
///
/// Run with:  cargo test -- --test-threads=1
use actix_web::{test, web, App, middleware};
use serde_json::{json, Value};
use tokio::sync::broadcast;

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
        let (tx, _rx) = broadcast::channel::<String>(256);
        let pool_data      = web::Data::new(pool);
        let settings_data  = web::Data::new(settings);
        let broadcast_data = web::Data::new(tx);
        test::init_service(
            App::new()
                .wrap(middleware::NormalizePath::trim())
                .app_data(pool_data)
                .app_data(settings_data)
                .app_data(broadcast_data)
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

// ── Admin role enforcement ─────────────────────────────────────────────────────
//
// These tests verify that admin endpoints reject tokens that belong to non-admin
// users. They require a live database with a known BUYER or VENDOR account.
// Run with: cargo test -- --test-threads=1

#[actix_web::test]
async fn test_admin_routes_reject_non_admin_token() {
    let app = build_app!();

    // Register a fresh BUYER account for this test (UUID-derived phone avoids uniqueness conflicts)
    let uid = uuid::Uuid::new_v4();
    let email = format!("audit_buyer_{}@example.com", uid);
    let phone = format!("+256{}", &uid.to_string().replace('-', "")[..9]);
    let reg = test::TestRequest::post()
        .uri("/api/auth/register")
        .set_json(json!({
            "name":     "Audit Buyer",
            "email":    &email,
            "phone":    &phone,
            "password": "password123",
            "role":     "BUYER"
        }))
        .to_request();
    let reg_resp = test::call_service(&app, reg).await;
    assert_eq!(reg_resp.status(), 201, "setup: registration should succeed");
    let reg_body: Value = test::read_body_json(reg_resp).await;
    let token = reg_body["token"].as_str().expect("token missing");

    // Every admin route must return 403 for a BUYER token
    let admin_routes = vec![
        "/api/admin/stats",
        "/api/admin/users",
        "/api/admin/orders",
        "/api/admin/vendors",
        "/api/admin/bodas",
        "/api/admin/subscriptions",
        "/api/admin/payments",
        "/api/admin/products",
    ];
    for route in admin_routes {
        let req = test::TestRequest::get()
            .uri(route)
            .append_header(("Authorization", format!("Bearer {}", token)))
            .to_request();
        let resp = test::call_service(&app, req).await;
        assert_eq!(
            resp.status(), 403,
            "route {} should return 403 for BUYER role", route
        );
    }
}

#[actix_web::test]
async fn test_assign_rider_requires_admin() {
    let app = build_app!();

    // No token → must be rejected before the handler can touch the DB
    let req = test::TestRequest::patch()
        .uri("/api/delivery/00000000-0000-0000-0000-000000000000/assign")
        .set_json(json!({ "boda_id": "00000000-0000-0000-0000-000000000000" }))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), 401, "assign-rider endpoint requires authentication");
}

#[actix_web::test]
async fn test_review_creation_requires_buyer_role() {
    let app = build_app!();
    // Any non-BUYER should get 403 on POST /api/reviews
    let uid = uuid::Uuid::new_v4();
    let email = format!("audit_vendor_{}@example.com", uid);
    let phone = format!("+256{}", &uid.to_string().replace('-', "")[..9]);
    let reg = test::TestRequest::post()
        .uri("/api/auth/register")
        .set_json(json!({
            "name": "Audit Vendor", "email": &email,
            "phone": &phone, "password": "password123",
            "role": "VENDOR"
        }))
        .to_request();
    let reg_resp = test::call_service(&app, reg).await;
    assert_eq!(reg_resp.status(), 201, "setup: vendor registration should succeed");
    let reg_body: Value = test::read_body_json(reg_resp).await;
    let token = reg_body["token"].as_str().expect("token missing").to_owned();

    let req = test::TestRequest::post()
        .uri("/api/reviews")
        .append_header(("Authorization", format!("Bearer {}", token)))
        .set_json(json!({
            "order_id":   "00000000-0000-0000-0000-000000000000",
            "product_id": "00000000-0000-0000-0000-000000000000",
            "rating": 5
        }))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), 403, "VENDOR should not be able to submit a review");
}

#[actix_web::test]
async fn test_product_toggle_requires_admin() {
    let app = build_app!();
    // PATCH /api/admin/products/:id/toggle without a token → 401
    let req = test::TestRequest::patch()
        .uri("/api/admin/products/00000000-0000-0000-0000-000000000000/toggle")
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), 401);
}

#[actix_web::test]
async fn test_vendor_toggle_requires_admin() {
    let app = build_app!();
    // PATCH /api/admin/vendors/:id/activate without a token → 401
    let req = test::TestRequest::patch()
        .uri("/api/admin/vendors/00000000-0000-0000-0000-000000000000/activate")
        .set_json(json!({ "is_active": true }))
        .to_request();
    let resp = test::call_service(&app, req).await;
    assert_eq!(resp.status(), 401);
}

// ── Boda rider login fixture ──────────────────────────────────────────────────
//
// Seeds a BODA user directly in the DB (bypassing the admin-only registration
// endpoint), exercises the full login → /me path, then cleans up.
// Note: the DB enforces NOT NULL on phone, so phone is always present;
// the Option<String> handling in the Rust code is defensive for future schema
// changes.

#[actix_web::test]
async fn test_boda_rider_login_and_me() {
    use bcrypt::{hash, DEFAULT_COST};

    dotenv::dotenv().ok();
    let settings = modern_kikubo_api::config::Settings::from_env()
        .expect("Missing env vars");
    let pool = modern_kikubo_api::db::create_pool(&settings.database_url)
        .await
        .expect("Cannot connect to PostgreSQL");

    // Seed a BODA user + Boda record
    let uid     = uuid::Uuid::new_v4().to_string();
    let boda_id = uuid::Uuid::new_v4().to_string();
    let uid2    = uuid::Uuid::new_v4();
    let email   = format!("boda_fixture_{}@example.com", uid2);
    let phone   = format!("+256{}", &uid2.to_string().replace('-', "")[..9]);
    let hashed  = hash("bodapass123", DEFAULT_COST).unwrap();

    sqlx::query(
        r#"INSERT INTO "User" (id, name, email, phone, password, role)
           VALUES ($1, $2, $3, $4, $5, 'BODA'::"Role")"#,
    )
    .bind(&uid).bind("Fixture Rider").bind(&email).bind(&phone).bind(&hashed)
    .execute(&pool).await.expect("insert User fixture");

    sqlx::query(r#"INSERT INTO "Boda" (id, "userId", "plateNo") VALUES ($1, $2, $3)"#)
        .bind(&boda_id).bind(&uid).bind("UG000T")
        .execute(&pool).await.expect("insert Boda fixture");

    // ── assertions ───────────────────────────────────────────────────────────
    let app = build_app!();

    let login = test::call_service(&app,
        test::TestRequest::post()
            .uri("/api/auth/login")
            .set_json(json!({ "email": &email, "password": "bodapass123" }))
            .to_request(),
    ).await;
    assert_eq!(login.status(), 200, "boda rider should be able to log in");
    let body: Value = test::read_body_json(login).await;
    assert_eq!(body["user"]["role"], "BODA", "role must be BODA");
    assert_eq!(body["user"]["phone"], phone, "phone must round-trip correctly");

    let token = body["token"].as_str().expect("token missing");

    let me = test::call_service(&app,
        test::TestRequest::get()
            .uri("/api/auth/me")
            .append_header(("Authorization", format!("Bearer {}", token)))
            .to_request(),
    ).await;
    assert_eq!(me.status(), 200, "/api/auth/me must work for boda rider");
    let me_body: Value = test::read_body_json(me).await;
    assert_eq!(me_body["role"], "BODA");

    // ── cleanup ──────────────────────────────────────────────────────────────
    sqlx::query(r#"DELETE FROM "Boda" WHERE id = $1"#)
        .bind(&boda_id).execute(&pool).await.ok();
    sqlx::query(r#"DELETE FROM "User" WHERE id = $1"#)
        .bind(&uid).execute(&pool).await.ok();
}
