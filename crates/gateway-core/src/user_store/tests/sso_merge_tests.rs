use super::super::*;
use super::*;

#[tokio::test]
async fn test_merge_or_create_creates_new_sso_user() {
    let pool = test_pool().await;
    let user = UserStore::merge_or_create_sso_user(&pool, "sso_new@test.com", "SSO User", "sub-123", "okta")
        .await
        .unwrap();
    assert_eq!(user.email, "sso_new@test.com");
    assert_eq!(user.display_name, "SSO User");
    assert_eq!(user.auth_method, "sso");
    assert_eq!(user.sso_subject.as_deref(), Some("sub-123"));
    assert_eq!(user.sso_idp.as_deref(), Some("okta"));
    assert!(user.password_hash.is_none());
    assert_eq!(user.role, "member");
}

#[tokio::test]
async fn test_merge_or_create_merges_existing_password_user() {
    let pool = test_pool().await;
    // Create a password user first
    let original = UserStore::create_user(
        &pool,
        "existing@test.com",
        Some("hash123"),
        "Original",
        "admin",
        "password",
    )
    .await
    .unwrap();
    assert_eq!(original.role, "admin");
    assert_eq!(original.auth_method, "password");
    assert!(original.sso_subject.is_none());

    // Merge SSO user with same email
    let merged = UserStore::merge_or_create_sso_user(
        &pool,
        "EXISTING@test.com", // case-insensitive match
        "SSO Name",
        "sub-456",
        "azure_ad",
    )
    .await
    .unwrap();

    assert_eq!(merged.id, original.id); // same user
    assert_eq!(merged.auth_method, "merged");
    assert_eq!(merged.sso_subject.as_deref(), Some("sub-456"));
    assert_eq!(merged.sso_idp.as_deref(), Some("azure_ad"));
    assert_eq!(merged.role, "admin"); // role preserved
    assert_eq!(merged.password_hash.as_deref(), Some("hash123")); // password preserved
}

#[tokio::test]
async fn test_merge_or_create_email_normalized() {
    let pool = test_pool().await;
    // Create user with mixed-case email
    UserStore::create_user(&pool, "User@Test.com", Some("h"), "U", "member", "password")
        .await
        .unwrap();

    // Merge with uppercase — should find the same user
    let merged = UserStore::merge_or_create_sso_user(&pool, "USER@TEST.COM", "Merged", "sub-789", "google")
        .await
        .unwrap();

    assert_eq!(merged.email, "user@test.com");
    assert_eq!(merged.auth_method, "merged");
    // Only one user exists
    assert_eq!(UserStore::user_count(&pool).await.unwrap(), 1);
}

/// End-to-end lifecycle: bootstrap admin → invite → accept → list → deactivate → duplicate email.
#[tokio::test]
async fn test_full_user_lifecycle() {
    let pool = test_pool().await;

    // 1. Bootstrap admin
    let admin = UserStore::create_user(
        &pool,
        "admin@example.com",
        Some("admin_hash"),
        "Admin",
        "admin",
        "password",
    )
    .await
    .expect("bootstrap admin failed");
    assert_eq!(admin.role, "admin");

    // 2. Verify admin_count == 1
    assert_eq!(UserStore::admin_count(&pool).await.unwrap(), 1);

    // 3. Create invitation
    let inv = InvitationStore::create_invitation(
        &pool,
        "newuser@example.com",
        "member",
        r#"["team-alpha"]"#,
        "invite_token_hash",
        "2099-12-31T00:00:00Z",
    )
    .await
    .expect("create invitation failed");
    assert_eq!(inv.email, "newuser@example.com");
    assert_eq!(inv.role, "member");

    // 4. Accept invitation: create user with the invitation's role and team_ids
    let accepted = InvitationStore::accept_invitation(&pool, "invite_token_hash")
        .await
        .expect("accept invitation failed")
        .expect("invitation not found");
    assert!(accepted.accepted_at.is_some());

    let new_user = UserStore::create_user(
        &pool,
        &accepted.email,
        Some("user_hash"),
        "New User",
        &accepted.role,
        "password",
    )
    .await
    .expect("create user from invitation failed");
    assert_eq!(new_user.role, "member");
    assert_eq!(new_user.email, "newuser@example.com");

    // Update team_ids on the new user to match the invitation
    let updated = UserStore::update_user(
        &pool,
        &new_user.id,
        None,
        None,
        None,
        Some(&accepted.team_ids),
        None,
        None,
    )
    .await
    .expect("update team_ids failed")
    .expect("user not found");
    assert_eq!(updated.team_ids, r#"["team-alpha"]"#);

    // 5. List users, verify count == 2
    let all_users = UserStore::list_users(&pool).await.unwrap();
    assert_eq!(all_users.len(), 2);

    // 6. Deactivate the non-admin user
    UserStore::deactivate_user(&pool, &new_user.id)
        .await
        .expect("deactivate failed");

    // 7. List active users (filter out deactivated), verify count == 1
    let active_users = UserStore::list_users(&pool)
        .await
        .unwrap()
        .into_iter()
        .filter(|u| u.deactivated_at.is_none())
        .collect::<Vec<_>>();
    assert_eq!(active_users.len(), 1);
    assert_eq!(active_users[0].email, "admin@example.com");

    // 8. Try create_user with same email → should fail (unique constraint)
    let dup_result = UserStore::create_user(
        &pool,
        "admin@example.com",
        Some("hash"),
        "Duplicate",
        "member",
        "password",
    )
    .await;
    assert!(dup_result.is_err(), "duplicate email should fail");
}
