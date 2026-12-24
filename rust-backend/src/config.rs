// config.rs — Application configuration
//
// All runtime settings are loaded from environment variables at startup.
// This keeps secrets out of source code and makes the app portable across
// development, staging, and production (Point 3: Configuration Management).
//
// Pattern from "Zero to Production in Rust": collect env vars into a typed
// struct at startup so every handler receives validated config, not raw strings.

#[derive(Clone, Debug)]
pub struct Settings {
    /// PostgreSQL connection string (e.g. postgres://user:pass@host/db)
    pub database_url: String,

    /// Secret used to sign and verify JWT tokens — must stay private.
    pub jwt_secret: String,

    /// Frontend origin allowed by CORS (e.g. https://modern-kikubo.vercel.app)
    pub client_url: String,

    /// Port the HTTP server listens on. Render injects PORT automatically.
    pub port: u16,

    /// Minimum log level: "trace" | "debug" | "info" | "warn" | "error"
    pub log_level: String,

    /// Pesapal sandbox credentials for Mobile Money payments.
    pub pesapal_consumer_key: String,
    pub pesapal_consumer_secret: String,

    /// Cloudinary credentials for product image uploads.
    pub cloudinary_cloud_name: String,
    pub cloudinary_api_key: String,
    pub cloudinary_api_secret: String,

    /// Cloudinary upload preset (unsigned uploads).
    pub cloudinary_upload_preset: String,

    /// Gmail credentials for sending order notification emails.
    pub smtp_user: String,
    pub smtp_pass: String,

    /// Google Gemini API key for AI product description generation (optional).
    pub gemini_api_key: String,
}

impl Settings {
    /// Reads every setting from the environment.
    /// Returns an error if a required variable is missing.
    pub fn from_env() -> Result<Self, std::env::VarError> {
        Ok(Self {
            database_url: std::env::var("DATABASE_URL")?,
            jwt_secret:   std::env::var("JWT_SECRET")?,

            // Optional — fall back to localhost for local development.
            // A pasted trailing slash or a blank value would break CORS.
            client_url: std::env::var("CLIENT_URL")
                .ok()
                .map(|v| v.trim().trim_end_matches('/').to_string())
                .filter(|v| !v.is_empty())
                .unwrap_or_else(|| "http://localhost:5173".to_string()),

            port: std::env::var("PORT")
                .unwrap_or_else(|_| "5000".to_string())
                .parse()
                .unwrap_or(5000),

            log_level: std::env::var("LOG_LEVEL")
                .unwrap_or_else(|_| "info".to_string()),

            // Pesapal and Cloudinary are optional so local dev works without them.
            pesapal_consumer_key:    std::env::var("PESAPAL_CONSUMER_KEY").unwrap_or_default(),
            pesapal_consumer_secret: std::env::var("PESAPAL_CONSUMER_SECRET").unwrap_or_default(),
            cloudinary_cloud_name:   std::env::var("CLOUDINARY_CLOUD_NAME").unwrap_or_default(),
            cloudinary_api_key:      std::env::var("CLOUDINARY_API_KEY").unwrap_or_default(),
            cloudinary_api_secret:   std::env::var("CLOUDINARY_API_SECRET").unwrap_or_default(),
            cloudinary_upload_preset: std::env::var("CLOUDINARY_UPLOAD_PRESET").unwrap_or_default(),
            smtp_user: std::env::var("GMAIL_USER").unwrap_or_default(),
            smtp_pass: std::env::var("GMAIL_APP_PASS").unwrap_or_default(),
            gemini_api_key: std::env::var("GEMINI_API_KEY").unwrap_or_default(),
        })
    }
}
