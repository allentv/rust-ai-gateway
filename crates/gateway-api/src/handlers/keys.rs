use axum::{
    Json,
    extract::{Extension, Path},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use gateway_config::schema::BudgetLimits;
use gateway_core::key_store::KeyMetadata;

use crate::AppState;

#[derive(Deserialize)]
pub struct CreateKeyRequest {
    pub label: String,
    pub metadata: Option<String>,
    #[serde(default)]
    pub team: Option<String>,
    #[serde(default)]
    pub budget: Option<BudgetLimits>,
    #[serde(default)]
    pub expires_at: Option<String>,
    #[serde(default)]
    pub tokens_per_minute: Option<u32>,
}

/// Body for `PUT /v1/keys/:id`. Absent fields are left unchanged.
#[derive(Deserialize, Default)]
pub struct UpdateKeyRequest {
    #[serde(default)]
    pub team: Option<String>,
    #[serde(default)]
    pub budget: Option<BudgetLimits>,
    #[serde(default)]
    pub expires_at: Option<String>,
    #[serde(default)]
    pub tokens_per_minute: Option<u32>,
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
    pub team: Option<String>,
    pub budget: Option<BudgetLimits>,
    pub expires_at: Option<String>,
    pub tokens_per_minute: Option<u32>,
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

/// Parse a stored/free-form metadata JSON string into structured
/// [`KeyMetadata`]. Unparseable or absent metadata yields all-`None` fields.
fn parse_metadata(raw: Option<&str>) -> KeyMetadata {
    raw.and_then(|s| serde_json::from_str(s).ok())
        .unwrap_or_default()
}

/// Build a [`KeyInfo`] from an API key summary plus its structured metadata.
fn key_info(summary: gateway_core::key_store::ApiKeySummary, meta: &KeyMetadata) -> KeyInfo {
    KeyInfo {
        id: summary.id,
        label: summary.label,
        key_prefix: summary.key_prefix,
        created_at: summary.created_at,
        revoked_at: summary.revoked_at,
        metadata: summary.metadata,
        team: meta.team.clone(),
        budget: meta.budget.clone(),
        expires_at: meta.expires_at.clone(),
        tokens_per_minute: meta.tokens_per_minute,
    }
}

/// POST /v1/keys — create a new API key (requires auth)
///
/// Optional virtual-key fields (`team`, `budget`, `expires_at`,
/// `tokens_per_minute`) are stored as structured metadata. When
/// `config.virtual_keys.enabled` is set, configured defaults fill in any
/// fields the request left unset.
pub async fn create_key(
    Extension(state): Extension<Arc<AppState>>,
    Json(req): Json<CreateKeyRequest>,
) -> Result<(StatusCode, Json<CreateKeyResponse>), (StatusCode, Json<serde_json::Value>)> {
    let key_store = require_key_store(&state)?;

    let raw_metadata = req.metadata;
    let req_team = req.team;
    let req_budget = req.budget;
    let req_expires_at = req.expires_at;
    let req_tokens_per_minute = req.tokens_per_minute;

    // Merge free-form metadata (which may itself carry structured
    // KeyMetadata JSON).
    let mut meta = parse_metadata(raw_metadata.as_deref());

    // Apply configured virtual-key defaults for fields the request left unset.
    let vk = &state.config.virtual_keys;
    let mut defaults_applied = false;
    if vk.enabled {
        if req_budget.is_none() && meta.budget.is_none() && vk.default_budget.is_some() {
            meta.budget = vk.default_budget.clone();
            defaults_applied = true;
        }
        if req_tokens_per_minute.is_none() && meta.tokens_per_minute.is_none() && vk.default_tokens_per_minute.is_some()
        {
            meta.tokens_per_minute = vk.default_tokens_per_minute;
            defaults_applied = true;
        }
    }

    let virtual_fields_present =
        req_team.is_some() || req_budget.is_some() || req_expires_at.is_some() || req_tokens_per_minute.is_some();

    // Explicit request fields override both raw metadata and defaults.
    if req_team.is_some() {
        meta.team = req_team;
    }
    if req_budget.is_some() {
        meta.budget = req_budget;
    }
    if req_expires_at.is_some() {
        meta.expires_at = req_expires_at;
    }
    if req_tokens_per_minute.is_some() {
        meta.tokens_per_minute = req_tokens_per_minute;
    }

    let api_key = if virtual_fields_present || defaults_applied {
        key_store.create_key_with_options(&req.label, &meta).await
    } else {
        key_store
            .create_key(&req.label, raw_metadata.as_deref())
            .await
    }
    .map_err(|e| {
        err_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "database_error",
            e.to_string(),
        )
    })?;

    state
        .key_usage
        .set_key_limits(&api_key.id, meta.tokens_per_minute, meta.budget);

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

/// PUT /v1/keys/:id — update a key's structured metadata (requires auth).
///
/// Absent fields in the body are left unchanged; the merged metadata is
/// persisted and the in-memory budget/TPM tracker is reseeded.
pub async fn update_key(
    Extension(state): Extension<Arc<AppState>>,
    Path(key_id): Path<String>,
    Json(req): Json<UpdateKeyRequest>,
) -> Result<Json<KeyInfo>, (StatusCode, Json<serde_json::Value>)> {
    let key_store = require_key_store(&state)?;

    let current = key_store.get_key_metadata(&key_id).await.map_err(|e| {
        err_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "database_error",
            e.to_string(),
        )
    })?;
    let mut meta = current.unwrap_or_default();
    if req.team.is_some() {
        meta.team = req.team;
    }
    if req.budget.is_some() {
        meta.budget = req.budget;
    }
    if req.expires_at.is_some() {
        meta.expires_at = req.expires_at;
    }
    if req.tokens_per_minute.is_some() {
        meta.tokens_per_minute = req.tokens_per_minute;
    }

    key_store
        .update_key_metadata(&key_id, &meta)
        .await
        .map_err(|e| match &e {
            gateway_core::key_store::KeyStoreError::NotFound(id) => err_response(
                StatusCode::NOT_FOUND,
                "not_found",
                format!("Key '{}' not found", id),
            ),
            _ => err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "database_error",
                e.to_string(),
            ),
        })?;

    // Reseed the in-memory budget/TPM tracker with the merged limits.
    state
        .key_usage
        .set_key_limits(&key_id, meta.tokens_per_minute, meta.budget.clone());

    let summary = key_store.get_key(&key_id).await.map_err(|e| {
        err_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "database_error",
            e.to_string(),
        )
    })?;
    match summary {
        Some(s) => Ok(Json(key_info(s, &meta))),
        None => Err(err_response(
            StatusCode::NOT_FOUND,
            "not_found",
            format!("Key '{}' not found", key_id),
        )),
    }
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
            .map(|k| {
                let meta = parse_metadata(k.metadata.as_deref());
                key_info(k, &meta)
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
        Some(k) => {
            let meta = key_store.get_key_metadata(&key_id).await.map_err(|e| {
                err_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "database_error",
                    e.to_string(),
                )
            })?;
            Ok(Json(key_info(k, &meta.unwrap_or_default())))
        }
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

    // Drop the key's budget/TPM state so a revoked key no longer enforces.
    state.key_usage.clear_key(&key_id);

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::handlers::tests::{EnterpriseStateOpts, body_json, enterprise_state, test_config};
    use axum::Router;
    use axum::body::Body;
    use axum::http::{Method, Request};
    use gateway_config::schema::{GatewayConfig, VirtualKeyConfig};
    use gateway_core::key_store::KeyStore;
    use tower::ServiceExt;

    /// AppState with a live in-memory KeyStore; returns (state, key_store).
    async fn state_with_key_store(config: &GatewayConfig) -> (Arc<AppState>, Arc<KeyStore>) {
        let pool = sqlx::sqlite::SqlitePool::connect("sqlite::memory:")
            .await
            .unwrap();
        sqlx::query("CREATE TABLE IF NOT EXISTS meta (key TEXT PRIMARY KEY, value TEXT NOT NULL)")
            .execute(&pool)
            .await
            .unwrap();
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS key_store (
                id TEXT PRIMARY KEY, label TEXT NOT NULL, key_hash TEXT NOT NULL UNIQUE,
                key_prefix TEXT NOT NULL, created_at TEXT NOT NULL, revoked_at TEXT, metadata TEXT
            )",
        )
        .execute(&pool)
        .await
        .unwrap();
        let key_store = Arc::new(KeyStore::new(pool).await.unwrap());
        let state = enterprise_state(
            config,
            EnterpriseStateOpts {
                key_store: Some(key_store.clone()),
                ..Default::default()
            },
        )
        .await;
        (state, key_store)
    }

    fn keys_router(state: Arc<AppState>) -> Router {
        Router::new()
            .route("/v1/keys", axum::routing::post(create_key).get(list_keys))
            .route(
                "/v1/keys/:id",
                axum::routing::get(get_key)
                    .put(update_key)
                    .delete(revoke_key),
            )
            .layer(Extension(state))
    }

    fn json_request(method: Method, uri: &str, body: Option<serde_json::Value>) -> Request<Body> {
        let mut builder = Request::builder().method(method).uri(uri);
        if body.is_some() {
            builder = builder.header("content-type", "application/json");
        }
        let body = match body {
            Some(b) => Body::from(b.to_string()),
            None => Body::empty(),
        };
        builder.body(body).unwrap()
    }

    async fn create_via(app: &Router, body: serde_json::Value) -> String {
        let resp = app
            .clone()
            .oneshot(json_request(Method::POST, "/v1/keys", Some(body)))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::CREATED);
        let created = body_json(resp).await;
        created["id"].as_str().unwrap().to_string()
    }

    #[tokio::test]
    async fn create_key_with_virtual_fields_roundtrips_through_get() {
        let config = test_config();
        let (state, _) = state_with_key_store(&config).await;
        let app = keys_router(state);

        let id = create_via(
            &app,
            serde_json::json!({
                "label": "team-key",
                "team": "core",
                "budget": { "max_cost_micros": 100, "max_tokens": 5000 },
                "expires_at": "2030-01-01T00:00:00Z",
                "tokens_per_minute": 50
            }),
        )
        .await;

        let resp = app
            .oneshot(json_request(Method::GET, &format!("/v1/keys/{id}"), None))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let info = body_json(resp).await;
        assert_eq!(info["team"], "core");
        assert_eq!(info["budget"]["max_cost_micros"], 100);
        assert_eq!(info["budget"]["max_tokens"], 5000);
        assert_eq!(info["expires_at"], "2030-01-01T00:00:00Z");
        assert_eq!(info["tokens_per_minute"], 50);
    }

    #[tokio::test]
    async fn put_merges_partial_update_and_leaves_other_fields_unchanged() {
        let config = test_config();
        let (state, _) = state_with_key_store(&config).await;
        let app = keys_router(state);

        let id = create_via(
            &app,
            serde_json::json!({
                "label": "merge-key",
                "team": "core",
                "budget": { "max_cost_micros": 100 },
                "tokens_per_minute": 50
            }),
        )
        .await;

        let resp = app
            .clone()
            .oneshot(json_request(
                Method::PUT,
                &format!("/v1/keys/{id}"),
                Some(serde_json::json!({ "team": "other" })),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);

        let resp = app
            .oneshot(json_request(Method::GET, &format!("/v1/keys/{id}"), None))
            .await
            .unwrap();
        let info = body_json(resp).await;
        assert_eq!(info["team"], "other");
        assert_eq!(info["budget"]["max_cost_micros"], 100);
        assert_eq!(info["tokens_per_minute"], 50);
    }

    #[tokio::test]
    async fn put_nonexistent_key_returns_404() {
        let config = test_config();
        let (state, _) = state_with_key_store(&config).await;
        let app = keys_router(state);

        let resp = app
            .oneshot(json_request(
                Method::PUT,
                "/v1/keys/does-not-exist",
                Some(serde_json::json!({ "team": "x" })),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
        let v = body_json(resp).await;
        assert_eq!(v["error"]["type"], "not_found");
    }

    #[tokio::test]
    async fn revoke_key_clears_usage_tracker() {
        let config = test_config();
        let (state, key_store) = state_with_key_store(&config).await;
        let api_key = key_store.create_key("revoke-me", None).await.unwrap();

        state.key_usage.set_key_limits(&api_key.id, Some(1), None);
        state
            .key_usage
            .record_usage(&api_key.id, 5, 0, chrono::Utc::now());
        assert!(
            state
                .key_usage
                .check(&api_key.id, chrono::Utc::now())
                .is_err()
        );

        let app = keys_router(state.clone());
        let resp = app
            .oneshot(json_request(
                Method::DELETE,
                &format!("/v1/keys/{}", api_key.id),
                None,
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let v = body_json(resp).await;
        assert_eq!(v["revoked"], true);

        // Tracker state was cleared: limits gone, usage gone.
        assert!(
            state
                .key_usage
                .check(&api_key.id, chrono::Utc::now())
                .is_ok()
        );
        let period = state
            .key_usage
            .period_usage(&api_key.id, chrono::Utc::now());
        assert_eq!(period.tokens, 0);
        assert_eq!(period.requests, 0);
    }

    #[tokio::test]
    async fn create_key_applies_virtual_key_defaults_when_enabled() {
        let mut config = test_config();
        config.virtual_keys = VirtualKeyConfig {
            enabled: true,
            default_budget: Some(BudgetLimits {
                max_cost_micros: Some(42),
                max_tokens: None,
                max_requests: None,
            }),
            default_tokens_per_minute: Some(7),
        };
        let (state, _) = state_with_key_store(&config).await;
        let app = keys_router(state);

        let id = create_via(&app, serde_json::json!({ "label": "defaulted" })).await;

        let resp = app
            .oneshot(json_request(Method::GET, &format!("/v1/keys/{id}"), None))
            .await
            .unwrap();
        let info = body_json(resp).await;
        assert_eq!(info["budget"]["max_cost_micros"], 42);
        assert_eq!(info["tokens_per_minute"], 7);
    }

    #[tokio::test]
    async fn create_key_ignores_virtual_key_defaults_when_disabled() {
        let mut config = test_config();
        config.virtual_keys = VirtualKeyConfig {
            enabled: false,
            default_budget: Some(BudgetLimits {
                max_cost_micros: Some(42),
                max_tokens: None,
                max_requests: None,
            }),
            default_tokens_per_minute: Some(7),
        };
        let (state, _) = state_with_key_store(&config).await;
        let app = keys_router(state);

        let id = create_via(&app, serde_json::json!({ "label": "plain" })).await;

        let resp = app
            .oneshot(json_request(Method::GET, &format!("/v1/keys/{id}"), None))
            .await
            .unwrap();
        let info = body_json(resp).await;
        assert!(info["budget"].is_null());
        assert!(info["tokens_per_minute"].is_null());
    }

    #[tokio::test]
    async fn create_key_without_virtual_fields_keeps_legacy_metadata_path() {
        let config = test_config();
        let (state, _) = state_with_key_store(&config).await;
        let app = keys_router(state);

        let id = create_via(
            &app,
            serde_json::json!({ "label": "legacy", "metadata": "{\"region\":\"us\"}" }),
        )
        .await;

        let resp = app
            .oneshot(json_request(Method::GET, &format!("/v1/keys/{id}"), None))
            .await
            .unwrap();
        let info = body_json(resp).await;
        assert_eq!(info["metadata"], "{\"region\":\"us\"}");
        assert!(info["team"].is_null());
        assert!(info["budget"].is_null());
        assert!(info["expires_at"].is_null());
        assert!(info["tokens_per_minute"].is_null());
    }
}
