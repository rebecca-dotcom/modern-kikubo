use actix_web::{web, HttpResponse};
use base64::{engine::general_purpose::STANDARD as B64, Engine};
use serde::Deserialize;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::{
    config::Settings,
    errors::AppError,
    middleware::auth::AuthUser,
    models::product::{CreateProductInput, UpdateProductInput, Product},
};

pub struct AiFields {
    pub description: String,
    pub size:        Option<String>,
    pub material:    Option<String>,
    pub length:      Option<String>,
}

/// Calls Gemini Flash Vision API to detect size, material, length, width and
/// generate a product description. Returns None silently on any error.
pub async fn generate_ai_fields(api_key: &str, photo_url: &str, title: &str, category: &str) -> Option<AiFields> {
    if api_key.is_empty() {
        return None;
    }

    let client = reqwest::Client::new();

    // If Cloudinary URL, request an 800px-wide thumbnail to save bandwidth and memory
    let fetch_url = if photo_url.contains("res.cloudinary.com") && photo_url.contains("/upload/") {
        photo_url.replacen("/upload/", "/upload/c_scale,w_800/", 1)
    } else {
        photo_url.to_string()
    };

    let img_resp = match client.get(&fetch_url).send().await {
        Ok(r) => r,
        Err(e) => { tracing::warn!(fetch_url, error = %e, "AI: failed to download photo"); return None; }
    };
    let img_bytes = match img_resp.bytes().await {
        Ok(b) => b,
        Err(e) => { tracing::warn!(fetch_url, error = %e, "AI: failed to read photo bytes"); return None; }
    };
    tracing::info!(bytes = img_bytes.len(), "AI: photo downloaded");
    let b64 = B64.encode(&img_bytes);

    let mime = if photo_url.contains(".png") { "image/png" }
               else if photo_url.contains(".webp") { "image/webp" }
               else { "image/jpeg" };

    let prompt = format!(
        "Analyze this second-hand clothing photo from Modern Kikubo marketplace (Kampala). \
         The item is titled '{}' in the {} category. \
         Return ONLY valid JSON (no markdown fences, no extra text) with these exact fields:\n\
         - \"size\": best matching size from [XXS, XS, S, M, L, XL, XXL, XXXL] based on how \
           the garment looks, or a measurement if visible (e.g. \"32 inches\"), or null if unclear\n\
         - \"material\": fabric/material name (e.g. \"cotton\", \"polyester\", \"chiffon\", \
           \"denim\", \"linen\"), or null if unclear\n\
         - \"length\": garment length descriptor \
           (e.g. \"mini\", \"midi\", \"maxi\", \"cropped\", \"regular\", \"long\"), or null\n\
         - \"description\": 1-2 sentences covering fit/style, visible condition, \
           and any notable features (pattern, embellishments, etc.)\n\n\
         Example: {{\"size\":\"M\",\"material\":\"chiffon\",\"length\":\"midi\",\"description\":\"Relaxed fit with a floral print and button-down front. Good condition with no visible flaws.\"}}\
         ",
        title, category
    );

    let body = serde_json::json!({
        "contents": [{"parts": [
            {"inlineData": {"mimeType": mime, "data": b64}},
            {"text": prompt}
        ]}],
        "generationConfig": {"maxOutputTokens": 1024, "temperature": 0.3},
        "thinkingConfig": {"thinkingBudget": 0}
    });

    // Try models in order — fall through to next on 503/404
    let models = ["gemini-3.8-flash-lite", "gemini-3.8-flash", "gemini-2.0-flash-lite", "gemini-2.5-flash"];
    let mut resp = serde_json::Value::Null;
    let mut called_ok = false;
    'outer: for model in models {
        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
            model, api_key
        );
        for attempt in 0..3u8 {
            let http_resp = match client.post(&url).json(&body).send().await {
                Ok(r) => r,
                Err(e) => { tracing::warn!(error = %e, "AI: Gemini HTTP request failed"); continue; }
            };
            let v: serde_json::Value = match http_resp.json().await {
                Ok(v) => v,
                Err(e) => { tracing::warn!(error = %e, "AI: Gemini response not valid JSON"); continue; }
            };
            let code = v["error"]["code"].as_i64().unwrap_or(0);
            if code == 503 {
                tracing::warn!(model, attempt, "AI: 503 busy, retrying");
                tokio::time::sleep(std::time::Duration::from_secs(2 + attempt as u64 * 3)).await;
                continue;
            }
            if code == 404 {
                tracing::warn!(model, "AI: model not found, trying next");
                continue 'outer;
            }
            resp = v;
            called_ok = true;
            break 'outer;
        }
    }
    if !called_ok {
        tracing::warn!("AI: all models failed or busy");
        return None;
    }

    // Log any error Gemini returned (bad key, quota exceeded, etc.)
    if let Some(err) = resp.get("error") {
        tracing::warn!(gemini_error = %err, "AI: Gemini API returned an error");
        return None;
    }

    let raw = match resp["candidates"][0]["content"]["parts"][0]["text"].as_str() {
        Some(s) => s,
        None => { tracing::warn!(resp = %resp, "AI: unexpected Gemini response shape"); return None; }
    };
    let raw = raw.trim()
        .trim_start_matches("```json")
        .trim_start_matches("```")
        .trim_end_matches("```")
        .trim();

    let parsed: serde_json::Value = match serde_json::from_str(raw) {
        Ok(v) => v,
        Err(e) => { tracing::warn!(raw, error = %e, "AI: Gemini JSON parse failed"); return None; }
    };

    let description = parsed["description"].as_str()?.trim().to_string();
    if description.is_empty() {
        return None;
    }

    let size     = parsed["size"].as_str().map(|s| s.trim().to_string());
    let material = parsed["material"].as_str().map(|s| s.trim().to_string());
    let length   = parsed["length"].as_str().map(|s| s.trim().to_string());

    Some(AiFields { description, size, material, length })
}

#[derive(Deserialize)]
pub struct ProductQuery {
    pub search:    Option<String>,
    pub category:  Option<String>,
    pub min_price: Option<i32>,
    pub max_price: Option<i32>,
}

fn row_to_product(r: &sqlx::postgres::PgRow) -> Product {
    Product {
        id:           r.get("id"),
        vendor_id:    r.get("vendor_id"),
        title:        r.get("title"),
        description:  r.get("description"),
        price:        r.get("price"),
        category:     r.get::<Option<String>, _>("category").unwrap_or_default(),
        size:         r.get("size"),
        material:     r.try_get("material").unwrap_or_default(),
        length:       r.try_get("length").unwrap_or_default(),
        condition:    r.get::<Option<String>, _>("condition").unwrap_or_default(),
        photos:       r.try_get("photos").unwrap_or_default(),
        is_available: r.get("is_available"),
        created_at:   r.get("created_at"),
    }
}

const PRODUCT_COLS: &str = r#"
    SELECT id, "vendorId" as vendor_id, title, description, price,
           category::text as category, size, material, length,
           condition::text as condition, photos, "isAvailable" as is_available,
           "createdAt" as created_at
    FROM "Product"
"#;

#[utoipa::path(
    get, path = "/api/products",
    params(
        ("search"    = Option<String>, Query, description = "Full-text search on title/description"),
        ("category"  = Option<String>, Query, description = "Category filter (e.g. ELECTRONICS, FASHION)"),
        ("min_price" = Option<i32>,    Query, description = "Minimum price in UGX"),
        ("max_price" = Option<i32>,    Query, description = "Maximum price in UGX"),
    ),
    responses(
        (status = 200, description = "Available products", body = Vec<Product>),
    ),
    tag = "Products"
)]
pub async fn list(
    pool:  web::Data<PgPool>,
    query: web::Query<ProductQuery>,
) -> Result<HttpResponse, AppError> {
    let mut conditions = vec![r#""isAvailable" = true"#.to_string()];
    let mut binds: Vec<String> = vec![];

    if let Some(ref s) = query.search {
        let idx = binds.len() + 1;
        conditions.push(format!(r#"(title ILIKE ${idx} OR description ILIKE ${idx})"#, idx = idx));
        binds.push(format!("%{}%", s));
    }
    if let Some(ref c) = query.category {
        let idx = binds.len() + 1;
        conditions.push(format!(r#"category = ${idx}::"Category""#, idx = idx));
        binds.push(c.clone());
    }
    if let Some(min) = query.min_price {
        let idx = binds.len() + 1;
        conditions.push(format!(r#"price >= ${idx}"#, idx = idx));
        binds.push(min.to_string());
    }
    if let Some(max) = query.max_price {
        let idx = binds.len() + 1;
        conditions.push(format!(r#"price <= ${idx}"#, idx = idx));
        binds.push(max.to_string());
    }

    let where_clause = conditions.join(" AND ");
    let sql = format!(r#"{} WHERE {} ORDER BY "createdAt" DESC"#, PRODUCT_COLS, where_clause);

    let mut q = sqlx::query(&sql);
    for b in &binds {
        q = q.bind(b);
    }

    let products = q
        .fetch_all(pool.as_ref())
        .await?
        .iter()
        .map(row_to_product)
        .collect::<Vec<_>>();

    Ok(HttpResponse::Ok().json(products))
}

#[utoipa::path(
    get, path = "/api/products/{id}",
    params(("id" = String, Path, description = "Product UUID")),
    responses(
        (status = 200, description = "Product detail", body = Product),
        (status = 404, description = "Not found"),
    ),
    tag = "Products"
)]
pub async fn get_one(
    pool: web::Data<PgPool>,
    path: web::Path<String>,
) -> Result<HttpResponse, AppError> {
    let id = path.into_inner();
    let sql = format!("{} WHERE id = $1", PRODUCT_COLS);
    let r = sqlx::query(&sql)
        .bind(&id)
        .fetch_optional(pool.as_ref())
        .await?
        .ok_or(AppError::NotFound)?;

    Ok(HttpResponse::Ok().json(row_to_product(&r)))
}

#[utoipa::path(
    post, path = "/api/products",
    request_body = CreateProductInput,
    responses(
        (status = 201, description = "Product created", body = Product),
        (status = 403, description = "Only VENDOR accounts can create products"),
    ),
    security(("BearerAuth" = [])),
    tag = "Products"
)]
pub async fn create(
    pool:     web::Data<PgPool>,
    settings: web::Data<Settings>,
    auth:     AuthUser,
    body:     web::Json<CreateProductInput>,
) -> Result<HttpResponse, AppError> {
    if auth.role != "VENDOR" {
        return Err(AppError::Forbidden);
    }

    let vendor_id: String = sqlx::query(
        r#"SELECT id FROM "Vendor" WHERE "userId" = $1"#,
    )
    .bind(&auth.id)
    .fetch_optional(pool.as_ref())
    .await?
    .map(|r| r.get("id"))
    .ok_or(AppError::NotFound)?;

    let id = Uuid::new_v4().to_string();

    sqlx::query(
        r#"INSERT INTO "Product" (id, "vendorId", title, description, price,
                                  category, size, condition, photos)
           VALUES ($1, $2, $3, $4, $5, $6::"Category", $7, $8::"Condition", $9)"#,
    )
    .bind(&id)
    .bind(&vendor_id)
    .bind(&body.title)
    .bind(&body.description)
    .bind(body.price)
    .bind(&body.category)
    .bind(&body.size)
    .bind(&body.condition)
    .bind(&body.photos)
    .execute(pool.as_ref())
    .await?;

    // If the vendor provided no description and uploaded at least one photo,
    // fire-and-forget a Gemini Vision call that updates the row in the background.
    // The vendor gets an instant 201 response; the description appears seconds later.
    let needs_ai = body.description.as_deref().map_or(true, |d| d.trim().is_empty());
    if needs_ai && !body.photos.is_empty() {
        let api_key   = settings.gemini_api_key.clone();
        let photo_url = body.photos[0].clone();
        let title     = body.title.clone();
        let category  = body.category.clone();
        let pid       = id.clone();
        let pool2     = pool.clone();

        tokio::spawn(async move {
            if let Some(fields) = generate_ai_fields(&api_key, &photo_url, &title, &category).await {
                let _ = sqlx::query(
                    r#"UPDATE "Product"
                       SET description = $1,
                           size        = COALESCE($2, size),
                           material    = $3,
                           length      = $4
                       WHERE id = $5"#,
                )
                .bind(&fields.description)
                .bind(&fields.size)
                .bind(&fields.material)
                .bind(&fields.length)
                .bind(&pid)
                .execute(pool2.as_ref())
                .await;
            }
        });
    }

    let sql = format!("{} WHERE id = $1", PRODUCT_COLS);
    let r = sqlx::query(&sql)
        .bind(&id)
        .fetch_one(pool.as_ref())
        .await?;

    Ok(HttpResponse::Created().json(row_to_product(&r)))
}

#[utoipa::path(
    patch, path = "/api/products/{id}",
    params(("id" = String, Path, description = "Product UUID")),
    request_body = UpdateProductInput,
    responses(
        (status = 200, description = "Updated product", body = Product),
        (status = 403, description = "Must own the product or be ADMIN"),
        (status = 404, description = "Not found"),
    ),
    security(("BearerAuth" = [])),
    tag = "Products"
)]
pub async fn update(
    pool: web::Data<PgPool>,
    auth: AuthUser,
    path: web::Path<String>,
    body: web::Json<UpdateProductInput>,
) -> Result<HttpResponse, AppError> {
    if auth.role != "VENDOR" && auth.role != "ADMIN" {
        return Err(AppError::Forbidden);
    }
    let id = path.into_inner();

    // Verify ownership (vendor can only edit their own listings).
    if auth.role == "VENDOR" {
        let owner: Option<String> = sqlx::query(
            r#"SELECT v.id FROM "Vendor" v JOIN "Product" p ON p."vendorId" = v.id
               WHERE p.id = $1 AND v."userId" = $2"#,
        )
        .bind(&id)
        .bind(&auth.id)
        .fetch_optional(pool.as_ref())
        .await?
        .map(|r| r.get("id"));

        if owner.is_none() {
            return Err(AppError::Forbidden);
        }
    }

    // Build SET clause dynamically for only provided fields.
    let mut sets: Vec<String> = vec![];
    let mut idx: i32 = 1;

    if body.title.is_some()       { sets.push(format!(r#"title = ${idx}"#));                    idx += 1; }
    if body.description.is_some() { sets.push(format!(r#"description = ${idx}"#));              idx += 1; }
    if body.price.is_some()       { sets.push(format!(r#"price = ${idx}"#));                    idx += 1; }
    if body.category.is_some()    { sets.push(format!(r#"category = ${idx}::"Category""#));     idx += 1; }
    if body.size.is_some()        { sets.push(format!(r#"size = ${idx}"#));                     idx += 1; }
    if body.condition.is_some()   { sets.push(format!(r#"condition = ${idx}::"Condition""#));   idx += 1; }
    if body.photos.is_some()      { sets.push(format!(r#"photos = ${idx}"#));                   idx += 1; }

    if sets.is_empty() {
        return Err(AppError::BadRequest("Nothing to update".to_string()));
    }

    let id_placeholder = idx;
    let sql = format!(
        r#"UPDATE "Product" SET {} WHERE id = ${}"#,
        sets.join(", "),
        id_placeholder
    );

    let mut q = sqlx::query(&sql);
    if let Some(ref v) = body.title       { q = q.bind(v); }
    if let Some(ref v) = body.description { q = q.bind(v); }
    if let Some(v) = body.price           { q = q.bind(v); }
    if let Some(ref v) = body.category    { q = q.bind(v); }
    if let Some(ref v) = body.size        { q = q.bind(v); }
    if let Some(ref v) = body.condition   { q = q.bind(v); }
    if let Some(ref v) = body.photos      { q = q.bind(v); }
    q = q.bind(&id);
    q.execute(pool.as_ref()).await?;

    let sql = format!("{} WHERE id = $1", PRODUCT_COLS);
    let r = sqlx::query(&sql).bind(&id).fetch_one(pool.as_ref()).await?;
    Ok(HttpResponse::Ok().json(row_to_product(&r)))
}

#[utoipa::path(
    delete, path = "/api/products/{id}",
    params(("id" = String, Path, description = "Product UUID")),
    responses(
        (status = 200, description = "Product de-listed"),
        (status = 403, description = "Must own the product or be ADMIN"),
    ),
    security(("BearerAuth" = [])),
    tag = "Products"
)]
pub async fn delete(
    pool: web::Data<PgPool>,
    auth: AuthUser,
    path: web::Path<String>,
) -> Result<HttpResponse, AppError> {
    if auth.role != "VENDOR" && auth.role != "ADMIN" {
        return Err(AppError::Forbidden);
    }
    let id = path.into_inner();

    if auth.role == "ADMIN" {
        // Admins can delete any product
        sqlx::query(r#"DELETE FROM "Product" WHERE id = $1"#)
            .bind(&id)
            .execute(pool.as_ref())
            .await?;
    } else {
        // Vendors can only delete their own products
        let vendor_id: String = sqlx::query(
            r#"SELECT id FROM "Vendor" WHERE "userId" = $1"#,
        )
        .bind(&auth.id)
        .fetch_optional(pool.as_ref())
        .await?
        .ok_or(AppError::Forbidden)?
        .get("id");

        let result = sqlx::query(
            r#"DELETE FROM "Product" WHERE id = $1 AND "vendorId" = $2"#,
        )
        .bind(&id)
        .bind(&vendor_id)
        .execute(pool.as_ref())
        .await?;

        if result.rows_affected() == 0 {
            return Err(AppError::NotFound);
        }
    }

    Ok(HttpResponse::Ok().json(serde_json::json!({ "success": true })))
}

/// GET /api/ai-vision-test — tests Gemini vision on a hardcoded photo URL.
/// Returns raw Gemini response so we can see what it produces.
pub async fn ai_vision_test(
    settings: web::Data<Settings>,
) -> HttpResponse {
    let api_key = &settings.gemini_api_key;
    if api_key.is_empty() {
        return HttpResponse::Ok().json(serde_json::json!({"ok":false,"error":"no key"}));
    }

    let photo_url = "https://res.cloudinary.com/craft0tq/image/upload/c_scale,w_800/v1797506259/fzgmky0cwd7t4nxvuirv.jpg";

    let client = reqwest::Client::new();
    let img_bytes = match client.get(photo_url).send().await {
        Ok(r) => match r.bytes().await {
            Ok(b) => b,
            Err(e) => return HttpResponse::Ok().json(serde_json::json!({"ok":false,"step":"read_bytes","error":format!("{e}")})),
        },
        Err(e) => return HttpResponse::Ok().json(serde_json::json!({"ok":false,"step":"download","error":format!("{e}")})),
    };

    let b64 = B64.encode(&img_bytes);
    let url = format!(
        "https://generativelanguage.googleapis.com/v1beta/models/gemini-3.8-flash:generateContent?key={}",
        api_key
    );
    let body = serde_json::json!({
        "contents": [{"parts": [
            {"inlineData": {"mimeType": "image/jpeg", "data": b64}},
            {"text": "Describe this clothing item in 1-2 sentences. Return ONLY valid JSON: {\"size\":\"M\",\"material\":\"cotton\",\"length\":\"midi\",\"description\":\"...\"}" }
        ]}],
        "generationConfig": {"maxOutputTokens": 1024},
        "thinkingConfig": {"thinkingBudget": 0}
    });

    match client.post(&url).json(&body).send().await {
        Err(e) => HttpResponse::Ok().json(serde_json::json!({"ok":false,"step":"gemini_post","error":format!("{e}")})),
        Ok(r) => {
            let raw_text = r.text().await.unwrap_or_default();
            HttpResponse::Ok().json(serde_json::json!({"ok":true,"bytes":img_bytes.len(),"raw":raw_text}))
        }
    }
}

/// POST /api/products/ai-backfill — fills in AI description/size for all
/// existing products that have photos but no description. Vendor-only.
pub async fn ai_backfill(
    pool: web::Data<PgPool>,
    auth: AuthUser,
    settings: web::Data<Settings>,
) -> Result<HttpResponse, AppError> {
    if auth.role != "VENDOR" && auth.role != "ADMIN" {
        return Err(AppError::Forbidden);
    }

    // Find this vendor's products with photos but no description
    let vendor_id: String = sqlx::query(r#"SELECT id FROM "Vendor" WHERE "userId" = $1"#)
        .bind(&auth.id)
        .fetch_optional(pool.as_ref())
        .await?
        .ok_or(AppError::Forbidden)?
        .get("id");

    let rows = sqlx::query(
        r#"SELECT id, title, category::text as category, photos
           FROM "Product"
           WHERE "vendorId" = $1
             AND (description IS NULL OR TRIM(description) = '')
             AND array_length(photos, 1) > 0"#,
    )
    .bind(&vendor_id)
    .fetch_all(pool.as_ref())
    .await?;

    let count = rows.len();
    let api_key = settings.gemini_api_key.clone();
    let pool2 = pool.clone();

    tokio::spawn(async move {
        for row in rows {
            let pid: String = row.get("id");
            let title: String = row.get("title");
            let category: String = row.get::<Option<String>, _>("category").unwrap_or_default();
            let photos: Vec<String> = row.try_get("photos").unwrap_or_default();
            if photos.is_empty() { continue; }

            if let Some(fields) = generate_ai_fields(&api_key, &photos[0], &title, &category).await {
                let _ = sqlx::query(
                    r#"UPDATE "Product"
                       SET description = $1,
                           size        = COALESCE(NULLIF(size,''), $2),
                           material    = COALESCE(material, $3),
                           length      = COALESCE(length, $4)
                       WHERE id = $5"#,
                )
                .bind(&fields.description)
                .bind(&fields.size)
                .bind(&fields.material)
                .bind(&fields.length)
                .bind(&pid)
                .execute(pool2.as_ref())
                .await;
                tracing::info!(pid, "AI backfill: updated product");
            }
            // Small pause between products to avoid hitting rate limits
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        }
    });

    Ok(HttpResponse::Ok().json(serde_json::json!({
        "queued": count,
        "message": format!("AI backfill started for {} products. Descriptions will appear within a minute.", count)
    })))
}

/// GET /api/ai-test — public endpoint to verify the Gemini API key works.
/// Returns {"ok": true, "response": "..."} or {"ok": false, "error": "..."}
pub async fn ai_test(
    settings: web::Data<Settings>,
) -> HttpResponse {
    let api_key = &settings.gemini_api_key;
    if api_key.is_empty() {
        return HttpResponse::Ok().json(serde_json::json!({
            "ok": false,
            "error": "GEMINI_API_KEY is not set on this server"
        }));
    }

    let client = reqwest::Client::new();
    let body = serde_json::json!({
        "contents": [{"parts": [{"text": "Reply with exactly: working"}]}]
    });

    let models = [
        "gemini-3.8-flash-lite",
        "gemini-3.8-flash",
        "gemini-2.0-flash-lite",
        "gemini-2.5-flash",
    ];
    let mut last_error = serde_json::json!("no models responded");
    for model in models {
        let url = format!(
            "https://generativelanguage.googleapis.com/v1beta/models/{}:generateContent?key={}",
            model, api_key
        );
        // Retry up to 3 times on 503
        for attempt in 0..3u8 {
            let v = match client.post(&url).json(&body).send().await {
                Err(e) => return HttpResponse::Ok().json(serde_json::json!({
                    "ok": false, "error": format!("Network error: {}", e)
                })),
                Ok(r) => match r.json::<serde_json::Value>().await {
                    Err(e) => return HttpResponse::Ok().json(serde_json::json!({
                        "ok": false, "error": format!("Bad JSON: {}", e)
                    })),
                    Ok(v) => v,
                },
            };
            let code = v["error"]["code"].as_i64().unwrap_or(0);
            if code == 404 { break; } // model doesn't exist, try next
            if code == 503 {
                if attempt < 2 {
                    tokio::time::sleep(std::time::Duration::from_secs(3)).await;
                    continue;
                }
                last_error = v["error"].clone();
                break;
            }
            if let Some(err) = v.get("error") {
                return HttpResponse::Ok().json(serde_json::json!({
                    "ok": false, "model": model, "error": err
                }));
            }
            let text = v["candidates"][0]["content"]["parts"][0]["text"]
                .as_str().unwrap_or("(no text)");
            return HttpResponse::Ok().json(serde_json::json!({
                "ok": true, "model": model, "response": text
            }));
        }
    }
    HttpResponse::Ok().json(serde_json::json!({
        "ok": false, "error": last_error
    }))
}
