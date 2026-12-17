// routes/mod.rs — Route registration
//
// configure() is called once in main.rs to mount every route module
// under its /api/* prefix. This keeps main.rs clean and makes it
// easy to see the full API surface in one place.

pub mod admin;
pub mod auth;
pub mod delivery;
pub mod orders;
pub mod payments;
pub mod products;
pub mod reviews;
pub mod subscriptions;
pub mod vendors;
pub mod ws;

use actix_governor::{Governor, GovernorConfigBuilder, KeyExtractor, SimpleKeyExtractionError};
use actix_web::{dev::ServiceRequest, web};

/// Extracts the real client IP, preferring X-Forwarded-For (Render proxy).
/// Falls back to "unknown" in test environments where there is no peer address.
#[derive(Clone)]
struct RealIpExtractor;

impl KeyExtractor for RealIpExtractor {
    type Key = String;
    type KeyExtractionError = SimpleKeyExtractionError<&'static str>;

    fn extract(&self, req: &ServiceRequest) -> Result<Self::Key, Self::KeyExtractionError> {
        let ip = req.headers()
            .get("X-Forwarded-For")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.split(',').next())
            .map(|s| s.trim().to_string())
            .or_else(|| req.peer_addr().map(|a| a.ip().to_string()))
            .unwrap_or_else(|| "unknown".to_string());
        Ok(ip)
    }
}

/// Mounts all API routes onto the Actix-web service configuration.
pub fn configure(cfg: &mut web::ServiceConfig) {
    let auth_governor = GovernorConfigBuilder::default()
        .key_extractor(RealIpExtractor)
        .per_second(5)
        .burst_size(10)
        .finish()
        .unwrap();

    cfg
        // Authentication — rate-limited to protect against brute-force
        .service(web::scope("/api/auth")
            .wrap(Governor::new(&auth_governor))
            .route("/register", web::post().to(auth::register))
            .route("/login",    web::post().to(auth::login))
            .route("/me",       web::get().to(auth::me)))

        // Product catalogue — public reads, vendor writes
        .service(web::scope("/api/products")
            .route("",               web::get().to(products::list))
            .route("",               web::post().to(products::create))
            .route("/{id}",          web::get().to(products::get_one))
            .route("/{id}",          web::patch().to(products::update))
            .route("/{id}",          web::delete().to(products::delete))
            .route("/{id}/reviews",  web::get().to(reviews::list_for_product)))

        // Reviews — buyers submit after delivery
        .service(web::scope("/api/reviews")
            .route("", web::post().to(reviews::create)))

        // Orders — role-filtered list + status updates
        .service(web::scope("/api/orders")
            .route("",      web::get().to(orders::list))
            .route("/{id}", web::patch().to(orders::update_status)))

        // Vendor profiles and stats
        .service(web::scope("/api/vendors")
            .route("/register", web::post().to(vendors::create_shop))
            .route("/me",       web::get().to(vendors::my_profile))
            .route("/{id}",     web::get().to(vendors::get_vendor)))

        // Admin dashboard
        .service(web::scope("/api/admin")
            .route("/stats",                   web::get().to(admin::stats))
            .route("/users",                   web::get().to(admin::list_users))
            .route("/orders",                  web::get().to(admin::list_orders))
            .route("/orders/{id}",             web::get().to(admin::get_order))
            .route("/vendors",                 web::get().to(admin::list_vendors))
            .route("/vendors/{id}/activate",   web::patch().to(admin::toggle_vendor))
            .route("/bodas",                   web::get().to(admin::list_bodas))
            .route("/bodas",                   web::post().to(admin::register_boda))
            .route("/bodas/{id}/activate",     web::patch().to(admin::toggle_boda))
            .route("/subscriptions",           web::get().to(admin::list_subscriptions))
            .route("/payments",                web::get().to(admin::list_payments))
            .route("/products",                web::get().to(admin::list_products))
            .route("/products/{id}/toggle",    web::patch().to(admin::toggle_product)))

        // Subscription plan payments
        .service(web::scope("/api/subscriptions")
            .route("/pay", web::post().to(subscriptions::pay)))

        // Pesapal payment integration
        .service(web::scope("/api/payments")
            .route("/initiate",         web::post().to(payments::initiate))
            .route("/verify/{id}",      web::get().to(payments::verify)))

        // Boda (motorcycle delivery) rider endpoints
        .service(web::scope("/api/delivery")
            .route("/orders",         web::get().to(delivery::list_orders))
            .route("/orders/{id}",    web::patch().to(delivery::update_status))
            .route("/{id}/assign",    web::patch().to(delivery::assign_boda)))

        // WebSocket — real-time order status notifications (Session 12)
        .route("/ws", web::get().to(ws::ws_handler))

        // AI key diagnostic — public, returns Gemini status
        .route("/api/ai-test", web::get().to(products::ai_test))

        // AI vision diagnostic — tests image analysis on a real product photo
        .route("/api/ai-vision-test", web::get().to(products::ai_vision_test));
}
