// db.rs — PostgreSQL connection pool
//
// SQLx uses a pool to reuse existing database connections instead of opening
// a new TCP connection for every request (expensive). The pool is created once
// at startup, wrapped in actix_web::web::Data, and injected into every handler.
//
// Connection pooling is a core scalability concern covered in
// "Zero to Production in Rust" Chapter 3.

use sqlx::{postgres::PgPoolOptions, PgPool};

/// Creates a PostgreSQL connection pool with up to 10 concurrent connections.
/// Panics at startup if the database is unreachable — fail fast is preferable
/// to serving requests that will all fail on the first DB query.
pub async fn create_pool(database_url: &str) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(10)
        .connect(database_url)
        .await
}
