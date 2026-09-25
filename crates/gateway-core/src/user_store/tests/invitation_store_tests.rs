use super::super::*;
use super::*;

#[tokio::test]
async fn test_create_and_get_invitation() {
    let pool = test_pool().await;
    let inv = InvitationStore::create_invitation(
        &pool,
        "invitee@test.com",
        "member",
        "[]",
        "tok_hash_abc",
        "2026-12-31T00:00:00Z",
    )
    .await
    .expect("create failed");
    assert_eq!(inv.email, "invitee@test.com");
    assert_eq!(inv.role, "member");
    assert_eq!(inv.token_hash, "tok_hash_abc");
    assert!(inv.accepted_at.is_none());

    let found = InvitationStore::get_invitation_by_token_hash(&pool, "tok_hash_abc")
        .await
        .expect("query failed")
        .expect("not found");
    assert_eq!(found.id, inv.id);
}

#[tokio::test]
async fn test_accept_invitation() {
    let pool = test_pool().await;
    InvitationStore::create_invitation(
        &pool,
        "acc@test.com",
        "admin",
        "[]",
        "hash_acc",
        "2026-12-31T00:00:00Z",
    )
    .await
    .unwrap();

    let accepted = InvitationStore::accept_invitation(&pool, "hash_acc")
        .await
        .expect("accept failed")
        .expect("not found");
    assert!(accepted.accepted_at.is_some());

    // Accepting again should return None (already accepted)
    let second = InvitationStore::accept_invitation(&pool, "hash_acc")
        .await
        .unwrap();
    assert!(second.is_none());
}

#[tokio::test]
async fn test_list_pending_invitations() {
    let pool = test_pool().await;
    InvitationStore::create_invitation(
        &pool,
        "pending@test.com",
        "member",
        "[]",
        "h1",
        "2026-12-31T00:00:00Z",
    )
    .await
    .unwrap();
    InvitationStore::create_invitation(
        &pool,
        "pending@test.com",
        "admin",
        "[]",
        "h2",
        "2026-12-31T00:00:00Z",
    )
    .await
    .unwrap();

    let pending = InvitationStore::list_pending_invitations(&pool, "pending@test.com")
        .await
        .unwrap();
    assert_eq!(pending.len(), 2);

    // Accept one
    InvitationStore::accept_invitation(&pool, "h1")
        .await
        .unwrap();
    let pending_after = InvitationStore::list_pending_invitations(&pool, "pending@test.com")
        .await
        .unwrap();
    assert_eq!(pending_after.len(), 1);
}

#[tokio::test]
async fn test_has_pending_invitation() {
    let pool = test_pool().await;
    assert!(
        !InvitationStore::has_pending_invitation_for_email(&pool, "none@test.com")
            .await
            .unwrap()
    );

    InvitationStore::create_invitation(
        &pool,
        "none@test.com",
        "member",
        "[]",
        "ht1",
        "2026-12-31T00:00:00Z",
    )
    .await
    .unwrap();
    assert!(
        InvitationStore::has_pending_invitation_for_email(&pool, "none@test.com")
            .await
            .unwrap()
    );

    // Accept it
    InvitationStore::accept_invitation(&pool, "ht1")
        .await
        .unwrap();
    assert!(
        !InvitationStore::has_pending_invitation_for_email(&pool, "none@test.com")
            .await
            .unwrap()
    );
}

#[tokio::test]
async fn test_invitation_email_lowercased() {
    let pool = test_pool().await;
    let inv = InvitationStore::create_invitation(
        &pool,
        "UPPER@test.com",
        "member",
        "[]",
        "tok_upper",
        "2026-12-31T00:00:00Z",
    )
    .await
    .unwrap();
    assert_eq!(inv.email, "upper@test.com");
}
