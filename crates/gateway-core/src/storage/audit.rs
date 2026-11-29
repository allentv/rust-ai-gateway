//! Audit log persistence on the shared storage backend.
//!
//! Provides [`AuditStore`], a thin async wrapper around the `audit_logs` table
//! with fully-parameterized dynamic filtering, plus JSON/CSV export helpers.
//!
//! SQL is built once as a string + ordered bind values (a pure-data step with no
//! sqlx generic bounds), then executed concretely per backend so each driver
//! auto-satisfies its own trait requirements. gateway-core does not depend on
//! gateway-events; wave-3 `audit-api` maps `gateway_events::types::AuditRecord`
//! into the storage-owned [`AuditLog`].

use chrono::{Duration, Utc};

use super::backend::{PoolKind, StorageError, StoragePool};
use super::models::{AuditFilter, AuditLog};

/// Async audit-log store backed by the shared [`StoragePool`].
#[derive(Clone)]
pub struct AuditStore {
    pool: StoragePool,
}

impl AuditStore {
    /// Create a store from a pool wrapper (clones the pool handle).
    pub fn new(pool: &StoragePool) -> Self {
        Self { pool: pool.clone() }
    }

    /// Insert a single audit log row.
    pub async fn insert(&self, log: &AuditLog) -> Result<(), StorageError> {
        match self.pool.kind() {
            PoolKind::Sqlite => sqlite_audit::insert(self.pool.sqlite(), log).await,
            #[cfg(feature = "storage-postgres")]
            PoolKind::Postgres => pg_audit::insert(self.pool.postgres(), log).await,
            #[cfg(feature = "storage-mysql")]
            PoolKind::Mysql => mysql_audit::insert(self.pool.mysql(), log).await,
        }
    }

    /// Query audit logs matching the filter, newest first (by `timestamp`).
    ///
    /// Only filter fields that are `Some` are applied. `limit`/`offset` are
    /// clamped per [`AuditFilter::clamped_limit`] / [`AuditFilter::saturating_offset`].
    pub async fn query(&self, filter: &AuditFilter) -> Result<Vec<AuditLog>, StorageError> {
        match self.pool.kind() {
            PoolKind::Sqlite => sqlite_audit::query(self.pool.sqlite(), filter).await,
            #[cfg(feature = "storage-postgres")]
            PoolKind::Postgres => pg_audit::query(self.pool.postgres(), filter).await,
            #[cfg(feature = "storage-mysql")]
            PoolKind::Mysql => mysql_audit::query(self.pool.mysql(), filter).await,
        }
    }

    /// Count audit logs matching the filter (ignores limit/offset).
    pub async fn count(&self, filter: &AuditFilter) -> Result<i64, StorageError> {
        match self.pool.kind() {
            PoolKind::Sqlite => sqlite_audit::count(self.pool.sqlite(), filter).await,
            #[cfg(feature = "storage-postgres")]
            PoolKind::Postgres => pg_audit::count(self.pool.postgres(), filter).await,
            #[cfg(feature = "storage-mysql")]
            PoolKind::Mysql => mysql_audit::count(self.pool.mysql(), filter).await,
        }
    }

    /// Delete audit logs whose `created_at` is older than `now - retention_days`.
    ///
    /// Returns the number of rows deleted. `retention_days == 0` is a no-op and
    /// returns `Ok(0)`.
    pub async fn purge_older_than(&self, retention_days: u32) -> Result<u64, StorageError> {
        if retention_days == 0 {
            return Ok(0);
        }
        let cutoff = (Utc::now() - Duration::days(i64::from(retention_days))).to_rfc3339();
        match self.pool.kind() {
            PoolKind::Sqlite => sqlite_audit::purge(self.pool.sqlite(), &cutoff).await,
            #[cfg(feature = "storage-postgres")]
            PoolKind::Postgres => pg_audit::purge(self.pool.postgres(), &cutoff).await,
            #[cfg(feature = "storage-mysql")]
            PoolKind::Mysql => mysql_audit::purge(self.pool.mysql(), &cutoff).await,
        }
    }
}

/// Serialize a slice of audit logs to a JSON array string.
pub fn logs_to_json(logs: &[AuditLog]) -> Result<String, StorageError> {
    serde_json::to_string(logs).map_err(|e| StorageError::Serialization(e.to_string()))
}

/// Serialize a slice of audit logs to CSV (header row + one row per log).
///
/// Fields containing a comma, quote, or newline are quoted per RFC 4180, with
/// embedded quotes doubled. `None` values render as empty fields.
pub fn logs_to_csv(logs: &[AuditLog]) -> String {
    const HEADER: &str = "id,request_id,timestamp,user_id,api_key_id,provider,model,\
input_tokens,output_tokens,total_tokens,cost_micros,latency_ms,status_code,error,created_at";
    let mut out = String::from(HEADER);
    for log in logs {
        out.push('\n');
        out.push_str(&csv_escape(&log.id));
        out.push(',');
        out.push_str(&csv_escape(&log.request_id));
        out.push(',');
        out.push_str(&csv_escape(&log.timestamp));
        out.push(',');
        push_opt(&mut out, &log.user_id);
        out.push(',');
        push_opt(&mut out, &log.api_key_id);
        out.push(',');
        push_opt(&mut out, &log.provider);
        out.push(',');
        push_opt(&mut out, &log.model);
        out.push(',');
        push_num(&mut out, log.input_tokens);
        out.push(',');
        push_num(&mut out, log.output_tokens);
        out.push(',');
        push_num(&mut out, log.total_tokens);
        out.push(',');
        push_num(&mut out, log.cost_micros);
        out.push(',');
        push_num(&mut out, log.latency_ms);
        out.push(',');
        push_num(&mut out, log.status_code);
        out.push(',');
        push_opt(&mut out, &log.error);
        out.push(',');
        out.push_str(&csv_escape(&log.created_at));
    }
    out
}

/// Append an optional string cell (RFC 4180-escaped, `None` → empty).
fn push_opt(out: &mut String, v: &Option<String>) {
    if let Some(s) = v {
        out.push_str(&csv_escape(s));
    }
}

/// Append an optional numeric cell (`None` → empty).
fn push_num(out: &mut String, v: Option<i64>) {
    if let Some(n) = v {
        out.push_str(&n.to_string());
    }
}

/// Quote a field if it contains a comma, double-quote, or newline; double quotes.
fn csv_escape(field: &str) -> String {
    if field.contains(',') || field.contains('"') || field.contains('\n') || field.contains('\r') {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}

// ---------------------------------------------------------------------------
// Pure SQL + bind construction (no sqlx generic bounds)
// ---------------------------------------------------------------------------

/// Placeholder style for a backend.
#[derive(Clone, Copy)]
enum Dialect {
    /// `?` positional placeholders (SQLite, MySQL).
    Question,
    /// `$1..$N` numbered placeholders (PostgreSQL).
    // Only constructed by the `storage-postgres` backend; allow dead-code when off.
    #[cfg_attr(not(feature = "storage-postgres"), allow(dead_code))]
    Dollar,
}

impl Dialect {
    fn placeholder(self, n: usize) -> String {
        match self {
            Dialect::Question => "?".to_string(),
            Dialect::Dollar => format!("${n}"),
        }
    }
}

/// A bindable value to apply to a query in order.
enum BindVal {
    Str(Option<String>),
    Int(Option<i64>),
}

/// A fully-built SQL statement plus its ordered bind values.
struct QueryPlan {
    sql: String,
    binds: Vec<BindVal>,
}

fn build_insert(d: Dialect, log: &AuditLog) -> QueryPlan {
    let cols = [
        "id",
        "request_id",
        "timestamp",
        "user_id",
        "api_key_id",
        "provider",
        "model",
        "input_tokens",
        "output_tokens",
        "total_tokens",
        "cost_micros",
        "latency_ms",
        "status_code",
        "error",
        "created_at",
    ];
    let phs: Vec<String> = (1..=cols.len()).map(|i| d.placeholder(i)).collect();
    let sql = format!(
        "INSERT INTO audit_logs ({}) VALUES ({})",
        cols.join(", "),
        phs.join(", ")
    );
    let binds = vec![
        BindVal::Str(Some(log.id.clone())),
        BindVal::Str(Some(log.request_id.clone())),
        BindVal::Str(Some(log.timestamp.clone())),
        BindVal::Str(log.user_id.clone()),
        BindVal::Str(log.api_key_id.clone()),
        BindVal::Str(log.provider.clone()),
        BindVal::Str(log.model.clone()),
        BindVal::Int(log.input_tokens),
        BindVal::Int(log.output_tokens),
        BindVal::Int(log.total_tokens),
        BindVal::Int(log.cost_micros),
        BindVal::Int(log.latency_ms),
        BindVal::Int(log.status_code),
        BindVal::Str(log.error.clone()),
        BindVal::Str(Some(log.created_at.clone())),
    ];
    QueryPlan { sql, binds }
}

/// Build ` AND <col> <op> <placeholder>` clauses for every set filter field.
/// Returns the joined condition fragment (empty when no filters, else already
/// prefixed with ` AND `) and its binds.
fn build_where(d: Dialect, filter: &AuditFilter) -> (String, Vec<BindVal>) {
    let mut sql = String::new();
    let mut binds: Vec<BindVal> = Vec::new();
    if let Some(v) = &filter.from {
        sql.push_str(&format!(
            " AND timestamp >= {}",
            d.placeholder(binds.len() + 1)
        ));
        binds.push(BindVal::Str(Some(v.clone())));
    }
    if let Some(v) = &filter.to {
        sql.push_str(&format!(
            " AND timestamp <= {}",
            d.placeholder(binds.len() + 1)
        ));
        binds.push(BindVal::Str(Some(v.clone())));
    }
    if let Some(v) = &filter.user_id {
        sql.push_str(&format!(
            " AND user_id = {}",
            d.placeholder(binds.len() + 1)
        ));
        binds.push(BindVal::Str(Some(v.clone())));
    }
    if let Some(v) = &filter.api_key_id {
        sql.push_str(&format!(
            " AND api_key_id = {}",
            d.placeholder(binds.len() + 1)
        ));
        binds.push(BindVal::Str(Some(v.clone())));
    }
    if let Some(v) = &filter.provider {
        sql.push_str(&format!(
            " AND provider = {}",
            d.placeholder(binds.len() + 1)
        ));
        binds.push(BindVal::Str(Some(v.clone())));
    }
    if let Some(v) = filter.status_code {
        sql.push_str(&format!(
            " AND status_code = {}",
            d.placeholder(binds.len() + 1)
        ));
        binds.push(BindVal::Int(Some(v)));
    }
    (sql, binds)
}

fn build_query(d: Dialect, filter: &AuditFilter) -> QueryPlan {
    let (where_sql, mut binds) = build_where(d, filter);
    let sql = format!(
        "SELECT * FROM audit_logs WHERE 1=1{where_sql} ORDER BY timestamp DESC LIMIT {} OFFSET {}",
        d.placeholder(binds.len() + 1),
        d.placeholder(binds.len() + 2),
    );
    binds.push(BindVal::Int(Some(filter.clamped_limit())));
    binds.push(BindVal::Int(Some(filter.saturating_offset())));
    QueryPlan { sql, binds }
}

fn build_count(d: Dialect, filter: &AuditFilter) -> QueryPlan {
    let (where_sql, binds) = build_where(d, filter);
    let sql = format!("SELECT COUNT(*) FROM audit_logs WHERE 1=1{where_sql}");
    QueryPlan { sql, binds }
}

fn build_purge(d: Dialect, cutoff: &str) -> QueryPlan {
    let sql = format!(
        "DELETE FROM audit_logs WHERE created_at < {}",
        d.placeholder(1)
    );
    QueryPlan {
        sql,
        binds: vec![BindVal::Str(Some(cutoff.to_string()))],
    }
}

// ---------------------------------------------------------------------------
// Per-backend concrete executors (macro-stamped)
// ---------------------------------------------------------------------------

macro_rules! audit_backend {
    ($name:ident, $pool_ty:ty, $dialect:expr) => {
        mod $name {
            use super::{
                AuditFilter, AuditLog, BindVal, Dialect, StorageError, build_count, build_insert, build_purge,
                build_query,
            };

            pub(super) async fn insert(pool: &$pool_ty, log: &AuditLog) -> Result<(), StorageError> {
                let plan = build_insert($dialect, log);
                let mut q = sqlx::query(sqlx::AssertSqlSafe(plan.sql.as_str()));
                for b in &plan.binds {
                    q = match b {
                        BindVal::Str(s) => q.bind(s.clone()),
                        BindVal::Int(i) => q.bind(*i),
                    };
                }
                q.execute(pool)
                    .await
                    .map_err(|e| StorageError::QueryError(e.to_string()))?;
                Ok(())
            }

            pub(super) async fn query(pool: &$pool_ty, filter: &AuditFilter) -> Result<Vec<AuditLog>, StorageError> {
                let plan = build_query($dialect, filter);
                let mut q = sqlx::query_as::<_, AuditLog>(sqlx::AssertSqlSafe(plan.sql.as_str()));
                for b in &plan.binds {
                    q = match b {
                        BindVal::Str(s) => q.bind(s.clone()),
                        BindVal::Int(i) => q.bind(*i),
                    };
                }
                q.fetch_all(pool)
                    .await
                    .map_err(|e| StorageError::QueryError(e.to_string()))
            }

            pub(super) async fn count(pool: &$pool_ty, filter: &AuditFilter) -> Result<i64, StorageError> {
                let plan = build_count($dialect, filter);
                let mut q = sqlx::query_scalar::<_, i64>(sqlx::AssertSqlSafe(plan.sql.as_str()));
                for b in &plan.binds {
                    q = match b {
                        BindVal::Str(s) => q.bind(s.clone()),
                        BindVal::Int(i) => q.bind(*i),
                    };
                }
                q.fetch_one(pool)
                    .await
                    .map_err(|e| StorageError::QueryError(e.to_string()))
            }

            pub(super) async fn purge(pool: &$pool_ty, cutoff: &str) -> Result<u64, StorageError> {
                let plan = build_purge($dialect, cutoff);
                let mut q = sqlx::query(sqlx::AssertSqlSafe(plan.sql.as_str()));
                for b in &plan.binds {
                    q = match b {
                        BindVal::Str(s) => q.bind(s.clone()),
                        BindVal::Int(i) => q.bind(*i),
                    };
                }
                let res = q
                    .execute(pool)
                    .await
                    .map_err(|e| StorageError::QueryError(e.to_string()))?;
                Ok(res.rows_affected())
            }
        }
    };
}

audit_backend!(sqlite_audit, sqlx::sqlite::SqlitePool, Dialect::Question);
#[cfg(feature = "storage-postgres")]
audit_backend!(pg_audit, sqlx::postgres::PgPool, Dialect::Dollar);
#[cfg(feature = "storage-mysql")]
audit_backend!(mysql_audit, sqlx::mysql::MySqlPool, Dialect::Question);

// ---------------------------------------------------------------------------
// Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::super::backend::StorageBackend;
    use super::super::sqlite::SqliteBackend;
    use super::*;
    use gateway_config::schema::StorageConfig;

    async fn test_store() -> AuditStore {
        let config = StorageConfig {
            backend: "sqlite".into(),
            database_url: None,
            database_path: ":memory:".to_string(),
            max_connections: 1,
        };
        let backend = SqliteBackend::new(&config).await.expect("backend");
        backend.run_migrations().await.expect("migrations");
        AuditStore::new(backend.pool())
    }

    fn log(id: &str, request_id: &str, ts: &str) -> AuditLog {
        AuditLog {
            id: id.to_string(),
            request_id: request_id.to_string(),
            timestamp: ts.to_string(),
            user_id: Some("user-1".to_string()),
            api_key_id: Some("key-1".to_string()),
            provider: Some("openai".to_string()),
            model: Some("gpt-4".to_string()),
            input_tokens: Some(10),
            output_tokens: Some(20),
            total_tokens: Some(30),
            cost_micros: Some(1234),
            latency_ms: Some(55),
            status_code: Some(200),
            error: None,
            created_at: ts.to_string(),
        }
    }

    #[tokio::test]
    async fn insert_and_query_roundtrip() {
        let store = test_store().await;
        let l = log("a1", "req-1", "2026-10-01T00:00:00Z");
        store.insert(&l).await.expect("insert");

        let rows = store.query(&AuditFilter::default()).await.expect("query");
        assert_eq!(rows.len(), 1);
        let r = &rows[0];
        assert_eq!(r.id, "a1");
        assert_eq!(r.request_id, "req-1");
        assert_eq!(r.user_id.as_deref(), Some("user-1"));
        assert_eq!(r.provider.as_deref(), Some("openai"));
        assert_eq!(r.input_tokens, Some(10));
        assert_eq!(r.cost_micros, Some(1234));
        assert_eq!(r.status_code, Some(200));
        assert_eq!(r.error, None);
    }

    #[tokio::test]
    async fn filter_by_each_field() {
        let store = test_store().await;
        store
            .insert(&log("a1", "req-1", "2026-10-01T00:00:00Z"))
            .await
            .unwrap();
        let mut b2 = log("a2", "req-2", "2026-10-02T00:00:00Z");
        b2.user_id = Some("user-2".into());
        b2.provider = Some("anthropic".into());
        b2.status_code = Some(500);
        b2.api_key_id = Some("key-2".into());
        store.insert(&b2).await.unwrap();

        let f = AuditFilter {
            user_id: Some("user-2".into()),
            ..Default::default()
        };
        let rows = store.query(&f).await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "a2");

        let f = AuditFilter {
            provider: Some("openai".into()),
            ..Default::default()
        };
        assert_eq!(store.query(&f).await.unwrap().len(), 1);

        let f = AuditFilter {
            status_code: Some(500),
            ..Default::default()
        };
        assert_eq!(store.query(&f).await.unwrap().len(), 1);

        let f = AuditFilter {
            api_key_id: Some("key-2".into()),
            ..Default::default()
        };
        assert_eq!(store.query(&f).await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn filter_by_time_range() {
        let store = test_store().await;
        store
            .insert(&log("a1", "r1", "2026-10-01T00:00:00Z"))
            .await
            .unwrap();
        store
            .insert(&log("a2", "r2", "2026-10-02T00:00:00Z"))
            .await
            .unwrap();
        store
            .insert(&log("a3", "r3", "2026-10-03T00:00:00Z"))
            .await
            .unwrap();

        let f = AuditFilter {
            from: Some("2026-10-02T00:00:00Z".into()),
            ..Default::default()
        };
        let rows = store.query(&f).await.unwrap();
        assert_eq!(rows.len(), 2); // a2, a3

        let f = AuditFilter {
            to: Some("2026-10-01T12:00:00Z".into()),
            ..Default::default()
        };
        assert_eq!(store.query(&f).await.unwrap().len(), 1); // a1

        let f = AuditFilter {
            from: Some("2026-10-01T12:00:00Z".into()),
            to: Some("2026-10-02T12:00:00Z".into()),
            ..Default::default()
        };
        assert_eq!(store.query(&f).await.unwrap().len(), 1); // a2
    }

    #[tokio::test]
    async fn newest_first_ordering() {
        let store = test_store().await;
        store
            .insert(&log("old", "r1", "2026-10-01T00:00:00Z"))
            .await
            .unwrap();
        store
            .insert(&log("new", "r2", "2026-10-03T00:00:00Z"))
            .await
            .unwrap();
        store
            .insert(&log("mid", "r3", "2026-10-02T00:00:00Z"))
            .await
            .unwrap();

        let rows = store.query(&AuditFilter::default()).await.unwrap();
        let ids: Vec<&str> = rows.iter().map(|r| r.id.as_str()).collect();
        assert_eq!(ids, vec!["new", "mid", "old"]);
    }

    #[tokio::test]
    async fn limit_and_offset() {
        let store = test_store().await;
        for i in 0..5 {
            let ts = format!("2026-10-0{}T00:00:00Z", i + 1);
            store
                .insert(&log(&format!("id{i}"), &format!("r{i}"), &ts))
                .await
                .unwrap();
        }
        let f = AuditFilter {
            limit: 2,
            offset: 1,
            ..Default::default()
        };
        let rows = store.query(&f).await.unwrap();
        assert_eq!(rows.len(), 2);
        // newest-first: id4,id3,id2,id1,id0 → skip 1 (id4), take id3,id2
        assert_eq!(rows[0].id, "id3");
        assert_eq!(rows[1].id, "id2");
    }

    #[test]
    fn limit_clamped_and_offset_saturating() {
        assert_eq!(
            AuditFilter {
                limit: 0,
                ..Default::default()
            }
            .clamped_limit(),
            1
        );
        assert_eq!(
            AuditFilter {
                limit: 5000,
                ..Default::default()
            }
            .clamped_limit(),
            1000
        );
        assert_eq!(
            AuditFilter {
                offset: -5,
                ..Default::default()
            }
            .saturating_offset(),
            0
        );
        assert_eq!(AuditFilter::default().clamped_limit(), 100);
    }

    #[tokio::test]
    async fn count_matches_filter() {
        let store = test_store().await;
        store
            .insert(&log("a1", "r1", "2026-10-01T00:00:00Z"))
            .await
            .unwrap();
        let mut b2 = log("a2", "r2", "2026-10-02T00:00:00Z");
        b2.provider = Some("anthropic".into());
        store.insert(&b2).await.unwrap();

        assert_eq!(store.count(&AuditFilter::default()).await.unwrap(), 2);
        let f = AuditFilter {
            provider: Some("anthropic".into()),
            ..Default::default()
        };
        assert_eq!(store.count(&f).await.unwrap(), 1);
    }

    #[tokio::test]
    async fn purge_deletes_only_old_rows() {
        let store = test_store().await;
        let old_ts = (Utc::now() - Duration::days(40)).to_rfc3339();
        let new_ts = Utc::now().to_rfc3339();
        let mut old = log("old", "r1", &old_ts);
        old.created_at = old_ts.clone();
        store.insert(&old).await.unwrap();
        let mut fresh = log("new", "r2", &new_ts);
        fresh.created_at = new_ts.clone();
        store.insert(&fresh).await.unwrap();

        let deleted = store.purge_older_than(30).await.unwrap();
        assert_eq!(deleted, 1);
        let rows = store.query(&AuditFilter::default()).await.unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, "new");
    }

    #[tokio::test]
    async fn purge_zero_days_is_noop() {
        let store = test_store().await;
        store
            .insert(&log("a1", "r1", "2026-10-01T00:00:00Z"))
            .await
            .unwrap();
        let deleted = store.purge_older_than(0).await.unwrap();
        assert_eq!(deleted, 0);
        assert_eq!(store.query(&AuditFilter::default()).await.unwrap().len(), 1);
    }

    #[test]
    fn csv_escapes_special_fields() {
        let mut l = log("id,1", "req\n1", "2026-10-01T00:00:00Z");
        l.provider = Some("has,comma".into());
        l.model = Some("has\"quote".into());
        l.error = Some("line1\nline2".into());
        l.user_id = None;
        let csv = logs_to_csv(std::slice::from_ref(&l));
        // Header is the first line; assert the escaped fields appear in the record.
        assert!(csv.starts_with("id,request_id,timestamp,"), "header: {csv}");
        assert!(csv.contains("\"id,1\""), "comma in id: {csv}");
        assert!(csv.contains("\"req\n1\""), "newline in request_id: {csv}");
        assert!(csv.contains("\"has,comma\""), "comma in provider: {csv}");
        assert!(
            csv.contains("\"has\"\"quote\""),
            "doubled quote in model: {csv}"
        );
        assert!(csv.contains("\"line1\nline2\""), "newline in error: {csv}");
    }

    #[test]
    fn csv_none_renders_empty() {
        let mut l = log("id1", "req1", "2026-10-01T00:00:00Z");
        l.user_id = None;
        l.provider = None;
        l.input_tokens = None;
        let csv = logs_to_csv(std::slice::from_ref(&l));
        let row = csv.split('\n').nth(1).unwrap();
        // user_id (idx3), provider (idx5), input_tokens (idx7) are empty.
        let cells: Vec<&str> = row.split(',').collect();
        assert_eq!(cells[3], "");
        assert_eq!(cells[5], "");
        assert_eq!(cells[7], "");
    }

    #[tokio::test]
    async fn json_shape() {
        let store = test_store().await;
        store
            .insert(&log("a1", "req-1", "2026-10-01T00:00:00Z"))
            .await
            .unwrap();
        let rows = store.query(&AuditFilter::default()).await.unwrap();
        let json = logs_to_json(&rows).expect("json");
        let v: serde_json::Value = serde_json::from_str(&json).expect("parse");
        assert!(v.is_array());
        assert_eq!(v.as_array().unwrap().len(), 1);
        let obj = &v[0];
        assert_eq!(obj["id"], "a1");
        assert_eq!(obj["request_id"], "req-1");
        assert_eq!(obj["provider"], "openai");
        assert_eq!(obj["input_tokens"], 10);
        assert_eq!(obj["status_code"], 200);
        // Nullable fields serialize as null.
        assert!(obj["error"].is_null());
    }
}
