use axum::{
    Json,
    extract::{Extension, Path},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use gateway_core::auth::jwt::Claims;
use gateway_core::user_store::UserStore;

use crate::AppState;

#[derive(Deserialize)]
pub struct CreateUserRequest {
    pub email: String,
    pub password: String,
    pub display_name: String,
}

#[derive(Deserialize)]
pub struct UpdateUserRequest {
    pub display_name: Option<String>,
    pub role: Option<String>,
    pub team_ids: Option<String>,
}

#[derive(Serialize)]
pub struct UserResponse {
    pub id: String,
    pub email: String,
    pub display_name: String,
    pub role: String,
    pub auth_method: String,
    pub created_at: String,
    pub updated_at: String,
}

impl From<gateway_core::storage::User> for UserResponse {
    fn from(u: gateway_core::storage::User) -> Self {
        Self {
            id: u.id,
            email: u.email,
            display_name: u.display_name,
            role: u.role,
            auth_method: u.auth_method,
            created_at: u.created_at,
            updated_at: u.updated_at,
        }
    }
}

fn err_response(status: StatusCode, err_type: &str, message: String) -> (StatusCode, Json<serde_json::Value>) {
    (
        status,
        Json(serde_json::json!({ "error": { "type": err_type, "message": message } })),
    )
}

fn require_admin(claims: &Claims) -> Result<(), (StatusCode, Json<serde_json::Value>)> {
    if claims.role != "admin" {
        return Err(err_response(
            StatusCode::FORBIDDEN,
            "authorization_error",
            "Admin role required".into(),
        ));
    }
    Ok(())
}

fn get_pool(state: &AppState) -> Result<&sqlx::sqlite::SqlitePool, (StatusCode, Json<serde_json::Value>)> {
    Ok(state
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
        .as_pool())
}

/// POST /v1/users — create a new user (requires admin auth)
pub async fn create_user(
    Extension(state): Extension<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Json(req): Json<CreateUserRequest>,
) -> Result<(StatusCode, Json<UserResponse>), (StatusCode, Json<serde_json::Value>)> {
    require_admin(&claims)?;

    if req.password.len() < 8 {
        return Err(err_response(
            StatusCode::BAD_REQUEST,
            "validation_error",
            "Password must be at least 8 characters".into(),
        ));
    }

    let pool = get_pool(&state)?;

    // Check unique email
    if UserStore::get_user_by_email(pool, &req.email)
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

    let user = UserStore::create_user(
        pool,
        &req.email,
        Some(&hash),
        &req.display_name,
        "member",
        "password",
    )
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

/// GET /v1/users — list active users (requires admin auth)
pub async fn list_users(
    Extension(state): Extension<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
) -> Result<Json<Vec<UserResponse>>, (StatusCode, Json<serde_json::Value>)> {
    require_admin(&claims)?;

    let pool = get_pool(&state)?;

    let users = UserStore::list_users(pool).await.map_err(|e| {
        err_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "database_error",
            e.to_string(),
        )
    })?;

    // Filter to active users only (deactivated_at IS NULL)
    let active: Vec<UserResponse> = users
        .into_iter()
        .filter(|u| u.deactivated_at.is_none())
        .map(UserResponse::from)
        .collect();

    Ok(Json(active))
}

/// GET /v1/users/:id — get a user by id (requires admin auth)
pub async fn get_user(
    Extension(state): Extension<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<String>,
) -> Result<Json<UserResponse>, (StatusCode, Json<serde_json::Value>)> {
    require_admin(&claims)?;

    let pool = get_pool(&state)?;

    let user = UserStore::get_user(pool, &id)
        .await
        .map_err(|e| {
            err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "database_error",
                e.to_string(),
            )
        })?
        .ok_or_else(|| err_response(StatusCode::NOT_FOUND, "not_found", "User not found".into()))?;

    Ok(Json(UserResponse::from(user)))
}

/// PATCH /v1/users/:id — update a user (requires admin auth)
pub async fn update_user(
    Extension(state): Extension<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<String>,
    Json(req): Json<UpdateUserRequest>,
) -> Result<Json<UserResponse>, (StatusCode, Json<serde_json::Value>)> {
    require_admin(&claims)?;

    // Validate role if provided
    if let Some(role) = &req.role
        && !["admin", "team-lead", "member", "viewer"].contains(&role.as_str())
    {
        return Err(err_response(
            StatusCode::BAD_REQUEST,
            "validation_error",
            format!(
                "Invalid role '{}'. Must be one of: admin, team-lead, member, viewer",
                role
            ),
        ));
    }

    let pool = get_pool(&state)?;

    let user = UserStore::update_user(
        pool,
        &id,
        None, // email is not updatable via this endpoint
        req.display_name.as_deref(),
        req.role.as_deref(),
        req.team_ids.as_deref(),
        None,
        None,
    )
    .await
    .map_err(|e| {
        err_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "database_error",
            e.to_string(),
        )
    })?
    .ok_or_else(|| err_response(StatusCode::NOT_FOUND, "not_found", "User not found".into()))?;

    Ok(Json(UserResponse::from(user)))
}

/// DELETE /v1/users/:id — soft-delete a user (requires admin auth)
pub async fn delete_user(
    Extension(state): Extension<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<String>,
) -> Result<StatusCode, (StatusCode, Json<serde_json::Value>)> {
    require_admin(&claims)?;

    let pool = get_pool(&state)?;

    // Verify user exists first
    UserStore::get_user(pool, &id)
        .await
        .map_err(|e| {
            err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "database_error",
                e.to_string(),
            )
        })?
        .ok_or_else(|| err_response(StatusCode::NOT_FOUND, "not_found", "User not found".into()))?;

    UserStore::deactivate_user(pool, &id).await.map_err(|e| {
        err_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "database_error",
            e.to_string(),
        )
    })?;

    Ok(StatusCode::NO_CONTENT)
}
