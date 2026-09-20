use chrono::Utc;
use serde::{Deserialize, Serialize};
use sqlx::sqlite::SqlitePool;

/// A registered user.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct User {
    pub id: String,
    pub username: String,
    pub email: String,
    pub password_hash: String,
    pub role: String,
    pub created_at: String,
    pub last_login_at: Option<String>,
}

impl User {
    /// Create a new user. Returns the created user with generated id and timestamp.
    pub async fn create(
        pool: &SqlitePool,
        username: &str,
        email: &str,
        password_hash: &str,
        role: &str,
    ) -> Result<Self, sqlx::Error> {
        let id = uuid::Uuid::new_v4().to_string();
        let created_at = Utc::now().to_rfc3339();
        sqlx::query_as::<_, Self>(
            r#"
            INSERT INTO users (id, username, email, password_hash, role, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            RETURNING *
            "#,
        )
        .bind(&id)
        .bind(username)
        .bind(email)
        .bind(password_hash)
        .bind(role)
        .bind(&created_at)
        .fetch_one(pool)
        .await
    }

    /// Get a user by id.
    pub async fn get_by_id(pool: &SqlitePool, id: &str) -> Result<Option<Self>, sqlx::Error> {
        sqlx::query_as::<_, Self>("SELECT * FROM users WHERE id = ?1")
            .bind(id)
            .fetch_optional(pool)
            .await
    }

    /// Get a user by username.
    pub async fn get_by_username(pool: &SqlitePool, username: &str) -> Result<Option<Self>, sqlx::Error> {
        sqlx::query_as::<_, Self>("SELECT * FROM users WHERE username = ?1")
            .bind(username)
            .fetch_optional(pool)
            .await
    }

    /// Get a user by email.
    pub async fn get_by_email(pool: &SqlitePool, email: &str) -> Result<Option<Self>, sqlx::Error> {
        sqlx::query_as::<_, Self>("SELECT * FROM users WHERE email = ?1")
            .bind(email)
            .fetch_optional(pool)
            .await
    }

    /// List all users.
    pub async fn list_all(pool: &SqlitePool) -> Result<Vec<Self>, sqlx::Error> {
        sqlx::query_as::<_, Self>("SELECT * FROM users ORDER BY created_at")
            .fetch_all(pool)
            .await
    }

    /// Update last_login_at to the current time.
    pub async fn update_last_login(pool: &SqlitePool, id: &str) -> Result<(), sqlx::Error> {
        let now = Utc::now().to_rfc3339();
        sqlx::query("UPDATE users SET last_login_at = ?1 WHERE id = ?2")
            .bind(&now)
            .bind(id)
            .execute(pool)
            .await?;
        Ok(())
    }
}

/// An API key belonging to a user.
#[derive(Debug, Clone, Serialize, Deserialize, sqlx::FromRow)]
pub struct ApiKey {
    pub id: String,
    pub user_id: Option<String>,
    pub name: String,
    pub key_hash: String,
    pub prefix: String,
    pub created_at: String,
    pub last_used_at: Option<String>,
    pub request_count: i64,
    pub token_count: i64,
    pub revoked: i64,
}

impl ApiKey {
    /// Create a new API key. Returns the created key with generated id and timestamp.
    pub async fn create(
        pool: &SqlitePool,
        user_id: Option<&str>,
        name: &str,
        key_hash: &str,
        prefix: &str,
    ) -> Result<Self, sqlx::Error> {
        let id = uuid::Uuid::new_v4().to_string();
        let created_at = Utc::now().to_rfc3339();
        sqlx::query_as::<_, Self>(
            r#"
            INSERT INTO api_keys (id, user_id, name, key_hash, prefix, created_at)
            VALUES (?1, ?2, ?3, ?4, ?5, ?6)
            RETURNING *
            "#,
        )
        .bind(&id)
        .bind(user_id)
        .bind(name)
        .bind(key_hash)
        .bind(prefix)
        .bind(&created_at)
        .fetch_one(pool)
        .await
    }

    /// Get an API key by id.
    pub async fn get_by_id(pool: &SqlitePool, id: &str) -> Result<Option<Self>, sqlx::Error> {
        sqlx::query_as::<_, Self>("SELECT * FROM api_keys WHERE id = ?1")
            .bind(id)
            .fetch_optional(pool)
            .await
    }

    /// Get an API key by its SHA-256 hash.
    pub async fn get_by_key_hash(pool: &SqlitePool, key_hash: &str) -> Result<Option<Self>, sqlx::Error> {
        sqlx::query_as::<_, Self>("SELECT * FROM api_keys WHERE key_hash = ?1")
            .bind(key_hash)
            .fetch_optional(pool)
            .await
    }

    /// List all API keys.
    pub async fn list_all(pool: &SqlitePool) -> Result<Vec<Self>, sqlx::Error> {
        sqlx::query_as::<_, Self>("SELECT * FROM api_keys ORDER BY created_at")
            .fetch_all(pool)
            .await
    }

    /// Revoke an API key by id.
    pub async fn revoke(pool: &SqlitePool, id: &str) -> Result<(), sqlx::Error> {
        sqlx::query("UPDATE api_keys SET revoked = 1 WHERE id = ?1")
            .bind(id)
            .execute(pool)
            .await?;
        Ok(())
    }

    /// Increment usage counters and update last_used_at.
    pub async fn increment_usage(pool: &SqlitePool, id: &str, tokens: i64) -> Result<(), sqlx::Error> {
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            r#"
            UPDATE api_keys
            SET request_count = request_count + 1,
                token_count = token_count + ?1,
                last_used_at = ?2
            WHERE id = ?3
            "#,
        )
        .bind(tokens)
        .bind(&now)
        .bind(id)
        .execute(pool)
        .await?;
        Ok(())
    }
}
