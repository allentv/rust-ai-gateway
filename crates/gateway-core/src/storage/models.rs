use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::sqlite::SqlitePool;

/// A registered user.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct User {
    pub id: String,
    pub email: String,
    pub password_hash: Option<String>,
    pub display_name: String,
    pub role: String,
    pub auth_method: String,
    pub sso_subject: Option<String>,
    pub sso_idp: Option<String>,
    pub team_ids: String,
    pub created_at: String,
    pub updated_at: String,
    pub deactivated_at: Option<String>,
    /// SSO department claim (if provided by the IdP).
    pub department: Option<String>,
    /// SSO job title claim (if provided by the IdP).
    pub job_title: Option<String>,
    /// JSON-encoded bag of extra SSO attributes (custom claims).
    pub sso_attributes: Option<String>,
}

/// An invitation to join the gateway.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct Invitation {
    pub id: String,
    pub email: String,
    pub role: String,
    pub team_ids: String,
    pub token_hash: String,
    pub expires_at: String,
    pub accepted_at: Option<String>,
    pub created_at: String,
}

/// An API key belonging to a user.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct ApiKey {
    pub id: String,
    pub user_id: Option<String>,
    pub name: String,
    pub key_hash: String,
    pub prefix: String,
    pub created_at: String,
    pub last_used_at: Option<String>,
    pub request_count: i64,
    pub token_count: i64,
    pub revoked: i64,
}

impl ApiKey {
    /// Create a new API key. Returns the created key with generated id and timestamp.
    pub async fn create(
        pool: &SqlitePool,
        user_id: Option<&str>,
        name: &str,
        key_hash: &str,
        prefix: &str,
    ) -> Result<Self, sqlx::Error> {
        let id = uuid::Uuid::new_v4().to_string();
        let created_at = Utc::now().to_rfc3339();
        sqlx::query_as::<_, Self>(
            r#"
            INSERT INTO api_keys (id, user_id, name, key_hash, prefix, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            RETURNING *
            "#,
        )
        .bind(&id)
        .bind(user_id)
        .bind(name)
        .bind(key_hash)
        .bind(prefix)
        .bind(&created_at)
        .fetch_one(pool)
        .await
    }

    /// Get an API key by id.
    pub async fn get_by_id(pool: &SqlitePool, id: &str) -> Result<Option<Self>, sqlx::Error> {
        sqlx::query_as::<_, Self>("SELECT * FROM api_keys WHERE id = ?1")
            .bind(id)
            .fetch_optional(pool)
            .await
    }

    /// Get an API key by its SHA-256 hash.
    pub async fn get_by_key_hash(pool: &SqlitePool, key_hash: &str) -> Result<Option<Self>, sqlx::Error> {
        sqlx::query_as::<_, Self>("SELECT * FROM api_keys WHERE key_hash = ?1")
            .bind(key_hash)
            .fetch_optional(pool)
            .await
    }

    /// List all API keys.
    pub async fn list_all(pool: &SqlitePool) -> Result<Vec<Self>, sqlx::Error> {
        sqlx::query_as::<_, Self>("SELECT * FROM api_keys ORDER BY created_at")
            .fetch_all(pool)
            .await
    }

    /// Revoke an API key by id.
    pub async fn revoke(pool: &SqlitePool, id: &str) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE api_keys SET revoked = 1 WHERE id = ?1")
            .bind(id)
            .execute(pool)
            .await?;
        Ok(())
    }

    /// Increment usage counters and update last_used_at.
    pub async fn increment_usage(pool: &SqlitePool, id: &str, tokens: i64) -> Result<(), sqlx::Error> {
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            r#"
            UPDATE api_keys
            SET request_count = request_count + 1,
                token_count = token_count + ?1,
                last_used_at = ?2
            WHERE id = ?3
            "#,
        )
        .bind(tokens)
        .bind(&now)
        .bind(id)
        .execute(pool)
        .await?;
        Ok(())
    }
}

/// A persisted audit log entry for an API request/response.
///
/// Row type for the `audit_logs` table. Mirrors the gateway-events
/// `AuditRecord` shape but is storage-owned (gateway-core does not depend on
/// gateway-events); wave-3 `audit-api` maps between the two.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct AuditLog {
    pub id: String,
    pub request_id: String,
    /// RFC 3339 timestamp of the audited event.
    pub timestamp: String,
    pub user_id: Option<String>,
    pub api_key_id: Option<String>,
    pub provider: Option<String>,
    pub model: Option<String>,
    pub input_tokens: Option<i64>,
    pub output_tokens: Option<i64>,
    pub total_tokens: Option<i64>,
    pub cost_micros: Option<i64>,
    pub latency_ms: Option<i64>,
    pub status_code: Option<i64>,
    pub error: Option<String>,
    /// RFC 3339 record-creation timestamp (used for retention purging).
    pub created_at: String,
}

/// Filter for querying audit logs. All fields optional; unset fields are ignored.
///
/// `limit` defaults to 100 and is clamped to `1..=1000`; `offset` defaults to 0
/// and is clamped to be non-negative. Clamping is applied at query time.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditFilter {
    /// Inclusive lower bound on `timestamp` (RFC 3339).
    pub from: Option<String>,
    /// Inclusive upper bound on `timestamp` (RFC 3339).
    pub to: Option<String>,
    pub user_id: Option<String>,
    pub api_key_id: Option<String>,
    pub provider: Option<String>,
    pub status_code: Option<i64>,
    pub limit: i64,
    pub offset: i64,
}

impl Default for AuditFilter {
    fn default() -> Self {
        Self {
            from: None,
            to: None,
            user_id: None,
            api_key_id: None,
            provider: None,
            status_code: None,
            limit: 100,
            offset: 0,
        }
    }
}

impl AuditFilter {
    /// `limit` clamped to the inclusive range `1..=1000`.
    pub fn clamped_limit(&self) -> i64 {
        self.limit.clamp(1, 1000)
    }

    /// `offset` clamped to be non-negative (saturating at 0).
    pub fn saturating_offset(&self) -> i64 {
        self.offset.max(0)
    }
}
