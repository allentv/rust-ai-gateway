//! API key storage and lifecycle management.
//!
//! [`KeyStore`] wraps a database pool and provides secure API key operations:
//! SHA-256 hashing with per-instance salt, key generation (`gw_<random>`),
//! validation, listing, revocation, and config-key migration.
//!
//! Keys are never stored plaintext. The salt is generated on first startup
//! and persisted in the `meta` table.

use sha2::{Digest, Sha256};
use sqlx::sqlite::SqlitePool;
use tracing::{info, warn};

pub mod budget;

/// Row type for api_keys SELECT queries (id, label, key_prefix, created_at, revoked_at, metadata).
type ApiKeyRow = (
    String,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
);

/// A full API key record returned on creation (includes the secret).
#[derive(Debug, Clone, serde::Serialize)]
pub struct ApiKey {
    pub id: String,
    pub label: String,
    pub key_prefix: String,
    pub created_at: String,
    pub revoked_at: Option<String>,
    pub metadata: Option<String>,
    /// The plaintext secret — only present on creation, never stored.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secret: Option<String>,
}

/// Summary of an API key (no hash, no secret).
#[derive(Debug, Clone, serde::Serialize)]
pub struct ApiKeySummary {
    pub id: String,
    pub label: String,
    pub key_prefix: String,
    pub created_at: String,
    pub revoked_at: Option<String>,
    pub metadata: Option<String>,
}

/// Structured per-key metadata stored as JSON in the `metadata` column.
///
/// All fields are optional; unset limits are unenforced. `expires_at` is an
/// RFC 3339 timestamp — a key whose `expires_at` is in the past validates as
/// `None` (treated as revoked).
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct KeyMetadata {
    /// Team or project this key belongs to.
    pub team: Option<String>,
    /// Budget limits for this key (current calendar month, UTC).
    pub budget: Option<gateway_config::schema::BudgetLimits>,
    /// RFC 3339 expiry timestamp; past values invalidate the key.
    pub expires_at: Option<String>,
    /// Per-key tokens-per-minute limit (fixed 60-second windows).
    pub tokens_per_minute: Option<u32>,
}

/// Extended validation result: key identity plus structured metadata.
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ValidatedKeyInfo {
    pub id: String,
    pub label: String,
    pub metadata: KeyMetadata,
}

/// Errors from key store operations.
#[derive(Debug, thiserror::Error)]
pub enum KeyStoreError {
    #[error("database error: {0}")]
    Database(#[from] sqlx::Error),

    #[error("key not found: {0}")]
    NotFound(String),

    #[error("key already revoked: {0}")]
    AlreadyRevoked(String),

    #[error("label already exists: {0}")]
    DuplicateLabel(String),

    #[error("metadata serialization error: {0}")]
    Metadata(#[from] serde_json::Error),
}

/// Central API key store backed by SQLite.
///
/// All keys are stored as SHA-256 hashes salted with a per-instance random
/// value generated on first startup.
pub struct KeyStore {
    pool: SqlitePool,
    /// Hex-encoded SHA-256 salt, loaded from the `meta` table.
    pub(crate) salt: String,
}

impl KeyStore {
    /// Create a new `KeyStore`, loading or generating the instance salt.
    pub async fn new(pool: SqlitePool) -> Result<Self, KeyStoreError> {
        let salt = Self::load_or_generate_salt(&pool).await?;
        info!("KeyStore initialized with instance salt");
        Ok(Self { pool, salt })
    }

    /// Hash a plaintext API key using SHA-256 with the instance salt.
    pub fn hash_key(&self, key: &str) -> String {
        let mut hasher = Sha256::new();
        hasher.update(key.as_bytes());
        hasher.update(self.salt.as_bytes());
        hex::encode(hasher.finalize())
    }

    /// Create a new API key.
    ///
    /// Generates a `gw_<22-base64url-chars>` secret, hashes it, and stores it.
    /// Returns the full key object including the plaintext secret (shown once).
    pub async fn create_key(&self, label: &str, metadata: Option<&str>) -> Result<ApiKey, KeyStoreError> {
        let secret = Self::generate_secret();
        let key_hash = self.hash_key(&secret);
        let key_prefix = secret.chars().take(11).collect::<String>(); // "gw_" + 8 chars

        let id = uuid::Uuid::new_v4().to_string();
        let created_at = chrono::Utc::now().to_rfc3339();

        sqlx::query(
            r#"INSERT INTO key_store (id, label, key_hash, key_prefix, created_at, metadata)
               VALUES (?1, ?2, ?3, ?4, ?5, ?6)"#,
        )
        .bind(&id)
        .bind(label)
        .bind(&key_hash)
        .bind(&key_prefix)
        .bind(&created_at)
        .bind(metadata)
        .execute(&self.pool)
        .await?;

        info!(label, id = %id, "created API key");

        Ok(ApiKey {
            id,
            label: label.to_string(),
            key_prefix,
            created_at,
            revoked_at: None,
            metadata: metadata.map(|s| s.to_string()),
            secret: Some(secret),
        })
    }

    /// Create a new API key with structured [`KeyMetadata`] (team, budget,
    /// expiry, TPM). The metadata is serialized as JSON into the existing
    /// `metadata` column.
    pub async fn create_key_with_options(&self, label: &str, meta: &KeyMetadata) -> Result<ApiKey, KeyStoreError> {
        let json = serde_json::to_string(meta)?;
        self.create_key(label, Some(&json)).await
    }

    /// Replace a key's structured metadata.
    ///
    /// Errors with [`KeyStoreError::NotFound`] when the key does not exist.
    pub async fn update_key_metadata(&self, id: &str, meta: &KeyMetadata) -> Result<(), KeyStoreError> {
        let json = serde_json::to_string(meta)?;
        let result = sqlx::query("UPDATE key_store SET metadata = ?1 WHERE id = ?2")
            .bind(&json)
            .bind(id)
            .execute(&self.pool)
            .await?;
        if result.rows_affected() == 0 {
            return Err(KeyStoreError::NotFound(id.to_string()));
        }
        Ok(())
    }

    /// Get a key's structured metadata.
    ///
    /// `Ok(None)` when the key does not exist or its stored metadata fails
    /// to parse (warned, never panicked). Keys created without metadata
    /// return `Ok(Some(KeyMetadata::default()))`.
    pub async fn get_key_metadata(&self, id: &str) -> Result<Option<KeyMetadata>, KeyStoreError> {
        let row: Option<(Option<String>,)> = sqlx::query_as("SELECT metadata FROM key_store WHERE id = ?1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;

        match row {
            None => Ok(None),
            Some((None,)) => Ok(Some(KeyMetadata::default())),
            Some((Some(json),)) => match serde_json::from_str::<KeyMetadata>(&json) {
                Ok(meta) => Ok(Some(meta)),
                Err(e) => {
                    warn!(key_id = %id, error = %e, "unparseable key metadata");
                    Ok(None)
                }
            },
        }
    }

    /// Validate a plaintext API key by hashing and looking up the hash.
    ///
    /// Returns `None` for revoked, expired, or missing keys, and for keys
    /// whose stored metadata fails to parse. Returns `Some((id, label))`
    /// for valid keys.
    pub async fn validate_key(&self, key: &str) -> Result<Option<(String, String)>, KeyStoreError> {
        Ok(self
            .validate_key_info(key)
            .await?
            .map(|info| (info.id, info.label)))
    }

    /// Validate a plaintext API key and return extended info including
    /// structured [`KeyMetadata`] (team/budget/expiry/TPM).
    ///
    /// Returns `None` for revoked keys, keys whose `expires_at` (RFC 3339)
    /// is in the past, unknown keys, and keys whose stored metadata fails
    /// to parse (warned, fail-closed — never panicked).
    pub async fn validate_key_info(&self, key: &str) -> Result<Option<ValidatedKeyInfo>, KeyStoreError> {
        let hash = self.hash_key(key);

        let row: Option<(String, String, Option<String>, Option<String>)> =
            sqlx::query_as("SELECT id, label, revoked_at, metadata FROM key_store WHERE key_hash = ?1")
                .bind(&hash)
                .fetch_optional(&self.pool)
                .await?;

        let Some((id, label, revoked_at, metadata_json)) = row else {
            return Ok(None);
        };
        if revoked_at.is_some() {
            // Key exists but is revoked
            return Ok(None);
        }

        let metadata = match metadata_json {
            None => KeyMetadata::default(),
            Some(json) => match serde_json::from_str::<KeyMetadata>(&json) {
                Ok(meta) => meta,
                Err(e) => {
                    warn!(key_id = %id, error = %e, "unparseable key metadata; treating key as invalid");
                    return Ok(None);
                }
            },
        };

        if let Some(expires_at) = &metadata.expires_at {
            match chrono::DateTime::parse_from_rfc3339(expires_at) {
                Ok(dt) if dt.with_timezone(&chrono::Utc) < chrono::Utc::now() => {
                    return Ok(None); // Expired — treated as revoked
                }
                Ok(_) => {}
                Err(e) => {
                    warn!(key_id = %id, expires_at = %expires_at, error = %e, "unparseable expires_at; ignoring expiry");
                }
            }
        }

        Ok(Some(ValidatedKeyInfo {
            id,
            label,
            metadata,
        }))
    }

    /// List all keys without hashes or secrets.
    pub async fn list_keys(&self) -> Result<Vec<ApiKeySummary>, KeyStoreError> {
        let rows: Vec<ApiKeyRow> = sqlx::query_as(
            "SELECT id, label, key_prefix, created_at, revoked_at, metadata FROM key_store ORDER BY created_at",
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(
                |(id, label, key_prefix, created_at, revoked_at, metadata)| ApiKeySummary {
                    id,
                    label,
                    key_prefix,
                    created_at,
                    revoked_at,
                    metadata,
                },
            )
            .collect())
    }

    /// Get a single key by ID.
    pub async fn get_key(&self, id: &str) -> Result<Option<ApiKeySummary>, KeyStoreError> {
        let row: Option<ApiKeyRow> = sqlx::query_as(
            "SELECT id, label, key_prefix, created_at, revoked_at, metadata FROM key_store WHERE id = ?1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(
            |(id, label, key_prefix, created_at, revoked_at, metadata)| ApiKeySummary {
                id,
                label,
                key_prefix,
                created_at,
                revoked_at,
                metadata,
            },
        ))
    }

    /// Soft-revoke a key by setting `revoked_at`.
    ///
    /// Returns error if the key doesn't exist or is already revoked.
    pub async fn revoke_key(&self, id: &str) -> Result<(), KeyStoreError> {
        // Check existence and revocation status
        let row: Option<(String, Option<String>)> =
            sqlx::query_as("SELECT id, revoked_at FROM key_store WHERE id = ?1")
                .bind(id)
                .fetch_optional(&self.pool)
                .await?;

        match row {
            None => Err(KeyStoreError::NotFound(id.to_string())),
            Some((_, Some(_))) => Err(KeyStoreError::AlreadyRevoked(id.to_string())),
            Some((id, None)) => {
                let revoked_at = chrono::Utc::now().to_rfc3339();
                sqlx::query("UPDATE key_store SET revoked_at = ?1 WHERE id = ?2")
                    .bind(&revoked_at)
                    .bind(&id)
                    .execute(&self.pool)
                    .await?;
                info!(id = %id, "revoked API key");
                Ok(())
            }
        }
    }

    /// Import config-based API keys into the database.
    ///
    /// Each key is hashed and stored with a `migrated-<prefix>` label.
    /// Returns the count of keys imported.
    pub async fn import_config_keys(&self, config_keys: &[String]) -> Result<usize, KeyStoreError> {
        let mut count = 0;
        for key in config_keys {
            let hash = self.hash_key(key);
            let prefix = if key.len() >= 8 {
                key[..8].to_string()
            } else {
                key.clone()
            };
            let label = format!("migrated-{}", prefix);
            let id = uuid::Uuid::new_v4().to_string();
            let created_at = chrono::Utc::now().to_rfc3339();

            // Skip if this hash already exists
            let exists: Option<(String,)> = sqlx::query_as("SELECT id FROM key_store WHERE key_hash = ?1")
                .bind(&hash)
                .fetch_optional(&self.pool)
                .await?;

            if exists.is_some() {
                continue;
            }

            sqlx::query(
                r#"INSERT INTO key_store (id, label, key_hash, key_prefix, created_at)
                   VALUES (?1, ?2, ?3, ?4, ?5)"#,
            )
            .bind(&id)
            .bind(&label)
            .bind(&hash)
            .bind(&prefix)
            .bind(&created_at)
            .execute(&self.pool)
            .await?;

            count += 1;
        }

        if count > 0 {
            info!(count, "imported config API keys into database");
        }

        Ok(count)
    }

    /// Check if the key_store table is empty.
    pub async fn is_empty(&self) -> Result<bool, KeyStoreError> {
        let count: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM key_store")
            .fetch_one(&self.pool)
            .await?;
        Ok(count.0 == 0)
    }

    /// Load the instance salt from the `meta` table, or generate and store a
    /// new one on first startup.
    async fn load_or_generate_salt(pool: &SqlitePool) -> Result<String, KeyStoreError> {
        let row: Option<(String,)> = sqlx::query_as("SELECT value FROM meta WHERE key = 'instance_salt'")
            .fetch_optional(pool)
            .await?;

        if let Some((salt,)) = row {
            return Ok(salt);
        }

        // Generate a new 32-byte random salt
        let mut salt_bytes = [0u8; 32];
        use rand::Rng;
        rand::thread_rng().fill(&mut salt_bytes);
        let salt = hex::encode(salt_bytes);

        sqlx::query("INSERT INTO meta (key, value) VALUES ('instance_salt', ?1)")
            .bind(&salt)
            .execute(pool)
            .await?;

        info!("Generated new instance salt for API key hashing");
        Ok(salt)
    }

    /// Generate a `gw_<22-base64url-chars>` secret.
    fn generate_secret() -> String {
        use rand::Rng;
        let mut rng = rand::thread_rng();
        let mut bytes = [0u8; 16]; // 128 bits
        rng.fill(&mut bytes);
        // base64url encode without padding
        let encoded = base64_url::encode(&bytes);
        format!("gw_{}", encoded)
    }
}

#[cfg(test)]
mod tests {
    use super::{KeyMetadata, KeyStore, KeyStoreError};
    use gateway_config::schema::BudgetLimits;
    use sqlx::sqlite::SqlitePool;

    async fn test_pool() -> SqlitePool {
        let pool = SqlitePool::connect("sqlite::memory:").await.unwrap();
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS meta (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            )",
        )
        .execute(&pool)
        .await
        .unwrap();
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS key_store (
                id TEXT PRIMARY KEY,
                label TEXT NOT NULL,
                key_hash TEXT NOT NULL UNIQUE,
                key_prefix TEXT NOT NULL,
                created_at TEXT NOT NULL,
                revoked_at TEXT,
                metadata TEXT
            )",
        )
        .execute(&pool)
        .await
        .unwrap();
        pool
    }

    #[tokio::test]
    async fn test_new_creates_salt() {
        let pool = test_pool().await;
        let _store = KeyStore::new(pool.clone()).await.unwrap();

        let row: (String,) = sqlx::query_as("SELECT value FROM meta WHERE key = 'instance_salt'")
            .fetch_one(&pool)
            .await
            .unwrap();
        assert!(!row.0.is_empty());
    }

    #[tokio::test]
    async fn test_new_reuses_existing_salt() {
        let pool = test_pool().await;
        let store1 = KeyStore::new(pool.clone()).await.unwrap();
        let salt1 = store1.salt.clone();

        let store2 = KeyStore::new(pool.clone()).await.unwrap();
        assert_eq!(salt1, store2.salt);
    }

    #[tokio::test]
    async fn test_hash_key_deterministic() {
        let pool = test_pool().await;
        let store = KeyStore::new(pool).await.unwrap();

        let hash1 = store.hash_key("test-key");
        let hash2 = store.hash_key("test-key");
        assert_eq!(hash1, hash2);
        assert_eq!(hash1.len(), 64);
    }

    #[tokio::test]
    async fn test_hash_key_differs_with_different_salt() {
        let pool1 = test_pool().await;
        let pool2 = test_pool().await;
        let store1 = KeyStore::new(pool1).await.unwrap();
        let store2 = KeyStore::new(pool2).await.unwrap();

        assert_ne!(store1.salt, store2.salt);
        assert_ne!(store1.hash_key("test"), store2.hash_key("test"));
    }

    #[tokio::test]
    async fn test_create_and_validate_key() {
        let pool = test_pool().await;
        let store = KeyStore::new(pool).await.unwrap();

        let api_key = store.create_key("test-key", None).await.unwrap();
        assert!(api_key.secret.is_some());
        assert!(api_key.key_prefix.starts_with("gw_"));

        let secret = api_key.secret.unwrap();
        let result = store.validate_key(&secret).await.unwrap();
        assert!(result.is_some());

        let (id, label) = result.unwrap();
        assert_eq!(id, api_key.id);
        assert_eq!(label, "test-key");
    }

    #[tokio::test]
    async fn test_validate_revoked_key_returns_none() {
        let pool = test_pool().await;
        let store = KeyStore::new(pool).await.unwrap();

        let api_key = store.create_key("revoked-key", None).await.unwrap();
        let secret = api_key.secret.unwrap();

        store.revoke_key(&api_key.id).await.unwrap();

        let result = store.validate_key(&secret).await.unwrap();
        assert!(result.is_none());
    }

    #[tokio::test]
    async fn test_validate_invalid_key_returns_none() {
        let pool = test_pool().await;
        let store = KeyStore::new(pool).await.unwrap();

        let result = store.validate_key("gw_doesnotexist").await.unwrap();
        assert!(result.is_none());
    }

    #[tokio::test]
    async fn test_list_keys() {
        let pool = test_pool().await;
        let store = KeyStore::new(pool).await.unwrap();

        store.create_key("key-1", None).await.unwrap();
        store.create_key("key-2", None).await.unwrap();

        let keys = store.list_keys().await.unwrap();
        assert_eq!(keys.len(), 2);
        assert_eq!(keys[0].label, "key-1");
        assert_eq!(keys[1].label, "key-2");
    }

    #[tokio::test]
    async fn test_get_key() {
        let pool = test_pool().await;
        let store = KeyStore::new(pool).await.unwrap();

        let created = store
            .create_key("my-key", Some("{\"env\":\"prod\"}"))
            .await
            .unwrap();
        let found = store.get_key(&created.id).await.unwrap();
        assert!(found.is_some());

        let key = found.unwrap();
        assert_eq!(key.label, "my-key");
        assert_eq!(key.metadata, Some("{\"env\":\"prod\"}".to_string()));
    }

    #[tokio::test]
    async fn test_revoke_key() {
        let pool = test_pool().await;
        let store = KeyStore::new(pool).await.unwrap();

        let created = store.create_key("to-revoke", None).await.unwrap();
        store.revoke_key(&created.id).await.unwrap();

        let found = store.get_key(&created.id).await.unwrap().unwrap();
        assert!(found.revoked_at.is_some());
    }

    #[tokio::test]
    async fn test_revoke_nonexistent_key() {
        let pool = test_pool().await;
        let store = KeyStore::new(pool).await.unwrap();

        let result = store.revoke_key("nonexistent").await;
        assert!(matches!(result, Err(KeyStoreError::NotFound(_))));
    }

    #[tokio::test]
    async fn test_revoke_already_revoked_key() {
        let pool = test_pool().await;
        let store = KeyStore::new(pool).await.unwrap();

        let created = store.create_key("double-revoke", None).await.unwrap();
        store.revoke_key(&created.id).await.unwrap();
        let result = store.revoke_key(&created.id).await;
        assert!(matches!(result, Err(KeyStoreError::AlreadyRevoked(_))));
    }

    #[tokio::test]
    async fn test_import_config_keys() {
        let pool = test_pool().await;
        let store = KeyStore::new(pool).await.unwrap();

        let config_keys = vec![
            "test-key-12345".to_string(),
            "another-key-67890".to_string(),
        ];

        let count = store.import_config_keys(&config_keys).await.unwrap();
        assert_eq!(count, 2);

        let result = store.validate_key("test-key-12345").await.unwrap();
        assert!(result.is_some());

        let result = store.validate_key("another-key-67890").await.unwrap();
        assert!(result.is_some());
    }

    #[tokio::test]
    async fn test_import_config_keys_skips_duplicates() {
        let pool = test_pool().await;
        let store = KeyStore::new(pool).await.unwrap();

        let config_keys = vec!["test-key-12345".to_string()];
        let count1 = store.import_config_keys(&config_keys).await.unwrap();
        assert_eq!(count1, 1);

        let count2 = store.import_config_keys(&config_keys).await.unwrap();
        assert_eq!(count2, 0);
    }

    #[tokio::test]
    async fn test_is_empty() {
        let pool = test_pool().await;
        let store = KeyStore::new(pool).await.unwrap();

        assert!(store.is_empty().await.unwrap());
        store.create_key("key", None).await.unwrap();
        assert!(!store.is_empty().await.unwrap());
    }

    /// 5.3: Subsequent startup with existing database keys does not re-import config keys.
    #[tokio::test]
    async fn test_import_config_keys_idempotent_across_restarts() {
        let pool = test_pool().await;

        // First startup: import config keys.
        {
            let store = KeyStore::new(pool.clone()).await.unwrap();
            let config_keys = vec![
                "startup-key-aaaa".to_string(),
                "startup-key-bbbb".to_string(),
            ];
            let count = store.import_config_keys(&config_keys).await.unwrap();
            assert_eq!(count, 2);
        }

        // Simulate restart: new KeyStore instance, same pool (same database).
        {
            let store = KeyStore::new(pool.clone()).await.unwrap();
            let config_keys = vec![
                "startup-key-aaaa".to_string(),
                "startup-key-bbbb".to_string(),
            ];
            let count = store.import_config_keys(&config_keys).await.unwrap();
            assert_eq!(
                count, 0,
                "re-import should be skipped on subsequent startup"
            );
        }

        // Verify the keys are still valid.
        {
            let store = KeyStore::new(pool).await.unwrap();
            assert!(
                store
                    .validate_key("startup-key-aaaa")
                    .await
                    .unwrap()
                    .is_some()
            );
            assert!(
                store
                    .validate_key("startup-key-bbbb")
                    .await
                    .unwrap()
                    .is_some()
            );
        }
    }

    // ===== Virtual key metadata (enterprise wave 2) =====

    mod virtual_key_tests {
        use super::*;

        fn sample_meta() -> KeyMetadata {
            KeyMetadata {
                team: Some("team-a".to_string()),
                budget: Some(BudgetLimits {
                    max_cost_micros: Some(1_000_000),
                    max_tokens: Some(50_000),
                    max_requests: Some(100),
                }),
                expires_at: None,
                tokens_per_minute: Some(500),
            }
        }

        #[tokio::test]
        async fn test_create_key_with_options_roundtrip() {
            let pool = test_pool().await;
            let store = KeyStore::new(pool).await.unwrap();

            let created = store
                .create_key_with_options("vk-team-a", &sample_meta())
                .await
                .unwrap();
            assert!(created.secret.is_some());

            let secret = created.secret.clone().unwrap();
            let info = store.validate_key_info(&secret).await.unwrap().unwrap();
            assert_eq!(info.id, created.id);
            assert_eq!(info.label, "vk-team-a");
            assert_eq!(info.metadata.team.as_deref(), Some("team-a"));
            assert_eq!(info.metadata.tokens_per_minute, Some(500));
            let budget = info.metadata.budget.as_ref().unwrap();
            assert_eq!(budget.max_cost_micros, Some(1_000_000));
            assert_eq!(budget.max_tokens, Some(50_000));
            assert_eq!(budget.max_requests, Some(100));

            // Legacy validate_key still works on the same key.
            let pair = store.validate_key(&secret).await.unwrap().unwrap();
            assert_eq!(pair, (created.id.clone(), "vk-team-a".to_string()));
        }

        #[tokio::test]
        async fn test_update_key_metadata() {
            let pool = test_pool().await;
            let store = KeyStore::new(pool).await.unwrap();

            let created = store
                .create_key_with_options("vk-updatable", &sample_meta())
                .await
                .unwrap();

            let updated = KeyMetadata {
                team: Some("team-b".to_string()),
                budget: None,
                expires_at: Some("2030-01-01T00:00:00Z".to_string()),
                tokens_per_minute: None,
            };
            store
                .update_key_metadata(&created.id, &updated)
                .await
                .unwrap();

            let meta = store.get_key_metadata(&created.id).await.unwrap().unwrap();
            assert_eq!(meta.team.as_deref(), Some("team-b"));
            assert!(meta.budget.is_none());
            assert!(meta.tokens_per_minute.is_none());
            assert_eq!(meta.expires_at.as_deref(), Some("2030-01-01T00:00:00Z"));
        }

        #[tokio::test]
        async fn test_update_key_metadata_nonexistent_errors() {
            let pool = test_pool().await;
            let store = KeyStore::new(pool).await.unwrap();
            let result = store.update_key_metadata("nope", &sample_meta()).await;
            assert!(matches!(result, Err(KeyStoreError::NotFound(_))));
        }

        #[tokio::test]
        async fn test_get_key_metadata_missing_key_is_none() {
            let pool = test_pool().await;
            let store = KeyStore::new(pool).await.unwrap();
            assert!(store.get_key_metadata("missing").await.unwrap().is_none());
        }

        #[tokio::test]
        async fn test_get_key_metadata_null_column_is_default() {
            let pool = test_pool().await;
            let store = KeyStore::new(pool).await.unwrap();
            let created = store.create_key("plain", None).await.unwrap();
            let meta = store.get_key_metadata(&created.id).await.unwrap().unwrap();
            assert!(meta.team.is_none());
            assert!(meta.budget.is_none());
            assert!(meta.expires_at.is_none());
            assert!(meta.tokens_per_minute.is_none());
        }

        #[tokio::test]
        async fn test_expired_key_validates_none() {
            let pool = test_pool().await;
            let store = KeyStore::new(pool).await.unwrap();

            let meta = KeyMetadata {
                expires_at: Some("2020-01-01T00:00:00Z".to_string()),
                ..Default::default()
            };
            let created = store
                .create_key_with_options("vk-expired", &meta)
                .await
                .unwrap();
            let secret = created.secret.unwrap();

            assert!(store.validate_key_info(&secret).await.unwrap().is_none());
            assert!(store.validate_key(&secret).await.unwrap().is_none());
        }

        #[tokio::test]
        async fn test_future_expiry_still_validates() {
            let pool = test_pool().await;
            let store = KeyStore::new(pool).await.unwrap();

            let meta = KeyMetadata {
                expires_at: Some("2030-01-01T00:00:00Z".to_string()),
                ..Default::default()
            };
            let created = store
                .create_key_with_options("vk-future", &meta)
                .await
                .unwrap();
            let secret = created.secret.unwrap();

            assert!(store.validate_key_info(&secret).await.unwrap().is_some());
            assert!(store.validate_key(&secret).await.unwrap().is_some());
        }

        #[tokio::test]
        async fn test_revoked_key_info_returns_none() {
            let pool = test_pool().await;
            let store = KeyStore::new(pool).await.unwrap();

            let created = store
                .create_key_with_options("vk-revoked", &sample_meta())
                .await
                .unwrap();
            let secret = created.secret.unwrap();

            store.revoke_key(&created.id).await.unwrap();
            assert!(store.validate_key_info(&secret).await.unwrap().is_none());
        }

        #[tokio::test]
        async fn test_corrupt_metadata_fails_closed() {
            let pool = test_pool().await;
            let store = KeyStore::new(pool).await.unwrap();

            let created = store
                .create_key("corrupt", Some("not-json{{"))
                .await
                .unwrap();
            let secret = created.secret.unwrap();

            assert!(store.validate_key_info(&secret).await.unwrap().is_none());
            assert!(store.validate_key(&secret).await.unwrap().is_none());
            assert!(store.get_key_metadata(&created.id).await.unwrap().is_none());
        }

        #[tokio::test]
        async fn test_legacy_metadata_json_still_validates() {
            // Unknown-field JSON (pre-wave-2 rows) parses as all-None metadata.
            let pool = test_pool().await;
            let store = KeyStore::new(pool).await.unwrap();
            let created = store
                .create_key("legacy", Some("{\"env\":\"prod\"}"))
                .await
                .unwrap();
            let secret = created.secret.unwrap();

            let info = store.validate_key_info(&secret).await.unwrap().unwrap();
            assert!(info.metadata.team.is_none());
            assert!(info.metadata.budget.is_none());
            assert!(store.validate_key(&secret).await.unwrap().is_some());
        }
    }
}
