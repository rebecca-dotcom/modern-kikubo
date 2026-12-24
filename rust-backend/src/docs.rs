// docs.rs — builds the interactive API documentation (Swagger).

use utoipa::{
    openapi::security::{Http, HttpAuthScheme, SecurityScheme},
    Modify, OpenApi,
};

use crate::{
    models::{
        order::{Order, OrderLine, OrderProduct, UpdateOrderStatus},
        product::{CreateProductInput, Product, UpdateProductInput},
        user::{AuthResponse, LoginInput, RegisterInput, UserPublic},
    },
    routes,
};

#[derive(OpenApi)]
#[openapi(
    info(
        title = "Modern Kikubo API",
        version = "1.0.0",
        description = "Kikubo marketplace REST API — authentication, products, orders, vendors \
                       and admin dashboard. Authenticate via POST /api/auth/login, then copy \
                       the token and click Authorize (top right) to test protected endpoints."
    ),
    paths(
        routes::auth::register,
        routes::auth::login,
        routes::auth::me,
        routes::products::list,
        routes::products::get_one,
        routes::products::create,
        routes::products::update,
        routes::products::delete,
        routes::orders::list,
        routes::orders::update_status,
        routes::admin::stats,
        routes::admin::list_users,
        routes::admin::list_orders,
    ),
    components(
        schemas(
            RegisterInput, LoginInput, AuthResponse, UserPublic,
            Product, CreateProductInput, UpdateProductInput,
            Order, OrderLine, OrderProduct, UpdateOrderStatus,
        )
    ),
    tags(
        (name = "Auth",     description = "Register, login, get current user"),
        (name = "Products", description = "Product catalogue — public read, vendor write"),
        (name = "Orders",   description = "Order management — results filtered by role"),
        (name = "Admin",    description = "Admin dashboard — ADMIN role required for all"),
    ),
    modifiers(&BearerAuth)
)]
pub struct ApiDoc;

struct BearerAuth;

impl Modify for BearerAuth {
    fn modify(&self, openapi: &mut utoipa::openapi::OpenApi) {
        let components = openapi.components.get_or_insert_with(Default::default);
        components.add_security_scheme(
            "BearerAuth",
            SecurityScheme::Http(Http::new(HttpAuthScheme::Bearer)),
        );
    }
}
