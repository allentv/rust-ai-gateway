use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use sha2::{Digest, Sha256};
use tracing::{info, warn};

use crate::error::GatewayError;

/// Information about a validated API key.
#[derive(Debug, Clone)]
pub struct ValidatedKeyInfo {
    /// Whether the key came from the config file or from the database.
    pub source: KeySource,
    /// The first 8 characters of the plaintext key (for display/logging).
    pub prefix: String,
    /// The database row ID, if the key is dynamic.
    pub id: Option<String>,
    /// The owning user's ID, if the key is dynamic.
    pub user_id: Option<String>,
}

/// Indicates whether a key was loaded from the static config or from SQLite.
#[derive(Debug, Clone, PartialEq)]
pub enum KeySource {
    Config,
    Dynamic,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
struct DynamicKeyEntry {
    id: String,
    user_id: Option<String>,
    prefix: String,
    name: String,
}

/// Central authentication manager that validates API keys against both
/// static configuration and the dynamic `api_keys` table in SQLite.
pub struct AuthManager {
    /// SHA-256 hash -> prefix for keys loaded from the config file.
    config_keys: HashMap<String, String>,
    /// SHA-256 hash -> entry for keys loaded from the database.
    dynamic_keys: RwLock<HashMap<String, DynamicKeyEntry>>,
    /// Whether an API key is required to access the gateway.
    auth_required: bool,
}

impl AuthManager {
    /// Create a new `AuthManager` from the static config keys.
    ///
    /// Each plaintext key is hashed with SHA-256. The prefix is the first 8
    /// characters of the plaintext key.
    pub fn new(config_keys: Vec<String>, auth_required: bool) -> Self {
        let mut hashed = HashMap::new();
        for key in config_keys {
            let hash = hash_key(&key);
            let prefix = if key.len() >= 8 {
                key[..8].to_string()
            } else {
                key.clone()
            };
            hashed.insert(hash, prefix);
        }

        Self {
            config_keys: hashed,
            dynamic_keys: RwLock::new(HashMap::new()),
            auth_required,
        }
    }

    /// Load all non-revoked API keys from the `api_keys` table and populate
    /// the dynamic key cache.
    pub async fn load_dynamic_keys(&self, pool: &sqlx::sqlite::SqlitePool) -> Result<(), crate::storage::StorageError> {
        let rows: Vec<(String, Option<String>, String, String, String)> =
            sqlx::query_as("SELECT id, user_id, name, key_hash, prefix FROM api_keys WHERE revoked = 0")
                .fetch_all(pool)
                .await
                .map_err(|e| crate::storage::StorageError::QueryError(e.to_string()))?;

        let mut keys = self.dynamic_keys.write().unwrap();
        let mut new_keys = HashMap::new();

        for (id, user_id, name, key_hash, prefix) in rows {
            new_keys.insert(
                key_hash,
                DynamicKeyEntry {
                    id,
                    user_id,
                    prefix,
                    name,
                },
            );
        }

        let count = new_keys.len();
        *keys = new_keys;
        info!(count, "loaded dynamic API keys from database");

        Ok(())
    }

    /// Spawn a background task that refreshes the dynamic key cache every 30 seconds.
    pub async fn start_refresh_task(self: Arc<Self>, pool: sqlx::sqlite::SqlitePool) {
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(30));
            loop {
                interval.tick().await;
                if let Err(e) = self.load_dynamic_keys(&pool).await {
                    warn!(error = %e, "failed to refresh dynamic API keys");
                }
            }
        });
    }

    /// Returns whether authentication is required.
    pub fn auth_required(&self) -> bool {
        self.auth_required
    }

    /// Validate an API key from the `Authorization` header.
    ///
    /// Expects the header value to be `Bearer <key>`. Returns `Ok(None)` if
    /// no key was provided and auth is not required. Returns `Ok(Some(info))`
    /// on success, or `Err` if the key is invalid or missing when required.
    pub fn validate_api_key(&self, auth_header: Option<&str>) -> Result<Option<ValidatedKeyInfo>, GatewayError> {
        let header = match auth_header {
            Some(h) => h,
            None => {
                if self.auth_required {
                    return Err(GatewayError::Authentication(
                        "missing Authorization header".to_string(),
                    ));
                }
                return Ok(None);
            }
        };

        let key = header.strip_prefix("Bearer ").ok_or_else(|| {
            GatewayError::Authentication("invalid Authorization header format, expected 'Bearer <key>'".to_string())
        })?;

        if key.is_empty() {
            return Err(GatewayError::Authentication(
                "empty Bearer token".to_string(),
            ));
        }

        let hash = hash_key(key);

        // Check static config keys first.
        if let Some(prefix) = self.config_keys.get(&hash) {
            return Ok(Some(ValidatedKeyInfo {
                source: KeySource::Config,
                prefix: prefix.clone(),
                id: None,
                user_id: None,
            }));
        }

        // Check dynamic keys from the database.
        {
            let keys = self.dynamic_keys.read().unwrap();
            if let Some(entry) = keys.get(&hash) {
                return Ok(Some(ValidatedKeyInfo {
                    source: KeySource::Dynamic,
                    prefix: entry.prefix.clone(),
                    id: Some(entry.id.clone()),
                    user_id: entry.user_id.clone(),
                }));
            }
        }

        if self.auth_required {
            Err(GatewayError::Authentication("invalid API key".to_string()))
        } else {
            Ok(None)
        }
    }
}

/// Hash an API key using SHA-256 and return the hex-encoded digest.
pub fn hash_key(key: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(key.as_bytes());
    hex::encode(hasher.finalize())
}
