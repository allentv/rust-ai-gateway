//! Storage backend trait, error types, and pool wrapper.

use std::fmt;

/// Pluggable storage backend trait.
///
/// All methods are async and return `Result` with [`StorageError`].
/// Implementors must be `Send + Sync` for concurrent access from the
/// gateway's AppState.
#[async_trait::async_trait]
pub trait StorageBackend: Send + Sync + fmt::Debug {
    /// Run pending database migrations.
    async fn run_migrations(&self) -> Result<(), StorageError>;

    /// Return the connection pool as a trait object.
    fn pool(&self) -> &StoragePool;

    /// Check if the database is reachable.
    async fn health_check(&self) -> Result<(), StorageError>;
}

/// Wrapper around a database connection pool.
///
/// Holds a `sqlx::sqlite::SqlitePool` for SQLite. Future backends will
/// extend this enum with additional variants.
#[derive(Clone)]
pub struct StoragePool {
    inner: StoragePoolInner,
}

#[derive(Clone)]
enum StoragePoolInner {
    Sqlite(sqlx::sqlite::SqlitePool),
    #[cfg(feature = "storage-postgres")]
    Postgres(sqlx::postgres::PgPool),
    #[cfg(feature = "storage-mysql")]
    Mysql(sqlx::mysql::MySqlPool),
}

impl StoragePool {
    /// Create a new pool wrapper from a SqlitePool.
    pub fn new_sqlite(pool: sqlx::sqlite::SqlitePool) -> Self {
        Self {
            inner: StoragePoolInner::Sqlite(pool),
        }
    }

    /// Create a new pool wrapper from a PgPool.
    #[cfg(feature = "storage-postgres")]
    pub fn new_postgres(pool: sqlx::postgres::PgPool) -> Self {
        Self {
            inner: StoragePoolInner::Postgres(pool),
        }
    }

    /// Create a new pool wrapper from a MySqlPool.
    #[cfg(feature = "storage-mysql")]
    pub fn new_mysql(pool: sqlx::mysql::MySqlPool) -> Self {
        Self {
            inner: StoragePoolInner::Mysql(pool),
        }
    }

    /// Get a reference to the underlying SQLite pool.
    ///
    /// # Panics
    /// Panics if the pool is not SQLite.
    pub fn sqlite(&self) -> &sqlx::sqlite::SqlitePool {
        match &self.inner {
            StoragePoolInner::Sqlite(p) => p,
            #[cfg(feature = "storage-postgres")]
            StoragePoolInner::Postgres(_) => panic!("pool is not SQLite"),
            #[cfg(feature = "storage-mysql")]
            StoragePoolInner::Mysql(_) => panic!("pool is not SQLite"),
        }
    }

    /// Get a reference to the underlying PostgreSQL pool.
    ///
    /// # Panics
    /// Panics if the pool is not PostgreSQL.
    #[cfg(feature = "storage-postgres")]
    pub fn postgres(&self) -> &sqlx::postgres::PgPool {
        match &self.inner {
            StoragePoolInner::Postgres(p) => p,
            _ => panic!("pool is not PostgreSQL"),
        }
    }

    /// Get a reference to the underlying MySQL pool.
    ///
    /// # Panics
    /// Panics if the pool is not MySQL.
    #[cfg(feature = "storage-mysql")]
    pub fn mysql(&self) -> &sqlx::mysql::MySqlPool {
        match &self.inner {
            StoragePoolInner::Mysql(p) => p,
            _ => panic!("pool is not MySQL"),
        }
    }

    /// Get a reference to the underlying SQLite pool (alias for ergonomic access).
    pub fn as_pool(&self) -> &sqlx::sqlite::SqlitePool {
        self.sqlite()
    }

    /// Which concrete backend this pool wraps.
    pub fn kind(&self) -> PoolKind {
        match &self.inner {
            StoragePoolInner::Sqlite(_) => PoolKind::Sqlite,
            #[cfg(feature = "storage-postgres")]
            StoragePoolInner::Postgres(_) => PoolKind::Postgres,
            #[cfg(feature = "storage-mysql")]
            StoragePoolInner::Mysql(_) => PoolKind::Mysql,
        }
    }
}

/// Discriminant for the concrete backend behind a [`StoragePool`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoolKind {
    Sqlite,
    #[cfg(feature = "storage-postgres")]
    Postgres,
    #[cfg(feature = "storage-mysql")]
    Mysql,
}

impl fmt::Debug for StoragePool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StoragePool").finish_non_exhaustive()
    }
}

/// Errors that can occur during storage operations.
#[derive(Debug, thiserror::Error)]
pub enum StorageError {
    /// The requested backend is not supported or not compiled in.
    #[error("unsupported storage backend: {0}")]
    UnsupportedBackend(String),

    /// Database connection failed.
    #[error("database connection error: {0}")]
    ConnectionError(String),

    /// Migration failed.
    #[error("migration error: {0}")]
    MigrationError(String),

    /// Query execution failed.
    #[error("query error: {0}")]
    QueryError(String),

    /// Configuration error.
    #[error("storage configuration error: {0}")]
    ConfigError(String),

    /// Database is unreachable.
    #[error("database health check failed: {0}")]
    HealthCheckError(String),

    /// Serialization/deserialization failed (e.g. JSON/CSV export).
    #[error("serialization error: {0}")]
    Serialization(String),
}
