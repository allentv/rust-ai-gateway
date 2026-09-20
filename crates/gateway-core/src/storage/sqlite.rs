//! SQLite storage backend implementation.

use gateway_config::schema::StorageConfig;
use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};

use super::backend::{StorageBackend, StorageError, StoragePool};

/// SQLite storage backend using sqlx.
#[derive(Debug)]
pub struct SqliteBackend {
    pool: StoragePool,
}

impl SqliteBackend {
    /// Create a new SQLite backend from configuration.
    pub async fn new(config: &StorageConfig) -> Result<Self, StorageError> {
        let database_path = &config.database_path;

        let options = SqliteConnectOptions::new()
            .filename(database_path)
            .create_if_missing(true)
            .journal_mode(sqlx::sqlite::SqliteJournalMode::Wal)
            .busy_timeout(std::time::Duration::from_secs(5))
            .foreign_keys(true);

        let pool = SqlitePoolOptions::new()
            .max_connections(config.max_connections)
            .connect_with(options)
            .await
            .map_err(|e| StorageError::ConnectionError(e.to_string()))?;

        Ok(Self {
            pool: StoragePool::new_sqlite(pool),
        })
    }
}

#[async_trait::async_trait]
impl StorageBackend for SqliteBackend {
    async fn run_migrations(&self) -> Result<(), StorageError> {
        // Run embedded migrations. For now, we run the basic schema.
        // In a full implementation, this would discover and apply pending migrations
        // from the migrations directory.
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS schema_migrations (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL UNIQUE,
                applied_at TEXT NOT NULL DEFAULT (datetime('now'))
            );
            "#,
        )
        .execute(self.pool.sqlite())
        .await
        .map_err(|e| StorageError::MigrationError(e.to_string()))?;

        tracing::info!("SQLite migrations completed successfully");
        Ok(())
    }

    fn pool(&self) -> &StoragePool {
        &self.pool
    }

    async fn health_check(&self) -> Result<(), StorageError> {
        sqlx::query("SELECT 1")
            .execute(self.pool.sqlite())
            .await
            .map_err(|e| StorageError::HealthCheckError(e.to_string()))?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn creates_in_memory_sqlite() {
        let config = StorageConfig {
            backend: "sqlite".into(),
            database_url: None,
            database_path: ":memory:".to_string(),
            max_connections: 1,
        };
        let backend = SqliteBackend::new(&config).await.unwrap();
        backend.health_check().await.unwrap();
    }

    #[tokio::test]
    async fn runs_migrations() {
        let config = StorageConfig {
            backend: "sqlite".into(),
            database_url: None,
            database_path: ":memory:".to_string(),
            max_connections: 1,
        };
        let backend = SqliteBackend::new(&config).await.unwrap();
        backend.run_migrations().await.unwrap();

        // Verify migrations table was created
        let result = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM schema_migrations")
            .fetch_one(backend.pool.sqlite())
            .await
            .unwrap();
        assert_eq!(result, 0);
    }
}
