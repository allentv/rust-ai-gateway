use axum::{Json, extract::Extension, http::StatusCode};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::AppState;

#[derive(Deserialize)]
pub struct CreateUserRequest {
    pub username: String,
    pub email: String,
    pub password: String,
}

#[derive(Serialize)]
pub struct UserResponse {
    pub id: String,
    pub username: String,
    pub email: String,
    pub role: String,
    pub created_at: String,
    pub last_login_at: Option<String>,
}

impl From<gateway_core::storage::User> for UserResponse {
    fn from(u: gateway_core::storage::User) -> Self {
        Self {
            id: u.id,
            username: u.username,
            email: u.email,
            role: u.role,
            created_at: u.created_at,
            last_login_at: u.last_login_at,
        }
    }
}

fn err_response(status: StatusCode, err_type: &str, message: String) -> (StatusCode, Json<serde_json::Value>) {
    (
        status,
        Json(serde_json::json!({ "error": { "type": err_type, "message": message } })),
    )
}

/// POST /v1/users — create a new user (requires auth)
pub async fn create_user(
    Extension(state): Extension<Arc<AppState>>,
    Json(req): Json<CreateUserRequest>,
) -> Result<(StatusCode, Json<UserResponse>), (StatusCode, Json<serde_json::Value>)> {
    if req.password.len() < 8 {
        return Err(err_response(
            StatusCode::BAD_REQUEST,
            "validation_error",
            "Password must be at least 8 characters".into(),
        ));
    }

    let pool = state
        .storage
        .as_ref()
        .ok_or_else(|| {
            err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "storage_error",
                "No storage backend".into(),
            )
        })?
        .pool()
        .as_pool();

    // Check unique username
    if gateway_core::storage::User::get_by_username(pool, &req.username)
        .await
        .map_err(|e| {
            err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "database_error",
                e.to_string(),
            )
        })?
        .is_some()
    {
        return Err(err_response(
            StatusCode::CONFLICT,
            "conflict",
            "Username already taken".into(),
        ));
    }

    // Check unique email
    if gateway_core::storage::User::get_by_email(pool, &req.email)
        .await
        .map_err(|e| {
            err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "database_error",
                e.to_string(),
            )
        })?
        .is_some()
    {
        return Err(err_response(
            StatusCode::CONFLICT,
            "conflict",
            "Email already registered".into(),
        ));
    }

    // Hash password with bcrypt cost 12
    let hash = bcrypt::hash(&req.password, 12).map_err(|e| {
        err_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            e.to_string(),
        )
    })?;

    let user = gateway_core::storage::User::create(pool, &req.username, &req.email, &hash, "member")
        .await
        .map_err(|e| {
            err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "database_error",
                e.to_string(),
            )
        })?;

    Ok((StatusCode::CREATED, Json(UserResponse::from(user))))
}

/// GET /v1/users — list all users (requires auth)
pub async fn list_users(
    Extension(state): Extension<Arc<AppState>>,
) -> Result<Json<Vec<UserResponse>>, (StatusCode, Json<serde_json::Value>)> {
    let pool = state
        .storage
        .as_ref()
        .ok_or_else(|| {
            err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "storage_error",
                "No storage backend".into(),
            )
        })?
        .pool()
        .as_pool();

    let users = gateway_core::storage::User::list_all(pool)
        .await
        .map_err(|e| {
            err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "database_error",
                e.to_string(),
            )
        })?;

    Ok(Json(users.into_iter().map(UserResponse::from).collect()))
}
