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
use tracing::info;

/// Row type for api_keys SELECT queries (id, label, key_prefix, created_at, revoked_at, metadata).
type ApiKeyRow = (
    String,
    String,
    String,
    String,
    Option<String>,
    Option<String>,
);

/// Row type for validate_key query (id, label, revoked_at).
type ValidateKeyRow = (String, String, Option<String>);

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

    /// Validate a plaintext API key by hashing and looking up the hash.
    ///
    /// Returns `None` for revoked or missing keys. Returns `Some((id, label))`
    /// for valid keys.
    pub async fn validate_key(&self, key: &str) -> Result<Option<(String, String)>, KeyStoreError> {
        let hash = self.hash_key(key);

        let row: Option<ValidateKeyRow> =
            sqlx::query_as("SELECT id, label, revoked_at FROM key_store WHERE key_hash = ?1")
                .bind(&hash)
                .fetch_optional(&self.pool)
                .await?;

        match row {
            Some((_id, _label, Some(_revoked_at))) => {
                // Key exists but is revoked
                Ok(None)
            }
            Some((id, label, None)) => Ok(Some((id, label))),
            None => Ok(None),
        }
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
mod tests;
