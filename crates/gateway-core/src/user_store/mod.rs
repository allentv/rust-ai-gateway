use chrono::Utc;
use sqlx::sqlite::SqlitePool;

use crate::storage::models::User;

pub mod invitation_store;
pub use invitation_store::InvitationStore;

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

    /// Set SSO attribute columns (`department`, `job_title`, `sso_attributes`)
    /// on a user and bump `updated_at`. Returns the updated user.
    ///
    /// Overwrites all three columns: a `None` argument clears that column.
    pub async fn set_sso_attributes(
        pool: &SqlitePool,
        user_id: &str,
        department: Option<&str>,
        job_title: Option<&str>,
        sso_attributes_json: Option<&str>,
    ) -> Result<User, sqlx::Error> {
        let now = Utc::now().to_rfc3339();
        sqlx::query_as::<_, User>(
            r#"
            UPDATE users
            SET department = ?1,
                job_title = ?2,
                sso_attributes = ?3,
                updated_at = ?4
            WHERE id = ?5
            RETURNING *
            "#,
        )
        .bind(department)
        .bind(job_title)
        .bind(sso_attributes_json)
        .bind(&now)
        .bind(user_id)
        .fetch_one(pool)
        .await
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

#[cfg(test)]
mod tests;
