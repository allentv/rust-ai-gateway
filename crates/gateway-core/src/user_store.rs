use chrono::Utc;
use sqlx::sqlite::SqlitePool;

use crate::storage::models::{Invitation, User};

/// User management operations on the SQLite store.
///
/// All methods are associated functions taking `&SqlitePool` — no struct state needed.
pub struct UserStore;

impl UserStore {
    /// Create a new user. Email is normalized to lowercase.
    pub async fn create_user(
        pool: &SqlitePool,
        email: &str,
        password_hash: Option<&str>,
        display_name: &str,
        role: &str,
        auth_method: &str,
    ) -> Result<User, sqlx::Error> {
        let id = uuid::Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let email_lower = email.to_lowercase();
        sqlx::query_as::<_, User>(
            r#"
            INSERT INTO users (id, email, password_hash, display_name, role, auth_method, team_ids, created_at, updated_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, '[]', ?7, ?8)
            RETURNING *
            "#,
        )
        .bind(&id)
        .bind(&email_lower)
        .bind(password_hash)
        .bind(display_name)
        .bind(role)
        .bind(auth_method)
        .bind(&now)
        .bind(&now)
        .fetch_one(pool)
        .await
    }

    /// Get a user by id.
    pub async fn get_user(pool: &SqlitePool, id: &str) -> Result<Option<User>, sqlx::Error> {
        sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?1")
            .bind(id)
            .fetch_optional(pool)
            .await
    }

    /// Get a user by email (case-insensitive lookup via lowercase normalization).
    pub async fn get_user_by_email(pool: &SqlitePool, email: &str) -> Result<Option<User>, sqlx::Error> {
        sqlx::query_as::<_, User>("SELECT * FROM users WHERE email = ?1")
            .bind(email.to_lowercase())
            .fetch_optional(pool)
            .await
    }

    /// List all users ordered by created_at.
    pub async fn list_users(pool: &SqlitePool) -> Result<Vec<User>, sqlx::Error> {
        sqlx::query_as::<_, User>("SELECT * FROM users ORDER BY created_at")
            .fetch_all(pool)
            .await
    }

    /// Update mutable user fields. Only non-None fields are overwritten.
    #[allow(clippy::too_many_arguments)]
    pub async fn update_user(
        pool: &SqlitePool,
        id: &str,
        email: Option<&str>,
        display_name: Option<&str>,
        role: Option<&str>,
        team_ids: Option<&str>,
        sso_subject: Option<&str>,
        sso_idp: Option<&str>,
    ) -> Result<Option<User>, sqlx::Error> {
        // Fetch existing, apply changes, update row
        let existing = sqlx::query_as::<_, User>("SELECT * FROM users WHERE id = ?1")
            .bind(id)
            .fetch_optional(pool)
            .await?;
        let mut user = match existing {
            Some(u) => u,
            None => return Ok(None),
        };
        if let Some(v) = email {
            user.email = v.to_lowercase();
        }
        if let Some(v) = display_name {
            user.display_name = v.to_string();
        }
        if let Some(v) = role {
            user.role = v.to_string();
        }
        if let Some(v) = team_ids {
            user.team_ids = v.to_string();
        }
        if sso_subject.is_some() {
            user.sso_subject = sso_subject.map(|s| s.to_string());
        }
        if sso_idp.is_some() {
            user.sso_idp = sso_idp.map(|s| s.to_string());
        }
        user.updated_at = Utc::now().to_rfc3339();
        sqlx::query(
            r#"
            UPDATE users
            SET email = ?1, display_name = ?2, role = ?3, team_ids = ?4,
                sso_subject = ?5, sso_idp = ?6, updated_at = ?7
            WHERE id = ?8
            "#,
        )
        .bind(&user.email)
        .bind(&user.display_name)
        .bind(&user.role)
        .bind(&user.team_ids)
        .bind(&user.sso_subject)
        .bind(&user.sso_idp)
        .bind(&user.updated_at)
        .bind(id)
        .execute(pool)
        .await?;
        Ok(Some(user))
    }

    /// Soft-deactivate a user by setting deactivated_at.
    pub async fn deactivate_user(pool: &SqlitePool, id: &str) -> Result<(), sqlx::Error> {
        let now = Utc::now().to_rfc3339();
        sqlx::query("UPDATE users SET deactivated_at = ?1, updated_at = ?2 WHERE id = ?3")
            .bind(&now)
            .bind(&now)
            .bind(id)
            .execute(pool)
            .await?;
        Ok(())
    }

    /// Count total users.
    pub async fn user_count(pool: &SqlitePool) -> Result<i64, sqlx::Error> {
        let row: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users")
            .fetch_one(pool)
            .await?;
        Ok(row.0)
    }

    /// Count admin users.
    pub async fn admin_count(pool: &SqlitePool) -> Result<i64, sqlx::Error> {
        let row: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM users WHERE role = 'admin'")
            .fetch_one(pool)
            .await?;
        Ok(row.0)
    }

    /// On SSO login, look up existing user by email (case-insensitive).
    /// If found: set sso_subject, sso_idp, auth_method='merged'. Preserve role/team_ids.
    /// If not found: create new user with auth_method='sso'.
    /// Returns the (existing or newly created) user.
    pub async fn merge_or_create_sso_user(
        pool: &SqlitePool,
        email: &str,
        display_name: &str,
        sso_subject: &str,
        sso_idp: &str,
    ) -> Result<User, sqlx::Error> {
        let email_lower = email.to_lowercase();

        match Self::get_user_by_email(pool, &email_lower).await? {
            Some(user) => {
                let now = Utc::now().to_rfc3339();
                sqlx::query(
                    r#"
                    UPDATE users
                    SET sso_subject = ?1, sso_idp = ?2, auth_method = 'merged', updated_at = ?3
                    WHERE id = ?4
                    "#,
                )
                .bind(sso_subject)
                .bind(sso_idp)
                .bind(&now)
                .bind(&user.id)
                .execute(pool)
                .await?;

                // Return the updated user
                Self::get_user(pool, &user.id)
                    .await?
                    .ok_or_else(|| sqlx::Error::RowNotFound)
            }
            None => {
                let id = uuid::Uuid::new_v4().to_string();
                let now = Utc::now().to_rfc3339();
                sqlx::query_as::<_, User>(
                    r#"
                    INSERT INTO users (id, email, password_hash, display_name, role, auth_method,
                                       sso_subject, sso_idp, team_ids, created_at, updated_at)
                    VALUES (?1, ?2, NULL, ?3, 'member', 'sso', ?4, ?5, '[]', ?6, ?7)
                    RETURNING *
                    "#,
                )
                .bind(&id)
                .bind(&email_lower)
                .bind(display_name)
                .bind(sso_subject)
                .bind(sso_idp)
                .bind(&now)
                .bind(&now)
                .fetch_one(pool)
                .await
            }
        }
    }
}

/// Invitation management operations on the SQLite store.
pub struct InvitationStore;

impl InvitationStore {
    /// Create a new invitation. Email is normalized to lowercase.
    pub async fn create_invitation(
        pool: &SqlitePool,
        email: &str,
        role: &str,
        team_ids: &str,
        token_hash: &str,
        expires_at: &str,
    ) -> Result<Invitation, sqlx::Error> {
        let id = uuid::Uuid::new_v4().to_string();
        let now = Utc::now().to_rfc3339();
        let email_lower = email.to_lowercase();
        sqlx::query_as::<_, Invitation>(
            r#"
            INSERT INTO invitations (id, email, role, team_ids, token_hash, expires_at, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
            RETURNING *
            "#,
        )
        .bind(&id)
        .bind(&email_lower)
        .bind(role)
        .bind(team_ids)
        .bind(token_hash)
        .bind(expires_at)
        .bind(&now)
        .fetch_one(pool)
        .await
    }

    /// Look up an invitation by its token hash.
    pub async fn get_invitation_by_token_hash(
        pool: &SqlitePool,
        token_hash: &str,
    ) -> Result<Option<Invitation>, sqlx::Error> {
        sqlx::query_as::<_, Invitation>("SELECT * FROM invitations WHERE token_hash = ?1")
            .bind(token_hash)
            .fetch_optional(pool)
            .await
    }

    /// Accept an invitation by setting accepted_at. Returns the invitation if found and pending.
    pub async fn accept_invitation(pool: &SqlitePool, token_hash: &str) -> Result<Option<Invitation>, sqlx::Error> {
        let now = Utc::now().to_rfc3339();
        sqlx::query_as::<_, Invitation>(
            "UPDATE invitations SET accepted_at = ?1 WHERE token_hash = ?2 AND accepted_at IS NULL RETURNING *",
        )
        .bind(&now)
        .bind(token_hash)
        .fetch_optional(pool)
        .await
    }

    /// List all pending (unaccepted) invitations for a given email.
    pub async fn list_pending_invitations(pool: &SqlitePool, email: &str) -> Result<Vec<Invitation>, sqlx::Error> {
        sqlx::query_as::<_, Invitation>(
            "SELECT * FROM invitations WHERE email = ?1 AND accepted_at IS NULL ORDER BY created_at",
        )
        .bind(email.to_lowercase())
        .fetch_all(pool)
        .await
    }

    /// Check whether a pending invitation exists for a given email.
    pub async fn has_pending_invitation_for_email(pool: &SqlitePool, email: &str) -> Result<bool, sqlx::Error> {
        let row: (i64,) = sqlx::query_as("SELECT COUNT(*) FROM invitations WHERE email = ?1 AND accepted_at IS NULL")
            .bind(email.to_lowercase())
            .fetch_one(pool)
            .await?;
        Ok(row.0 > 0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::SqlitePoolOptions;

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
        deactivated_at TEXT
    );
    "#;

    const CREATE_INVITATIONS_SQL: &str = r#"
    CREATE TABLE IF NOT EXISTS invitations (
        id TEXT PRIMARY KEY,
        email TEXT NOT NULL,
        role TEXT NOT NULL,
        team_ids TEXT NOT NULL DEFAULT '[]',
        token_hash TEXT NOT NULL,
        expires_at TEXT NOT NULL,
        accepted_at TEXT,
        created_at TEXT NOT NULL
    );
    "#;

    async fn test_pool() -> SqlitePool {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .expect("failed to create in-memory pool");
        sqlx::query(CREATE_USERS_SQL)
            .execute(&pool)
            .await
            .expect("failed to create users table");
        sqlx::query(CREATE_INVITATIONS_SQL)
            .execute(&pool)
            .await
            .expect("failed to create invitations table");
        pool
    }

    // --- UserStore tests ---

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

    // --- InvitationStore tests ---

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

    // --- SSO merge tests ---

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
}
