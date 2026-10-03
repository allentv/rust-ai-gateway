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
        let pool = self.pool.postgres();

        // Migration tracking table
        sqlx::query(
            r#"
            CREATE TABLE IF NOT EXISTS schema_migrations (
                id SERIAL PRIMARY KEY,
                name TEXT NOT NULL UNIQUE,
                applied_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
            );
            "#,
        )
        .execute(pool)
        .await
        .map_err(|e| StorageError::MigrationError(e.to_string()))?;

        // Check which migrations have been applied
        let applied: Vec<String> = sqlx::query_scalar("SELECT name FROM schema_migrations ORDER BY id")
            .fetch_all(pool)
            .await
            .map_err(|e| StorageError::MigrationError(e.to_string()))?;

        // Audit logs only — the pre-existing domain tables (users, api_keys, …)
        // remain a known PostgreSQL gap and are intentionally not backfilled here.
        let migrations: Vec<(&str, &str)> = vec![(
            "20261003000001_enterprise_audit_logs",
            r#"
            CREATE TABLE IF NOT EXISTS audit_logs (
                id TEXT PRIMARY KEY,
                request_id TEXT NOT NULL,
                timestamp TIMESTAMPTZ NOT NULL,
                user_id TEXT,
                api_key_id TEXT,
                provider TEXT,
                model TEXT,
                input_tokens BIGINT,
                output_tokens BIGINT,
                total_tokens BIGINT,
                cost_micros BIGINT,
                latency_ms BIGINT,
                status_code BIGINT,
                error TEXT,
                created_at TIMESTAMPTZ NOT NULL
            );
            "#,
        )];

        for (name, sql) in migrations {
            if applied.contains(&name.to_string()) {
                continue;
            }
            sqlx::raw_sql(sql)
                .execute(pool)
                .await
                .map_err(|e| StorageError::MigrationError(format!("Migration {name} failed: {e}")))?;
            sqlx::query("INSERT INTO schema_migrations (name) VALUES ($1)")
                .bind(name)
                .execute(pool)
                .await
                .map_err(|e| StorageError::MigrationError(format!("Failed to record migration {name}: {e}")))?;
            tracing::info!("Applied migration: {}", name);
        }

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

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs migrations against a live PostgreSQL database. Ignored in CI;
    /// set `DATABASE_URL` to a reachable Postgres to exercise it.
    #[tokio::test]
    #[ignore = "requires live database"]
    async fn runs_migrations_against_live_postgres() {
        let Ok(url) = std::env::var("DATABASE_URL") else {
            eprintln!("skipping: DATABASE_URL not set");
            return;
        };
        let config = StorageConfig {
            backend: "postgres".into(),
            database_url: Some(url),
            database_path: String::new(),
            max_connections: 1,
        };
        let backend = PostgresBackend::new(&config).await.expect("connect");
        backend.run_migrations().await.expect("migrations");

        // audit_logs is present and queryable.
        let count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM audit_logs")
            .fetch_one(backend.pool.postgres())
            .await
            .expect("count");
        assert!(count >= 0);
    }
}
