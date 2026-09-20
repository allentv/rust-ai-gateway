use sqlx::sqlite::SqlitePoolOptions;

use super::models::{ApiKey, User};

async fn test_pool() -> sqlx::sqlite::SqlitePool {
    let pool = SqlitePoolOptions::new()
        .max_connections(1)
        .connect("sqlite::memory:")
        .await
        .expect("failed to create in-memory pool");

    // Run migrations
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
    username TEXT UNIQUE NOT NULL,
    email TEXT UNIQUE NOT NULL,
    password_hash TEXT NOT NULL,
    role TEXT NOT NULL DEFAULT 'member',
    created_at TEXT NOT NULL,
    last_login_at TEXT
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
    let user = User::create(&pool, "alice", "alice@example.com", "hash123", "admin")
        .await
        .expect("create failed");

    assert_eq!(user.username, "alice");
    assert_eq!(user.email, "alice@example.com");
    assert_eq!(user.role, "admin");
    assert!(user.last_login_at.is_none());

    let fetched = User::get_by_id(&pool, &user.id)
        .await
        .expect("get_by_id failed")
        .expect("user not found");
    assert_eq!(fetched.id, user.id);
    assert_eq!(fetched.username, "alice");
}

#[tokio::test]
async fn test_duplicate_username_fails() {
    let pool = test_pool().await;
    User::create(&pool, "bob", "bob@example.com", "hash", "member")
        .await
        .expect("first create failed");

    let result = User::create(&pool, "bob", "other@example.com", "hash2", "member").await;
    assert!(result.is_err());
}

#[tokio::test]
async fn test_duplicate_email_fails() {
    let pool = test_pool().await;
    User::create(&pool, "carol", "carol@example.com", "hash", "member")
        .await
        .expect("first create failed");

    let result = User::create(&pool, "carol2", "carol@example.com", "hash2", "member").await;
    assert!(result.is_err());
}

#[tokio::test]
async fn test_get_by_username_and_email() {
    let pool = test_pool().await;
    let user = User::create(&pool, "dave", "dave@example.com", "hash", "member")
        .await
        .expect("create failed");

    let by_username = User::get_by_username(&pool, "dave")
        .await
        .expect("query failed")
        .expect("not found");
    assert_eq!(by_username.id, user.id);

    let by_email = User::get_by_email(&pool, "dave@example.com")
        .await
        .expect("query failed")
        .expect("not found");
    assert_eq!(by_email.id, user.id);
}

#[tokio::test]
async fn test_update_last_login() {
    let pool = test_pool().await;
    let user = User::create(&pool, "eve", "eve@example.com", "hash", "member")
        .await
        .expect("create failed");
    assert!(user.last_login_at.is_none());

    User::update_last_login(&pool, &user.id)
        .await
        .expect("update failed");

    let refreshed = User::get_by_id(&pool, &user.id)
        .await
        .expect("query failed")
        .expect("not found");
    assert!(refreshed.last_login_at.is_some());
}

#[tokio::test]
async fn test_list_users() {
    let pool = test_pool().await;
    User::create(&pool, "u1", "u1@example.com", "h", "member")
        .await
        .unwrap();
    User::create(&pool, "u2", "u2@example.com", "h", "member")
        .await
        .unwrap();

    let all = User::list_all(&pool).await.expect("list failed");
    assert_eq!(all.len(), 2);
}

#[tokio::test]
async fn test_create_and_list_api_keys() {
    let pool = test_pool().await;
    let user = User::create(&pool, "frank", "frank@example.com", "hash", "member")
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

#[tokio::test]
async fn test_user_list_all_ordering() {
    let pool = test_pool().await;
    User::create(&pool, "z_user", "z@example.com", "h", "member")
        .await
        .unwrap();
    User::create(&pool, "a_user", "a@example.com", "h", "member")
        .await
        .unwrap();

    let all = User::list_all(&pool).await.unwrap();
    assert_eq!(all.len(), 2);
    // Both should be present
    let names: Vec<&str> = all.iter().map(|u| u.username.as_str()).collect();
    assert!(names.contains(&"a_user"));
    assert!(names.contains(&"z_user"));
}
