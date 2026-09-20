//! PostgreSQL storage backend implementation.

use gateway_config::schema::StorageConfig;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};

use super::backend::{StorageBackend, StorageError, StoragePool};

/// PostgreSQL storage backend using sqlx.
#[derive(Debug)]
pub struct PostgresBackend {
    pool: StoragePool,
}

impl PostgresBackend {
    /// Create a new PostgreSQL backend from configuration.
    pub async fn new(config: &StorageConfig) -> Result<Self, StorageError> {
        let database_url = config
            .database_url
            .as_ref()
            .ok_or_else(|| StorageError::ConfigError("database_url is required for postgres".into()))?;

        let options: PgConnectOptions = database_url
            .parse::<PgConnectOptions>()
            .map_err(|e: sqlx::Error| StorageError::ConnectionError(e.to_string()))?;

        let pool = PgPoolOptions::new()
            .max_connections(config.max_connections)
            .connect_with(options)
            .await
            .map_err(|e| StorageError::ConnectionError(e.to_string()))?;

        Ok(Self {
            pool: StoragePool::new_postgres(pool),
        })
    }
}

#[async_trait::async_trait]
impl StorageBackend for PostgresBackend {
    async fn run_migrations(&self) -> Result<(), StorageError> {
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS schema_migrations (
                id SERIAL PRIMARY KEY,
                name TEXT NOT NULL UNIQUE,
                applied_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
            );
            "#,
        )
        .execute(self.pool.postgres())
        .await
        .map_err(|e| StorageError::MigrationError(e.to_string()))?;

        tracing::info!("PostgreSQL migrations completed successfully");
        Ok(())
    }

    fn pool(&self) -> &StoragePool {
        &self.pool
    }

    async fn health_check(&self) -> Result<(), StorageError> {
        sqlx::query("SELECT 1")
            .execute(self.pool.postgres())
            .await
            .map_err(|e| StorageError::HealthCheckError(e.to_string()))?;
        Ok(())
    }
}
