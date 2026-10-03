use super::*;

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
    assert_eq!(user.auth_method, "password");
    assert!(user.sso_subject.is_none());

    let fetched = UserStore::get_user(&pool, &user.id)
        .await
        .expect("get failed")
        .expect("not found");
    assert_eq!(fetched.id, user.id);
}

#[tokio::test]
async fn test_email_lowercased() {
    let pool = test_pool().await;
    let user = UserStore::create_user(&pool, "Bob@Example.COM", None, "Bob", "member", "sso")
        .await
        .unwrap();
    assert_eq!(user.email, "bob@example.com");
}

#[tokio::test]
async fn test_get_by_email_case_insensitive() {
    let pool = test_pool().await;
    UserStore::create_user(&pool, "carol@test.com", None, "Carol", "member", "password")
        .await
        .unwrap();
    let found = UserStore::get_user_by_email(&pool, "CAROL@TEST.COM")
        .await
        .unwrap();
    assert!(found.is_some());
}

#[tokio::test]
async fn test_duplicate_email_fails() {
    let pool = test_pool().await;
    UserStore::create_user(&pool, "dup@test.com", None, "A", "member", "password")
        .await
        .unwrap();
    let result = UserStore::create_user(&pool, "dup@test.com", None, "B", "member", "password").await;
    assert!(result.is_err());
}

#[tokio::test]
async fn test_list_users() {
    let pool = test_pool().await;
    UserStore::create_user(&pool, "a@test.com", None, "A", "member", "password")
        .await
        .unwrap();
    UserStore::create_user(&pool, "b@test.com", None, "B", "admin", "sso")
        .await
        .unwrap();
    let all = UserStore::list_users(&pool).await.unwrap();
    assert_eq!(all.len(), 2);
}

#[tokio::test]
async fn test_update_user() {
    let pool = test_pool().await;
    let user = UserStore::create_user(
        &pool,
        "old@test.com",
        None,
        "Old Name",
        "member",
        "password",
    )
    .await
    .unwrap();
    let updated = UserStore::update_user(
        &pool,
        &user.id,
        Some("new@test.com"),
        Some("New Name"),
        Some("admin"),
        None,
        None,
        None,
    )
    .await
    .expect("update failed")
    .expect("user gone");
    assert_eq!(updated.email, "new@test.com");
    assert_eq!(updated.display_name, "New Name");
    assert_eq!(updated.role, "admin");
}

#[tokio::test]
async fn test_update_nonexistent_returns_none() {
    let pool = test_pool().await;
    let result = UserStore::update_user(
        &pool,
        "nonexistent",
        Some("a@b.com"),
        None,
        None,
        None,
        None,
        None,
    )
    .await
    .unwrap();
    assert!(result.is_none());
}

#[tokio::test]
async fn test_deactivate_user() {
    let pool = test_pool().await;
    let user = UserStore::create_user(&pool, "deact@test.com", None, "Deact", "member", "password")
        .await
        .unwrap();
    assert!(user.deactivated_at.is_none());

    UserStore::deactivate_user(&pool, &user.id).await.unwrap();
    let refreshed = UserStore::get_user(&pool, &user.id).await.unwrap().unwrap();
    assert!(refreshed.deactivated_at.is_some());
}

#[tokio::test]
async fn test_user_count_and_admin_count() {
    let pool = test_pool().await;
    UserStore::create_user(&pool, "m@test.com", None, "M", "member", "password")
        .await
        .unwrap();
    UserStore::create_user(&pool, "a@test.com", None, "A", "admin", "password")
        .await
        .unwrap();
    UserStore::create_user(&pool, "a2@test.com", None, "A2", "admin", "sso")
        .await
        .unwrap();

    assert_eq!(UserStore::user_count(&pool).await.unwrap(), 3);
    assert_eq!(UserStore::admin_count(&pool).await.unwrap(), 2);
}

#[tokio::test]
async fn test_nullable_password_hash() {
    let pool = test_pool().await;
    let user = UserStore::create_user(&pool, "sso@test.com", None, "SSO User", "member", "sso")
        .await
        .unwrap();
    assert!(user.password_hash.is_none());

    let fetched = UserStore::get_user(&pool, &user.id).await.unwrap().unwrap();
    assert!(fetched.password_hash.is_none());
}

#[tokio::test]
async fn test_user_list_all_ordering() {
    let pool = test_pool().await;
    UserStore::create_user(&pool, "z@test.com", None, "Z", "member", "password")
        .await
        .unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    UserStore::create_user(&pool, "a@test.com", None, "A", "member", "password")
        .await
        .unwrap();

    let all = UserStore::list_users(&pool).await.unwrap();
    assert_eq!(all.len(), 2);
    // Both should be present, no panics
    let emails: Vec<&str> = all.iter().map(|u| u.email.as_str()).collect();
    assert!(emails.contains(&"z@test.com"));
    assert!(emails.contains(&"a@test.com"));
}

#[tokio::test]
async fn test_set_sso_attributes_roundtrip() {
    let pool = test_pool().await;
    let user = UserStore::create_user(&pool, "sso-attrs@test.com", None, "Sso", "member", "sso")
        .await
        .unwrap();
    // Newly created users have NULL attribute columns.
    assert!(user.department.is_none());
    assert!(user.job_title.is_none());
    assert!(user.sso_attributes.is_none());

    let attrs = r#"{"team_id":"platform","level":5}"#;
    let updated = UserStore::set_sso_attributes(
        &pool,
        &user.id,
        Some("Engineering"),
        Some("Backend Engineer"),
        Some(attrs),
    )
    .await
    .expect("set failed");

    assert_eq!(updated.department.as_deref(), Some("Engineering"));
    assert_eq!(updated.job_title.as_deref(), Some("Backend Engineer"));
    assert_eq!(updated.sso_attributes.as_deref(), Some(attrs));
    // updated_at is bumped, other fields preserved.
    assert_eq!(updated.id, user.id);
    assert_eq!(updated.email, "sso-attrs@test.com");

    // Persists across a fresh read.
    let fetched = UserStore::get_user(&pool, &user.id).await.unwrap().unwrap();
    assert_eq!(fetched.department.as_deref(), Some("Engineering"));
    assert_eq!(fetched.job_title.as_deref(), Some("Backend Engineer"));
    assert_eq!(fetched.sso_attributes.as_deref(), Some(attrs));
}

#[tokio::test]
async fn test_set_sso_attributes_none_clears() {
    let pool = test_pool().await;
    let user = UserStore::create_user(&pool, "clear@test.com", None, "C", "member", "sso")
        .await
        .unwrap();
    UserStore::set_sso_attributes(&pool, &user.id, Some("Eng"), Some("Dev"), Some("{}"))
        .await
        .unwrap();

    // Overwrite semantics: passing None clears the column.
    let cleared = UserStore::set_sso_attributes(&pool, &user.id, None, None, None)
        .await
        .unwrap();
    assert!(cleared.department.is_none());
    assert!(cleared.job_title.is_none());
    assert!(cleared.sso_attributes.is_none());
}
