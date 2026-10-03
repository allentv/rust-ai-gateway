use super::*;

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
        deactivated_at TEXT,
        department TEXT,
        job_title TEXT,
        sso_attributes TEXT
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

pub(crate) async fn test_pool() -> SqlitePool {
    let pool = sqlx::sqlite::SqlitePoolOptions::new()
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

mod invitation_store_tests;
mod sso_merge_tests;
mod user_store_tests;
