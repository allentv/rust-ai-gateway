//! Audit log query/export handlers + storage-backed [`AuditSink`].
//!
//! [`StorageAuditSink`] persists [`AuditRecord`]s from the event system into
//! the `audit_logs` table via [`AuditStore`]. The HTTP handlers expose
//! filtered queries (`GET /v1/audit`) and JSON/CSV export
//! (`GET /v1/audit/export`). RBAC is enforced by middleware; handlers assume
//! an already-authorized request.

use std::collections::HashMap;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Extension, RawQuery};
use axum::http::{StatusCode, header};
use axum::response::{IntoResponse, Response};
use gateway_core::storage::{AuditFilter, AuditLog, AuditStore};

use crate::AppState;

/// Persists [`gateway_events::types::AuditRecord`]s into the `audit_logs`
/// table through an [`AuditStore`].
///
/// Cloneable and cheap; wire via
/// `gateway_events::plugins::AuditLoggerPlugin::set_sink`.
pub struct StorageAuditSink {
    store: Arc<AuditStore>,
}

impl StorageAuditSink {
    /// Create a sink writing to the given audit store.
    pub fn new(store: Arc<AuditStore>) -> Self {
        Self { store }
    }
}

impl gateway_events::plugins::AuditSink for StorageAuditSink {
    fn record(&self, record: &gateway_events::types::AuditRecord) {
        let log = AuditLog {
            id: uuid::Uuid::new_v4().to_string(),
            request_id: record.request_id.clone(),
            timestamp: record.timestamp.to_rfc3339(),
            user_id: record.user_id.clone(),
            api_key_id: record.api_key_id.clone(),
            provider: record.provider.clone(),
            model: record.model.clone(),
            input_tokens: record.input_tokens.map(i64::from),
            output_tokens: record.output_tokens.map(i64::from),
            total_tokens: record.total_tokens.map(i64::from),
            cost_micros: record
                .cost_micros
                .map(|v| i64::try_from(v).unwrap_or(i64::MAX)),
            latency_ms: record
                .latency_ms
                .map(|v| i64::try_from(v).unwrap_or(i64::MAX)),
            status_code: record.status_code.map(i64::from),
            error: record.error.clone(),
            created_at: chrono::Utc::now().to_rfc3339(),
        };
        // `record` is sync but `insert` is async: fire-and-forget on the
        // runtime; failures are logged, never propagated to the caller.
        let store = Arc::clone(&self.store);
        tokio::spawn(async move {
            if let Err(e) = store.insert(&log).await {
                tracing::warn!(
                    error = %e,
                    request_id = %log.request_id,
                    "failed to persist audit record"
                );
            }
        });
    }
}

/// Uniform error body: `{"error":{"type":"<snake_case>","message":"..."}}`.
type FilterError = (StatusCode, Json<serde_json::Value>);

fn filter_error(status: StatusCode, err_type: &str, message: impl Into<String>) -> FilterError {
    (
        status,
        Json(serde_json::json!({
            "error": { "type": err_type, "message": message.into() }
        })),
    )
}

/// Percent-decode one query component (`+` = space, `%XX` = byte).
fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                if let Ok(v) = u8::from_str_radix(&input[i + 1..i + 3], 16) {
                    out.push(v);
                    i += 3;
                    continue;
                }
                out.push(b'%');
                i += 1;
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Parse a raw query string into decoded key/value pairs. Unknown keys are
/// retained here and ignored by [`parse_filter`].
fn parse_query(raw: Option<&str>) -> HashMap<String, String> {
    let mut params = HashMap::new();
    if let Some(raw) = raw {
        for pair in raw.split('&').filter(|s| !s.is_empty()) {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            params.insert(percent_decode(k), percent_decode(v));
        }
    }
    params
}

/// Map query params to an [`AuditFilter`].
///
/// Param map: `from`, `to`, `user`→`user_id`, `key`→`api_key_id`,
/// `provider`, `status`→`status_code`, `limit`, `offset`. Unknown params are
/// ignored. Invalid integers → 400 `invalid_filter`.
fn parse_filter(params: &HashMap<String, String>) -> Result<AuditFilter, FilterError> {
    fn parse_optional_i64(params: &HashMap<String, String>, key: &str) -> Result<Option<i64>, FilterError> {
        match params.get(key) {
            Some(raw) => raw.parse::<i64>().map(Some).map_err(|_| {
                filter_error(
                    StatusCode::BAD_REQUEST,
                    "invalid_filter",
                    format!("invalid '{key}' parameter: {raw}"),
                )
            }),
            None => Ok(None),
        }
    }

    let mut filter = AuditFilter::default();
    filter.from = params.get("from").cloned();
    filter.to = params.get("to").cloned();
    filter.user_id = params.get("user").cloned();
    filter.api_key_id = params.get("key").cloned();
    filter.provider = params.get("provider").cloned();
    if let Some(status) = parse_optional_i64(params, "status")? {
        filter.status_code = Some(status);
    }
    if let Some(limit) = parse_optional_i64(params, "limit")? {
        filter.limit = limit;
    }
    if let Some(offset) = parse_optional_i64(params, "offset")? {
        filter.offset = offset;
    }
    Ok(filter)
}

/// 503 when audit persistence is not enabled on this state.
fn disabled_error() -> FilterError {
    filter_error(
        StatusCode::SERVICE_UNAVAILABLE,
        "storage_error",
        "Audit logging is not enabled",
    )
}

/// GET /v1/audit — query audit logs with optional filters.
///
/// Query params: `from`, `to`, `user`, `key`, `provider`, `status`, `limit`
/// (default 100, clamped 1..=1000), `offset`. Response:
/// `{"logs": [...], "total": <count matching filter>}` (newest first).
pub async fn list(Extension(state): Extension<Arc<AppState>>, RawQuery(raw): RawQuery) -> Response {
    let Some(store) = state.audit_store.clone() else {
        return disabled_error().into_response();
    };
    let filter = match parse_filter(&parse_query(raw.as_deref())) {
        Ok(f) => f,
        Err(e) => return e.into_response(),
    };
    let total = match store.count(&filter).await {
        Ok(t) => t,
        Err(e) => {
            tracing::error!(error = %e, "audit count failed");
            return filter_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "storage_error",
                e.to_string(),
            )
            .into_response();
        }
    };
    let logs = match store.query(&filter).await {
        Ok(logs) => logs,
        Err(e) => {
            tracing::error!(error = %e, "audit query failed");
            return filter_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "storage_error",
                e.to_string(),
            )
            .into_response();
        }
    };
    Json(serde_json::json!({ "logs": logs, "total": total })).into_response()
}

/// GET /v1/audit/export?format=json|csv — export audit logs as a download.
///
/// `format` defaults to `json`; unknown formats → 400 `invalid_filter`.
/// Same filter params as [`list`]. Responds with
/// `content-disposition: attachment; filename="audit.<ext>"`.
pub async fn export(Extension(state): Extension<Arc<AppState>>, RawQuery(raw): RawQuery) -> Response {
    let Some(store) = state.audit_store.clone() else {
        return disabled_error().into_response();
    };
    let params = parse_query(raw.as_deref());
    let format = params.get("format").map_or("json", String::as_str);
    if format != "json" && format != "csv" {
        return filter_error(
            StatusCode::BAD_REQUEST,
            "invalid_filter",
            format!("invalid export format '{format}'; expected 'json' or 'csv'"),
        )
        .into_response();
    }
    let filter = match parse_filter(&params) {
        Ok(f) => f,
        Err(e) => return e.into_response(),
    };
    let logs = match store.query(&filter).await {
        Ok(logs) => logs,
        Err(e) => {
            tracing::error!(error = %e, "audit export query failed");
            return filter_error(
                StatusCode::INTERNAL_SERVER_ERROR,
                "storage_error",
                e.to_string(),
            )
            .into_response();
        }
    };
    let (body, content_type, filename) = if format == "csv" {
        (
            gateway_core::storage::logs_to_csv(&logs),
            "text/csv",
            "audit.csv",
        )
    } else {
        match gateway_core::storage::logs_to_json(&logs) {
            Ok(body) => (body, "application/json", "audit.json"),
            Err(e) => {
                tracing::error!(error = %e, "audit json export failed");
                return filter_error(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "storage_error",
                    e.to_string(),
                )
                .into_response();
            }
        }
    };
    (
        StatusCode::OK,
        [
            (header::CONTENT_TYPE, content_type.to_string()),
            (
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"{filename}\""),
            ),
        ],
        body,
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::Router;
    use axum::body::Body;
    use axum::http::Request;
    use gateway_events::plugins::AuditSink;
    use tower::ServiceExt;

    use crate::handlers::tests::{EnterpriseStateOpts, body_json, enterprise_state, make_state, test_config};

    /// Verbatim DDL from the wave-2 `audit_logs` migration.
    const AUDIT_DDL: &str = "CREATE TABLE IF NOT EXISTS audit_logs (
        id TEXT PRIMARY KEY,
        request_id TEXT NOT NULL,
        timestamp TEXT NOT NULL,
        user_id TEXT,
        api_key_id TEXT,
        provider TEXT,
        model TEXT,
        input_tokens INTEGER,
        output_tokens INTEGER,
        total_tokens INTEGER,
        cost_micros INTEGER,
        latency_ms INTEGER,
        status_code INTEGER,
        error TEXT,
        created_at TEXT NOT NULL
    )";

    /// Single-connection in-memory pool so the schema is shared by every
    /// query (multi-connection `sqlite::memory:` gives each connection its
    /// own database).
    async fn seeded_store() -> Arc<AuditStore> {
        let pool = sqlx::sqlite::SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("connect sqlite in-memory");
        sqlx::query(AUDIT_DDL)
            .execute(&pool)
            .await
            .expect("create audit_logs");
        Arc::new(AuditStore::new(
            &gateway_core::storage::StoragePool::new_sqlite(pool),
        ))
    }

    fn sample_log(
        id: &str,
        request_id: &str,
        timestamp: &str,
        provider: Option<&str>,
        status_code: Option<i64>,
    ) -> AuditLog {
        AuditLog {
            id: id.to_string(),
            request_id: request_id.to_string(),
            timestamp: timestamp.to_string(),
            user_id: None,
            api_key_id: None,
            provider: provider.map(str::to_string),
            model: None,
            input_tokens: None,
            output_tokens: None,
            total_tokens: None,
            cost_micros: None,
            latency_ms: None,
            status_code,
            error: None,
            created_at: timestamp.to_string(),
        }
    }

    /// Insert three rows: newest at the end; provider/status vary.
    async fn seed_three(store: &AuditStore) {
        for log in [
            sample_log(
                "a",
                "req-a",
                "2026-10-01T00:00:00Z",
                Some("openai"),
                Some(200),
            ),
            sample_log(
                "b",
                "req-b",
                "2026-10-02T00:00:00Z",
                Some("anthropic"),
                Some(200),
            ),
            sample_log(
                "c",
                "req-c",
                "2026-10-03T00:00:00Z",
                Some("openai"),
                Some(500),
            ),
        ] {
            store.insert(&log).await.expect("insert seed row");
        }
    }

    fn app(state: Arc<AppState>) -> Router {
        Router::new()
            .route("/v1/audit", axum::routing::get(list))
            .route("/v1/audit/export", axum::routing::get(export))
            .layer(Extension(state))
    }

    async fn get(app: Router, uri: &str) -> Response {
        app.oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
            .await
            .unwrap()
    }

    // ── StorageAuditSink ────────────────────────────────────────────

    #[tokio::test]
    async fn storage_audit_sink_persists_record_with_conversions() {
        let store = seeded_store().await;
        let sink = StorageAuditSink::new(Arc::clone(&store));

        let record = gateway_events::types::AuditRecord {
            request_id: "req-1".to_string(),
            timestamp: chrono::Utc::now(),
            user_id: Some("user-1".to_string()),
            api_key_id: Some("key-1".to_string()),
            provider: Some("openai".to_string()),
            model: Some("gpt-4".to_string()),
            input_tokens: Some(100),
            output_tokens: Some(50),
            total_tokens: Some(150),
            cost_micros: Some(2_500),
            latency_ms: Some(321),
            status_code: Some(200),
            error: None,
        };
        sink.record(&record);

        // Fire-and-forget insert: give the spawned task time to complete.
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;

        let rows = store.query(&AuditFilter::default()).await.expect("query");
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!(row.request_id, "req-1");
        assert_eq!(row.user_id.as_deref(), Some("user-1"));
        assert_eq!(row.provider.as_deref(), Some("openai"));
        assert_eq!(row.input_tokens, Some(100));
        assert_eq!(row.output_tokens, Some(50));
        assert_eq!(row.total_tokens, Some(150));
        assert_eq!(row.cost_micros, Some(2_500));
        assert_eq!(row.latency_ms, Some(321));
        assert_eq!(row.status_code, Some(200));
        assert!(!row.timestamp.is_empty(), "timestamp should be RFC 3339");
        assert!(!row.id.is_empty(), "id should be a generated uuid");
    }

    #[tokio::test]
    async fn storage_audit_sink_all_none_fields_store_nulls() {
        let store = seeded_store().await;
        let sink = StorageAuditSink::new(Arc::clone(&store));

        let record = gateway_events::types::AuditRecord {
            request_id: "req-2".to_string(),
            timestamp: chrono::Utc::now(),
            user_id: None,
            api_key_id: None,
            provider: None,
            model: None,
            input_tokens: None,
            output_tokens: None,
            total_tokens: None,
            cost_micros: None,
            latency_ms: None,
            status_code: None,
            error: None,
        };
        sink.record(&record);
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;

        let rows = store.query(&AuditFilter::default()).await.expect("query");
        assert_eq!(rows.len(), 1);
        let row = &rows[0];
        assert_eq!(row.request_id, "req-2");
        assert_eq!(row.user_id, None);
        assert_eq!(row.api_key_id, None);
        assert_eq!(row.provider, None);
        assert_eq!(row.model, None);
        assert_eq!(row.input_tokens, None);
        assert_eq!(row.output_tokens, None);
        assert_eq!(row.total_tokens, None);
        assert_eq!(row.cost_micros, None);
        assert_eq!(row.latency_ms, None);
        assert_eq!(row.status_code, None);
        assert_eq!(row.error, None);
    }

    // ── GET /v1/audit ───────────────────────────────────────────────

    #[tokio::test]
    async fn list_returns_logs_newest_first_with_total() {
        let store = seeded_store().await;
        seed_three(&store).await;
        let state = enterprise_state(
            &test_config(),
            EnterpriseStateOpts {
                audit_store: Some(store),
                ..Default::default()
            },
        )
        .await;

        let resp = get(app(state), "/v1/audit?limit=2").await;
        assert_eq!(resp.status(), StatusCode::OK);
        let body = body_json(resp).await;
        let logs = body["logs"].as_array().expect("logs array");
        assert_eq!(logs.len(), 2, "limit=2 caps the page");
        assert_eq!(body["total"], 3, "total counts all matching rows");
        assert_eq!(logs[0]["request_id"], "req-c", "newest first");
        assert_eq!(logs[1]["request_id"], "req-b");
    }

    #[tokio::test]
    async fn list_filters_by_provider() {
        let store = seeded_store().await;
        seed_three(&store).await;
        let state = enterprise_state(
            &test_config(),
            EnterpriseStateOpts {
                audit_store: Some(store),
                ..Default::default()
            },
        )
        .await;

        let resp = get(app(state), "/v1/audit?provider=openai").await;
        assert_eq!(resp.status(), StatusCode::OK);
        let body = body_json(resp).await;
        let logs = body["logs"].as_array().expect("logs array");
        assert_eq!(logs.len(), 2);
        assert_eq!(body["total"], 2);
        for log in logs {
            assert_eq!(log["provider"], "openai");
        }
    }

    #[tokio::test]
    async fn list_filters_by_status() {
        let store = seeded_store().await;
        seed_three(&store).await;
        let state = enterprise_state(
            &test_config(),
            EnterpriseStateOpts {
                audit_store: Some(store),
                ..Default::default()
            },
        )
        .await;

        let resp = get(app(state), "/v1/audit?status=500").await;
        assert_eq!(resp.status(), StatusCode::OK);
        let body = body_json(resp).await;
        let logs = body["logs"].as_array().expect("logs array");
        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0]["request_id"], "req-c");
        assert_eq!(body["total"], 1);
    }

    #[tokio::test]
    async fn list_rejects_invalid_status_param() {
        let store = seeded_store().await;
        let state = enterprise_state(
            &test_config(),
            EnterpriseStateOpts {
                audit_store: Some(store),
                ..Default::default()
            },
        )
        .await;

        let resp = get(app(state), "/v1/audit?status=abc").await;
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        let body = body_json(resp).await;
        assert_eq!(body["error"]["type"], "invalid_filter");
    }

    #[tokio::test]
    async fn list_returns_503_when_audit_store_disabled() {
        // make_state builds AppState with `audit_store: None`.
        let state = make_state(&test_config()).await;

        let resp = get(app(state), "/v1/audit").await;
        assert_eq!(resp.status(), StatusCode::SERVICE_UNAVAILABLE);
        let body = body_json(resp).await;
        assert_eq!(body["error"]["type"], "storage_error");
        assert_eq!(body["error"]["message"], "Audit logging is not enabled");
    }

    // ── GET /v1/audit/export ────────────────────────────────────────

    async fn state_with_two_rows() -> (Arc<AppState>, Arc<AuditStore>) {
        let store = seeded_store().await;
        for log in [
            sample_log(
                "a",
                "req-a",
                "2026-10-01T00:00:00Z",
                Some("openai"),
                Some(200),
            ),
            sample_log(
                "b",
                "req-b",
                "2026-10-02T00:00:00Z",
                Some("anthropic"),
                Some(500),
            ),
        ] {
            store.insert(&log).await.expect("insert seed row");
        }
        let state = enterprise_state(
            &test_config(),
            EnterpriseStateOpts {
                audit_store: Some(Arc::clone(&store)),
                ..Default::default()
            },
        )
        .await;
        (state, store)
    }

    #[tokio::test]
    async fn export_csv_returns_header_and_rows() {
        let (state, _store) = state_with_two_rows().await;

        let resp = get(app(state), "/v1/audit/export?format=csv").await;
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(
            resp.headers().get(header::CONTENT_TYPE).unwrap(),
            "text/csv"
        );
        assert_eq!(
            resp.headers().get(header::CONTENT_DISPOSITION).unwrap(),
            "attachment; filename=\"audit.csv\""
        );
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .unwrap();
        let body = String::from_utf8(bytes.to_vec()).unwrap();

        // HEADER const from gateway-core storage/audit.rs (RFC 4180 export).
        const HEADER: &str = "id,request_id,timestamp,user_id,api_key_id,provider,model,\
input_tokens,output_tokens,total_tokens,cost_micros,latency_ms,status_code,error,created_at";
        assert!(
            body.starts_with(HEADER),
            "csv must start with the header line"
        );
        let lines: Vec<&str> = body.lines().collect();
        assert_eq!(lines.len(), 3, "header + 2 data rows");
        assert!(lines[1].contains("req-b"), "newest first");
        assert!(lines[2].contains("req-a"));
    }

    #[tokio::test]
    async fn export_json_returns_array() {
        let (state, _store) = state_with_two_rows().await;

        let resp = get(app(state), "/v1/audit/export?format=json").await;
        assert_eq!(resp.status(), StatusCode::OK);
        assert_eq!(
            resp.headers().get(header::CONTENT_TYPE).unwrap(),
            "application/json"
        );
        assert_eq!(
            resp.headers().get(header::CONTENT_DISPOSITION).unwrap(),
            "attachment; filename=\"audit.json\""
        );
        let body = body_json(resp).await;
        let arr = body.as_array().expect("json export is an array");
        assert_eq!(arr.len(), 2);
        assert_eq!(arr[0]["request_id"], "req-b", "newest first");
        assert_eq!(arr[1]["request_id"], "req-a");
    }

    #[tokio::test]
    async fn export_defaults_to_json_and_rejects_unknown_format() {
        let (state, _store) = state_with_two_rows().await;

        // Default (no format param) → JSON.
        let resp = get(app(Arc::clone(&state)), "/v1/audit/export").await;
        assert_eq!(resp.status(), StatusCode::OK);
        let body = body_json(resp).await;
        assert_eq!(body.as_array().expect("json export is an array").len(), 2);

        // Unknown format → 400 invalid_filter.
        let resp = get(app(state), "/v1/audit/export?format=xml").await;
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        let body = body_json(resp).await;
        assert_eq!(body["error"]["type"], "invalid_filter");
    }
}
