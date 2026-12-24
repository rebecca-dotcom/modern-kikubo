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

    // Creates the base tables on an empty database (one-click deploy).
    sqlx::raw_sql(include_str!("schema.sql")).execute(&pool).await?;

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

    ensure_admin(&pool).await?;

    Ok(pool)
}

/// Creates the first admin from ADMIN_EMAIL and ADMIN_PASSWORD. Never changes an existing account.
async fn ensure_admin(pool: &PgPool) -> Result<(), sqlx::Error> {
    let email = std::env::var("ADMIN_EMAIL").unwrap_or_default().trim().to_string();
    let password = std::env::var("ADMIN_PASSWORD").unwrap_or_default();
    if email.is_empty() || password.len() < 8 {
        return Ok(());
    }
    let hashed = bcrypt::hash(&password, bcrypt::DEFAULT_COST)
        .map_err(|e| sqlx::Error::Protocol(e.to_string()))?;
    let id = uuid::Uuid::new_v4().to_string();
    sqlx::query(
        r#"INSERT INTO "User" (id, name, email, phone, password, role)
           VALUES ($1, 'Admin', $2, $3, $4, 'ADMIN'::"Role")
           ON CONFLICT (email) DO NOTHING"#,
    )
    .bind(&id)
    .bind(&email)
    .bind(format!("admin-{id}"))
    .bind(&hashed)
    .execute(pool)
    .await?;
    Ok(())
}
