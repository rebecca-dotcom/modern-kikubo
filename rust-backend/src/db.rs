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
    let pool = PgPoolOptions::new()
        .max_connections(10)
        .connect(database_url)
        .await?;

    sqlx::query(r#"
        CREATE TABLE IF NOT EXISTS "Review" (
            id          TEXT PRIMARY KEY,
            "orderId"   TEXT NOT NULL,
            "buyerId"   TEXT NOT NULL REFERENCES "User"(id),
            "productId" TEXT NOT NULL REFERENCES "Product"(id),
            rating      INT  NOT NULL CHECK (rating BETWEEN 1 AND 5),
            comment     TEXT,
            "createdAt" TIMESTAMPTZ NOT NULL DEFAULT NOW(),
            UNIQUE ("orderId", "productId")
        )
    "#)
    .execute(&pool)
    .await?;

    // Add view counter to Vendor table (idempotent — safe to run on every startup).
    sqlx::query(r#"ALTER TABLE "Vendor" ADD COLUMN IF NOT EXISTS views INTEGER NOT NULL DEFAULT 0"#)
        .execute(&pool)
        .await?;

    // Add AI-detected clothing attributes to Product table (idempotent).
    sqlx::query(r#"ALTER TABLE "Product" ADD COLUMN IF NOT EXISTS material TEXT"#)
        .execute(&pool).await?;
    sqlx::query(r#"ALTER TABLE "Product" ADD COLUMN IF NOT EXISTS length TEXT"#)
        .execute(&pool).await?;

    Ok(pool)
}
