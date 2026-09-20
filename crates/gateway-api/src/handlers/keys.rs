use axum::{
    Json,
    extract::{Extension, Path},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::AppState;

#[derive(Deserialize)]
pub struct CreateKeyRequest {
    pub name: String,
}

#[derive(Serialize)]
pub struct CreateKeyResponse {
    pub id: String,
    pub name: String,
    pub key: String,
    pub prefix: String,
    pub created_at: String,
}

#[derive(Serialize)]
pub struct KeyInfo {
    pub id: String,
    pub name: String,
    pub prefix: String,
    pub created_at: String,
    pub last_used_at: Option<String>,
    pub request_count: i64,
    pub token_count: i64,
}

#[derive(Serialize)]
pub struct KeyListResponse {
    pub keys: Vec<KeyInfo>,
}

fn err_response(status: StatusCode, err_type: &str, message: String) -> (StatusCode, Json<serde_json::Value>) {
    (
        status,
        Json(serde_json::json!({ "error": { "type": err_type, "message": message } })),
    )
}

/// Generate a random API key with sk- prefix using uuid + timestamp for uniqueness
fn generate_api_key() -> String {
    use sha2::Digest;
    use std::time::{SystemTime, UNIX_EPOCH};
    let ts = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let uuid = uuid::Uuid::new_v4().to_string().replace('-', "");
    let seed = format!("{}{}", uuid, ts);
    let hash = sha2::Sha256::digest(seed.as_bytes());
    format!("sk-{}", hex::encode(&hash[..20]))
}

/// POST /v1/keys — create a new API key (requires auth)
pub async fn create_key(
    Extension(state): Extension<Arc<AppState>>,
    Json(req): Json<CreateKeyRequest>,
) -> Result<(StatusCode, Json<CreateKeyResponse>), (StatusCode, Json<serde_json::Value>)> {
    let pool = state
        .storage
        .as_ref()
        .ok_or_else(|| {
            err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "storage_error",
                "No storage backend".into(),
            )
        })?
        .pool()
        .as_pool();

    let full_key = generate_api_key();
    let key_hash = gateway_core::auth::hash_key(&full_key);
    let prefix = full_key.chars().take(11).collect::<String>(); // "sk-" + 8 hex chars

    let api_key = gateway_core::storage::ApiKey::create(pool, None, &req.name, &key_hash, &prefix)
        .await
        .map_err(|e| {
            err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "database_error",
                e.to_string(),
            )
        })?;

    Ok((
        StatusCode::CREATED,
        Json(CreateKeyResponse {
            id: api_key.id,
            name: api_key.name,
            key: full_key,
            prefix: api_key.prefix,
            created_at: api_key.created_at,
        }),
    ))
}

/// GET /v1/keys — list all API keys (requires auth)
pub async fn list_keys(
    Extension(state): Extension<Arc<AppState>>,
) -> Result<Json<KeyListResponse>, (StatusCode, Json<serde_json::Value>)> {
    let pool = state
        .storage
        .as_ref()
        .ok_or_else(|| {
            err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "storage_error",
                "No storage backend".into(),
            )
        })?
        .pool()
        .as_pool();

    let keys = gateway_core::storage::ApiKey::list_all(pool)
        .await
        .map_err(|e| {
            err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "database_error",
                e.to_string(),
            )
        })?;

    Ok(Json(KeyListResponse {
        keys: keys
            .into_iter()
            .map(|k| KeyInfo {
                id: k.id,
                name: k.name,
                prefix: k.prefix,
                created_at: k.created_at,
                last_used_at: k.last_used_at,
                request_count: k.request_count,
                token_count: k.token_count,
            })
            .collect(),
    }))
}

/// DELETE /v1/keys/:id — revoke an API key (requires auth)
pub async fn revoke_key(
    Extension(state): Extension<Arc<AppState>>,
    Path(key_id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let pool = state
        .storage
        .as_ref()
        .ok_or_else(|| {
            err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "storage_error",
                "No storage backend".into(),
            )
        })?
        .pool()
        .as_pool();

    gateway_core::storage::ApiKey::revoke(pool, &key_id)
        .await
        .map_err(|e| {
            err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "database_error",
                e.to_string(),
            )
        })?;

    Ok(Json(serde_json::json!({ "revoked": true })))
}
