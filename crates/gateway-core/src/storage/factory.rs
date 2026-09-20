//! Factory for creating storage backends from configuration.

use std::sync::Arc;

use gateway_config::schema::StorageConfig;

use super::backend::{StorageBackend, StorageError};

/// Creates [`StorageBackend`] instances from [`StorageConfig`].
///
/// Supported backend types:
/// - `"sqlite"` — embedded SQLite database (always available with `storage` feature)
/// - `"postgres"` — PostgreSQL (requires `storage-postgres` feature)
/// - `"mysql"` — MySQL (requires `storage-mysql` feature)
///
/// Unknown backend types return [`StorageError::UnsupportedBackend`].
pub struct StorageFactory;

impl StorageFactory {
    /// Build a storage backend from the given configuration.
    pub async fn create(config: &StorageConfig) -> Result<Arc<dyn StorageBackend>, StorageError> {
        match config.backend.as_str() {
            "sqlite" => {
                let backend = super::sqlite::SqliteBackend::new(config).await?;
                Ok(Arc::new(backend))
            }

            #[cfg(feature = "storage-postgres")]
            "postgres" => {
                let backend = super::postgres::PostgresBackend::new(config).await?;
                Ok(Arc::new(backend))
            }

            #[cfg(not(feature = "storage-postgres"))]
            "postgres" => Err(StorageError::UnsupportedBackend(
                "backend 'postgres' requires the 'storage-postgres' feature to be enabled".to_string(),
            )),

            #[cfg(feature = "storage-mysql")]
            "mysql" => {
                let backend = super::mysql::MysqlBackend::new(config).await?;
                Ok(Arc::new(backend))
            }

            #[cfg(not(feature = "storage-mysql"))]
            "mysql" => Err(StorageError::UnsupportedBackend(
                "backend 'mysql' requires the 'storage-mysql' feature to be enabled".to_string(),
            )),

            other => Err(StorageError::UnsupportedBackend(other.to_string())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn creates_sqlite_backend() {
        let config = StorageConfig {
            backend: "sqlite".into(),
            database_url: None,
            database_path: ":memory:".to_string(),
            max_connections: 1,
        };
        let backend = StorageFactory::create(&config).await.unwrap();
        // Verify the backend can health check
        backend.health_check().await.unwrap();
    }

    #[tokio::test]
    async fn unsupported_backend_returns_error() {
        let config = StorageConfig {
            backend: "memcached".into(),
            database_url: None,
            database_path: "test.db".to_string(),
            max_connections: 5,
        };
        assert!(matches!(
            StorageFactory::create(&config).await.unwrap_err(),
            StorageError::UnsupportedBackend(_)
        ));
    }
}
