//! MySQL storage backend implementation.

use gateway_config::schema::StorageConfig;
use sqlx::mysql::{MySqlConnectOptions, MySqlPoolOptions};

use super::backend::{StorageBackend, StorageError, StoragePool};

/// MySQL storage backend using sqlx.
#[derive(Debug)]
pub struct MysqlBackend {
    pool: StoragePool,
}

impl MysqlBackend {
    /// Create a new MySQL backend from configuration.
    pub async fn new(config: &StorageConfig) -> Result<Self, StorageError> {
        let database_url = config
            .database_url
            .as_ref()
            .ok_or_else(|| StorageError::ConfigError("database_url is required for mysql".into()))?;

        let options: MySqlConnectOptions = database_url
            .parse::<MySqlConnectOptions>()
            .map_err(|e: sqlx::Error| StorageError::ConnectionError(e.to_string()))?;

        let pool = MySqlPoolOptions::new()
            .max_connections(config.max_connections)
            .connect_with(options)
            .await
            .map_err(|e| StorageError::ConnectionError(e.to_string()))?;

        Ok(Self {
            pool: StoragePool::new_mysql(pool),
        })
    }
}

#[async_trait::async_trait]
impl StorageBackend for MysqlBackend {
    async fn run_migrations(&self) -> Result<(), StorageError> {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS schema_migrations (
                id INT AUTO_INCREMENT PRIMARY KEY,
                name VARCHAR(255) NOT NULL UNIQUE,
                applied_at DATETIME NOT NULL DEFAULT CURRENT_TIMESTAMP
            );
            "#,
        )
        .execute(self.pool.mysql())
        .await
        .map_err(|e| StorageError::MigrationError(e.to_string()))?;

        tracing::info!("MySQL migrations completed successfully");
        Ok(())
    }

    fn pool(&self) -> &StoragePool {
        &self.pool
    }

    async fn health_check(&self) -> Result<(), StorageError> {
        sqlx::query("SELECT 1")
            .execute(self.pool.mysql())
            .await
            .map_err(|e| StorageError::HealthCheckError(e.to_string()))?;
        Ok(())
    }
}
