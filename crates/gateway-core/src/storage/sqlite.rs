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
        let pool = self.pool.sqlite();

        // Migration tracking table
        sqlx::query(
            "CREATE TABLE IF NOT EXISTS schema_migrations (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                name TEXT NOT NULL UNIQUE,
                applied_at TEXT NOT NULL DEFAULT (datetime('now'))
            );",
        )
        .execute(pool)
        .await
        .map_err(|e| StorageError::MigrationError(e.to_string()))?;

        // Check which migrations have been applied
        let applied: Vec<String> = sqlx::query_scalar("SELECT name FROM schema_migrations ORDER BY id")
            .fetch_all(pool)
            .await
            .map_err(|e| StorageError::MigrationError(e.to_string()))?;

        // Define migrations in order
        let migrations: Vec<(&str, &str)> = vec![
            (
                "20240101000001_create_users",
                "CREATE TABLE IF NOT EXISTS users (
                    id TEXT PRIMARY KEY,
                    email TEXT NOT NULL UNIQUE,
                    password_hash TEXT,
                    display_name TEXT NOT NULL,
                    role TEXT NOT NULL DEFAULT 'member',
                    auth_method TEXT NOT NULL,
                    sso_subject TEXT,
                    sso_idp TEXT,
                    team_ids TEXT NOT NULL DEFAULT '[]',
                    created_at TEXT NOT NULL,
                    updated_at TEXT NOT NULL,
                    deactivated_at TEXT
                );",
            ),
            (
                "20240101000002_create_api_keys",
                "CREATE TABLE IF NOT EXISTS api_keys (
                    id TEXT PRIMARY KEY,
                    user_id TEXT,
                    name TEXT NOT NULL,
                    key_hash TEXT NOT NULL,
                    prefix TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    last_used_at TEXT,
                    request_count INTEGER DEFAULT 0,
                    token_count INTEGER DEFAULT 0,
                    revoked INTEGER DEFAULT 0,
                    FOREIGN KEY (user_id) REFERENCES users(id)
                );",
            ),
            (
                "20240101000003_create_invitations",
                "CREATE TABLE IF NOT EXISTS invitations (
                    id TEXT PRIMARY KEY,
                    email TEXT NOT NULL,
                    role TEXT NOT NULL,
                    team_ids TEXT NOT NULL DEFAULT '[]',
                    token_hash TEXT NOT NULL,
                    expires_at TEXT NOT NULL,
                    accepted_at TEXT,
                    created_at TEXT NOT NULL
                );",
            ),
            (
                "20240923000001_api_key_management_key_store",
                "CREATE TABLE IF NOT EXISTS key_store (
                    id TEXT PRIMARY KEY,
                    label TEXT UNIQUE NOT NULL,
                    key_hash TEXT NOT NULL,
                    key_prefix TEXT NOT NULL,
                    created_at TEXT NOT NULL,
                    revoked_at TEXT,
                    metadata TEXT
                );",
            ),
            (
                "20240923000002_api_key_management_meta",
                "CREATE TABLE IF NOT EXISTS meta (
                    key TEXT PRIMARY KEY,
                    value TEXT NOT NULL
                );",
            ),
            (
                "20261003000001_enterprise_audit_logs",
                "CREATE TABLE IF NOT EXISTS audit_logs (
                    id TEXT PRIMARY KEY,
                    request_id TEXT NOT NULL,
                    timestamp TEXT NOT NULL,
                    user_id TEXT,
                    api_key_id TEXT,
                    provider TEXT,
                    model TEXT,
                    input_tokens INTEGER,
                    output_tokens INTEGER,
                    total_tokens INTEGER,
                    cost_micros INTEGER,
                    latency_ms INTEGER,
                    status_code INTEGER,
                    error TEXT,
                    created_at TEXT NOT NULL
                );",
            ),
            (
                "20261003000002_enterprise_user_sso_attributes",
                "ALTER TABLE users ADD COLUMN department TEXT;
                 ALTER TABLE users ADD COLUMN job_title TEXT;
                 ALTER TABLE users ADD COLUMN sso_attributes TEXT;",
            ),
        ];

        for (name, sql) in migrations {
            if applied.contains(&name.to_string()) {
                continue;
            }
            // `raw_sql` (not `query`) so a single migration entry may contain
            // multiple statements (e.g. the SSO-attributes ALTER batch).
            sqlx::raw_sql(sql)
                .execute(pool)
                .await
                .map_err(|e| StorageError::MigrationError(format!("Migration {name} failed: {e}")))?;
            sqlx::query("INSERT INTO schema_migrations (name) VALUES (?1)")
                .bind(name)
                .execute(pool)
                .await
                .map_err(|e| StorageError::MigrationError(format!("Failed to record migration {name}: {e}")))?;
            tracing::info!("Applied migration: {}", name);
        }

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
    use sqlx::Row;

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

        // Verify migrations table was created and migrations were applied
        let result = sqlx::query_scalar::<_, i64>("SELECT COUNT(*) FROM schema_migrations")
            .fetch_one(backend.pool.sqlite())
            .await
            .unwrap();
        // users + api_keys + invitations + key_store + meta + audit_logs + user_sso_attributes
        assert_eq!(result, 7);
    }

    #[tokio::test]
    async fn enterprise_migrations_create_audit_table_and_sso_columns() {
        let config = StorageConfig {
            backend: "sqlite".into(),
            database_url: None,
            database_path: ":memory:".to_string(),
            max_connections: 1,
        };
        let backend = SqliteBackend::new(&config).await.unwrap();
        backend.run_migrations().await.unwrap();
        let pool = backend.pool().sqlite();

        // audit_logs table exists and accepts a row.
        let inserted =
            sqlx::query("INSERT INTO audit_logs (id, request_id, timestamp, created_at) VALUES (?1, ?2, ?3, ?4)")
                .bind("id1")
                .bind("req1")
                .bind("2026-10-01T00:00:00Z")
                .bind("2026-10-01T00:00:00Z")
                .execute(pool)
                .await
                .unwrap();
        assert_eq!(inserted.rows_affected(), 1);

        // users gained the three SSO-attribute columns.
        let names: Vec<String> = sqlx::query("PRAGMA table_info(users)")
            .fetch_all(pool)
            .await
            .unwrap()
            .iter()
            .map(|r| r.try_get::<String, _>("name").unwrap())
            .collect();
        assert!(names.contains(&"department".to_string()));
        assert!(names.contains(&"job_title".to_string()));
        assert!(names.contains(&"sso_attributes".to_string()));
    }
}
