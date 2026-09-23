use crate::key_store::{KeyStore, KeyStoreError};
use sqlx::sqlite::SqlitePool;

async fn test_pool() -> SqlitePool {
    let pool = SqlitePool::connect(":memory:").await.unwrap();
    // Run migrations manually
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS key_store (
            id TEXT PRIMARY KEY,
            label TEXT UNIQUE NOT NULL,
            key_hash TEXT NOT NULL,
            key_prefix TEXT NOT NULL,
            created_at TEXT NOT NULL,
            revoked_at TEXT,
            metadata TEXT
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    sqlx::query(
        "CREATE TABLE IF NOT EXISTS meta (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        )",
    )
    .execute(&pool)
    .await
    .unwrap();
    pool
}

#[tokio::test]
async fn test_new_creates_salt() {
    let pool = test_pool().await;
    let _store = KeyStore::new(pool.clone()).await.unwrap();

    // Salt should exist in meta table
    let row: (String,) = sqlx::query_as("SELECT value FROM meta WHERE key = 'instance_salt'")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert!(!row.0.is_empty());
}

#[tokio::test]
async fn test_new_reuses_existing_salt() {
    let pool = test_pool().await;
    let store1 = KeyStore::new(pool.clone()).await.unwrap();
    let salt1 = store1.salt.clone();

    // Create another store with the same pool — should reuse the salt
    let store2 = KeyStore::new(pool.clone()).await.unwrap();
    assert_eq!(salt1, store2.salt);
}

#[tokio::test]
async fn test_hash_key_deterministic() {
    let pool = test_pool().await;
    let store = KeyStore::new(pool).await.unwrap();

    let hash1 = store.hash_key("test-key");
    let hash2 = store.hash_key("test-key");
    assert_eq!(hash1, hash2);
    assert_eq!(hash1.len(), 64); // SHA-256 hex
}

#[tokio::test]
async fn test_hash_key_differs_with_different_salt() {
    let pool1 = test_pool().await;
    let pool2 = test_pool().await;
    let store1 = KeyStore::new(pool1).await.unwrap();
    let store2 = KeyStore::new(pool2).await.unwrap();

    // Different instances have different salts
    assert_ne!(store1.salt, store2.salt);
    // Same key, different hashes
    assert_ne!(store1.hash_key("test"), store2.hash_key("test"));
}

#[tokio::test]
async fn test_create_and_validate_key() {
    let pool = test_pool().await;
    let store = KeyStore::new(pool).await.unwrap();

    let api_key = store.create_key("test-key", None).await.unwrap();
    assert!(api_key.secret.is_some());
    assert!(api_key.key_prefix.starts_with("gw_"));

    let secret = api_key.secret.unwrap();
    let result = store.validate_key(&secret).await.unwrap();
    assert!(result.is_some());

    let (id, label) = result.unwrap();
    assert_eq!(id, api_key.id);
    assert_eq!(label, "test-key");
}

#[tokio::test]
async fn test_validate_revoked_key_returns_none() {
    let pool = test_pool().await;
    let store = KeyStore::new(pool).await.unwrap();

    let api_key = store.create_key("revoked-key", None).await.unwrap();
    let secret = api_key.secret.unwrap();

    // Revoke the key
    store.revoke_key(&api_key.id).await.unwrap();

    // Validation should return None
    let result = store.validate_key(&secret).await.unwrap();
    assert!(result.is_none());
}

#[tokio::test]
async fn test_validate_invalid_key_returns_none() {
    let pool = test_pool().await;
    let store = KeyStore::new(pool).await.unwrap();

    let result = store.validate_key("gw_doesnotexist").await.unwrap();
    assert!(result.is_none());
}

#[tokio::test]
async fn test_list_keys() {
    let pool = test_pool().await;
    let store = KeyStore::new(pool).await.unwrap();

    store.create_key("key-1", None).await.unwrap();
    store.create_key("key-2", None).await.unwrap();

    let keys = store.list_keys().await.unwrap();
    assert_eq!(keys.len(), 2);
    assert_eq!(keys[0].label, "key-1");
    assert_eq!(keys[1].label, "key-2");
}

#[tokio::test]
async fn test_get_key() {
    let pool = test_pool().await;
    let store = KeyStore::new(pool).await.unwrap();

    let created = store
        .create_key("my-key", Some("{\"env\":\"prod\"}"))
        .await
        .unwrap();
    let found = store.get_key(&created.id).await.unwrap();
    assert!(found.is_some());

    let key = found.unwrap();
    assert_eq!(key.label, "my-key");
    assert_eq!(key.metadata, Some("{\"env\":\"prod\"}".to_string()));
}

#[tokio::test]
async fn test_revoke_key() {
    let pool = test_pool().await;
    let store = KeyStore::new(pool).await.unwrap();

    let created = store.create_key("to-revoke", None).await.unwrap();
    store.revoke_key(&created.id).await.unwrap();

    let found = store.get_key(&created.id).await.unwrap().unwrap();
    assert!(found.revoked_at.is_some());
}

#[tokio::test]
async fn test_revoke_nonexistent_key() {
    let pool = test_pool().await;
    let store = KeyStore::new(pool).await.unwrap();

    let result = store.revoke_key("nonexistent").await;
    assert!(matches!(result, Err(KeyStoreError::NotFound(_))));
}

#[tokio::test]
async fn test_revoke_already_revoked_key() {
    let pool = test_pool().await;
    let store = KeyStore::new(pool).await.unwrap();

    let created = store.create_key("double-revoke", None).await.unwrap();
    store.revoke_key(&created.id).await.unwrap();
    let result = store.revoke_key(&created.id).await;
    assert!(matches!(result, Err(KeyStoreError::AlreadyRevoked(_))));
}

#[tokio::test]
async fn test_import_config_keys() {
    let pool = test_pool().await;
    let store = KeyStore::new(pool).await.unwrap();

    let config_keys = vec![
        "test-key-12345".to_string(),
        "another-key-67890".to_string(),
    ];

    let count = store.import_config_keys(&config_keys).await.unwrap();
    assert_eq!(count, 2);

    // Validate imported keys work
    let result = store.validate_key("test-key-12345").await.unwrap();
    assert!(result.is_some());

    let result = store.validate_key("another-key-67890").await.unwrap();
    assert!(result.is_some());
}

#[tokio::test]
async fn test_import_config_keys_skips_duplicates() {
    let pool = test_pool().await;
    let store = KeyStore::new(pool).await.unwrap();

    let config_keys = vec!["test-key-12345".to_string()];
    let count1 = store.import_config_keys(&config_keys).await.unwrap();
    assert_eq!(count1, 1);

    // Import again — should skip
    let count2 = store.import_config_keys(&config_keys).await.unwrap();
    assert_eq!(count2, 0);
}

#[tokio::test]
async fn test_is_empty() {
    let pool = test_pool().await;
    let store = KeyStore::new(pool).await.unwrap();

    assert!(store.is_empty().await.unwrap());
    store.create_key("key", None).await.unwrap();
    assert!(!store.is_empty().await.unwrap());
}
