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
    pub label: String,
    pub metadata: Option<String>,
}

#[derive(Serialize)]
pub struct CreateKeyResponse {
    pub id: String,
    pub label: String,
    pub key: String,
    pub key_prefix: String,
    pub created_at: String,
}

#[derive(Serialize)]
pub struct KeyInfo {
    pub id: String,
    pub label: String,
    pub key_prefix: String,
    pub created_at: String,
    pub revoked_at: Option<String>,
    pub metadata: Option<String>,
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

fn require_key_store(
    state: &Arc<AppState>,
) -> Result<Arc<gateway_core::key_store::KeyStore>, (StatusCode, Json<serde_json::Value>)> {
    state.key_store.as_ref().cloned().ok_or_else(|| {
        err_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "storage_error",
            "Key management not available (no storage backend)".into(),
        )
    })
}

/// POST /v1/keys — create a new API key (requires auth)
pub async fn create_key(
    Extension(state): Extension<Arc<AppState>>,
    Json(req): Json<CreateKeyRequest>,
) -> Result<(StatusCode, Json<CreateKeyResponse>), (StatusCode, Json<serde_json::Value>)> {
    let key_store = require_key_store(&state)?;

    let api_key = key_store
        .create_key(&req.label, req.metadata.as_deref())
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
            label: api_key.label,
            key: api_key.secret.unwrap_or_default(),
            key_prefix: api_key.key_prefix,
            created_at: api_key.created_at,
        }),
    ))
}

/// GET /v1/keys — list all API keys (requires auth)
pub async fn list_keys(
    Extension(state): Extension<Arc<AppState>>,
) -> Result<Json<KeyListResponse>, (StatusCode, Json<serde_json::Value>)> {
    let key_store = require_key_store(&state)?;

    let keys = key_store.list_keys().await.map_err(|e| {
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
                label: k.label,
                key_prefix: k.key_prefix,
                created_at: k.created_at,
                revoked_at: k.revoked_at,
                metadata: k.metadata,
            })
            .collect(),
    }))
}

/// GET /v1/keys/:id — get a single API key (requires auth)
pub async fn get_key(
    Extension(state): Extension<Arc<AppState>>,
    Path(key_id): Path<String>,
) -> Result<Json<KeyInfo>, (StatusCode, Json<serde_json::Value>)> {
    let key_store = require_key_store(&state)?;

    let key = key_store.get_key(&key_id).await.map_err(|e| {
        err_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "database_error",
            e.to_string(),
        )
    })?;

    match key {
        Some(k) => Ok(Json(KeyInfo {
            id: k.id,
            label: k.label,
            key_prefix: k.key_prefix,
            created_at: k.created_at,
            revoked_at: k.revoked_at,
            metadata: k.metadata,
        })),
        None => Err(err_response(
            StatusCode::NOT_FOUND,
            "not_found",
            format!("Key '{}' not found", key_id),
        )),
    }
}

/// DELETE /v1/keys/:id — revoke an API key (requires auth)
pub async fn revoke_key(
    Extension(state): Extension<Arc<AppState>>,
    Path(key_id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let key_store = require_key_store(&state)?;

    key_store.revoke_key(&key_id).await.map_err(|e| {
        let (status, err_type, message) = match &e {
            gateway_core::key_store::KeyStoreError::NotFound(id) => (
                StatusCode::NOT_FOUND,
                "not_found",
                format!("Key '{}' not found", id),
            ),
            gateway_core::key_store::KeyStoreError::AlreadyRevoked(id) => (
                StatusCode::CONFLICT,
                "already_revoked",
                format!("Key '{}' is already revoked", id),
            ),
            _ => (
                StatusCode::INTERNAL_SERVER_ERROR,
                "database_error",
                e.to_string(),
            ),
        };
        err_response(status, err_type, message)
    })?;

    Ok(Json(serde_json::json!({ "revoked": true })))
}

/// GET /v1/keys/:id/requests — return last 10 requests for a key (stub).
pub async fn key_requests(
    Extension(_state): Extension<Arc<AppState>>,
    Path(key_id): Path<String>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    // Stub: in production, query from telemetry/storage
    Ok(Json(serde_json::json!({
        "key_id": key_id,
        "requests": []
    })))
}
