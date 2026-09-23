use chrono::Utc;
use sqlx::sqlite::SqlitePool;

use crate::storage::models::Invitation;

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
