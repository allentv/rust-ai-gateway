//! Pluggable storage/persistence backend abstraction.
//!
//! Provides a [`StorageBackend`] trait that allows swapping storage implementations
//! (SQLite, PostgreSQL, MySQL) via configuration. The [`StorageFactory`] creates
//! backends from config.

pub mod audit;
pub mod backend;
pub mod factory;
pub mod models;
pub mod sqlite;

#[cfg(feature = "storage-postgres")]
pub mod postgres;

#[cfg(feature = "storage-mysql")]
pub mod mysql;

pub use audit::{AuditStore, logs_to_csv, logs_to_json};
pub use backend::{PoolKind, StorageBackend, StorageError, StoragePool};
pub use factory::StorageFactory;
pub use models::{ApiKey, AuditFilter, AuditLog, Invitation, User};

#[cfg(test)]
mod tests {
    use sqlx::sqlite::SqlitePoolOptions;

    use super::models::ApiKey;
    use crate::user_store::UserStore;

    async fn test_pool() -> sqlx::sqlite::SqlitePool {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("failed to create in-memory pool");

        sqlx::query(CREATE_USERS_SQL)
            .execute(&pool)
            .await
            .expect("failed to create users table");
        sqlx::query(CREATE_API_KEYS_SQL)
            .execute(&pool)
            .await
            .expect("failed to create api_keys table");
        pool
    }

    const CREATE_USERS_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS users (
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
    deactivated_at TEXT,
    department TEXT,
    job_title TEXT,
    sso_attributes TEXT
);
"#;

    const CREATE_API_KEYS_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS api_keys (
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
);
"#;

    #[tokio::test]
    async fn test_create_and_get_user() {
        let pool = test_pool().await;
        let user = UserStore::create_user(
            &pool,
            "alice@example.com",
            Some("hash123"),
            "Alice",
            "admin",
            "password",
        )
        .await
        .expect("create failed");

        assert_eq!(user.email, "alice@example.com");
        assert_eq!(user.display_name, "Alice");
        assert_eq!(user.role, "admin");
        assert!(user.sso_subject.is_none());

        let fetched = UserStore::get_user(&pool, &user.id)
            .await
            .expect("get_by_id failed")
            .expect("user not found");
        assert_eq!(fetched.id, user.id);
        assert_eq!(fetched.email, "alice@example.com");
    }

    #[tokio::test]
    async fn test_duplicate_email_fails() {
        let pool = test_pool().await;
        UserStore::create_user(
            &pool,
            "carol@example.com",
            Some("hash"),
            "Carol",
            "member",
            "password",
        )
        .await
        .expect("first create failed");

        let result = UserStore::create_user(
            &pool,
            "carol@example.com",
            Some("hash2"),
            "Carol2",
            "member",
            "password",
        )
        .await;
        assert!(result.is_err());
    }

    #[tokio::test]
    async fn test_get_by_email() {
        let pool = test_pool().await;
        let user = UserStore::create_user(
            &pool,
            "dave@example.com",
            Some("hash"),
            "Dave",
            "member",
            "password",
        )
        .await
        .expect("create failed");

        let by_email = UserStore::get_user_by_email(&pool, "dave@example.com")
            .await
            .expect("query failed")
            .expect("not found");
        assert_eq!(by_email.id, user.id);
    }

    #[tokio::test]
    async fn test_list_users() {
        let pool = test_pool().await;
        UserStore::create_user(
            &pool,
            "u1@example.com",
            Some("h"),
            "U1",
            "member",
            "password",
        )
        .await
        .unwrap();
        UserStore::create_user(
            &pool,
            "u2@example.com",
            Some("h"),
            "U2",
            "member",
            "password",
        )
        .await
        .unwrap();

        let all = UserStore::list_users(&pool).await.expect("list failed");
        assert_eq!(all.len(), 2);
    }

    #[tokio::test]
    async fn test_create_and_list_api_keys() {
        let pool = test_pool().await;
        let user = UserStore::create_user(
            &pool,
            "frank@example.com",
            Some("hash"),
            "Frank",
            "member",
            "password",
        )
        .await
        .expect("create failed");

        let key1 = ApiKey::create(&pool, Some(&user.id), "key-1", "abc123", "abc12345")
            .await
            .expect("create key1 failed");
        let _key2 = ApiKey::create(&pool, Some(&user.id), "key-2", "def456", "def45678")
            .await
            .expect("create key2 failed");

        assert_eq!(key1.name, "key-1");
        assert_eq!(key1.prefix, "abc12345");
        assert_eq!(key1.request_count, 0);
        assert_eq!(key1.revoked, 0);

        let all = ApiKey::list_all(&pool).await.expect("list failed");
        assert_eq!(all.len(), 2);
    }

    #[tokio::test]
    async fn test_get_api_key_by_hash() {
        let pool = test_pool().await;
        let key = ApiKey::create(&pool, None, "test-key", "uniquehash123", "uniqueha")
            .await
            .expect("create failed");

        let found = ApiKey::get_by_key_hash(&pool, "uniquehash123")
            .await
            .expect("query failed")
            .expect("not found");
        assert_eq!(found.id, key.id);

        let not_found = ApiKey::get_by_key_hash(&pool, "nonexistent")
            .await
            .expect("query failed");
        assert!(not_found.is_none());
    }

    #[tokio::test]
    async fn test_revoke_api_key() {
        let pool = test_pool().await;
        let key = ApiKey::create(&pool, None, "revoke-me", "hash1", "hash1000")
            .await
            .expect("create failed");
        assert_eq!(key.revoked, 0);

        ApiKey::revoke(&pool, &key.id).await.expect("revoke failed");

        let revoked = ApiKey::get_by_id(&pool, &key.id)
            .await
            .expect("query failed")
            .expect("not found");
        assert_eq!(revoked.revoked, 1);
    }

    #[tokio::test]
    async fn test_increment_usage() {
        let pool = test_pool().await;
        let key = ApiKey::create(&pool, None, "counter", "hash2", "hash2000")
            .await
            .expect("create failed");
        assert_eq!(key.request_count, 0);
        assert_eq!(key.token_count, 0);
        assert!(key.last_used_at.is_none());

        ApiKey::increment_usage(&pool, &key.id, 150)
            .await
            .expect("increment failed");
        ApiKey::increment_usage(&pool, &key.id, 200)
            .await
            .expect("increment failed");

        let updated = ApiKey::get_by_id(&pool, &key.id)
            .await
            .expect("query failed")
            .expect("not found");
        assert_eq!(updated.request_count, 2);
        assert_eq!(updated.token_count, 350);
        assert!(updated.last_used_at.is_some());
    }
}
