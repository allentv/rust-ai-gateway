use super::{CreateSubscriptionRequest, SubscriptionStore};

fn sample_request() -> CreateSubscriptionRequest {
    CreateSubscriptionRequest {
        name: "test-webhook".into(),
        url: "https://example.com/webhook".into(),
        events: vec!["CacheHit".into(), "RateLimitExceeded".into()],
        auth_token: Some("tok_abc123".into()),
        max_retries: 5,
    }
}

#[tokio::test]
async fn create_and_get() {
    let store = SubscriptionStore::new();
    let sub = store.create(sample_request()).await;

    assert!(!sub.id.is_empty());
    assert_eq!(sub.name, "test-webhook");
    assert_eq!(sub.url, "https://example.com/webhook");
    assert_eq!(sub.events.len(), 2);
    assert_eq!(sub.auth_token.as_deref(), Some("tok_abc123"));
    assert_eq!(sub.max_retries, 5);

    let fetched = store.get(&sub.id).await;
    assert!(fetched.is_some());
    assert_eq!(fetched.unwrap().id, sub.id);
}

#[tokio::test]
async fn list_subscriptions() {
    let store = SubscriptionStore::new();
    assert_eq!(store.count().await, 0);

    store.create(sample_request()).await;
    store
        .create(CreateSubscriptionRequest {
            name: "second".into(),
            url: "https://example.com/2".into(),
            events: vec![],
            auth_token: None,
            max_retries: 3,
        })
        .await;

    let all = store.list().await;
    assert_eq!(all.len(), 2);
    assert_eq!(store.count().await, 2);
}

#[tokio::test]
async fn delete_subscription() {
    let store = SubscriptionStore::new();
    let sub = store.create(sample_request()).await;

    assert!(store.delete(&sub.id).await);
    assert!(store.get(&sub.id).await.is_none());
    assert_eq!(store.count().await, 0);

    // Deleting again returns false.
    assert!(!store.delete(&sub.id).await);
}

#[tokio::test]
async fn get_nonexistent_returns_none() {
    let store = SubscriptionStore::new();
    assert!(store.get("no-such-id").await.is_none());
}
