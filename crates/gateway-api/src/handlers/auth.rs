use axum::{Json, extract::Extension, http::StatusCode};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use super::users::UserResponse;
use crate::AppState;

#[derive(Deserialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: String,
}

#[derive(Serialize)]
pub struct LoginResponse {
    pub token: String,
    pub user: UserResponse,
}

fn err_response(status: StatusCode, err_type: &str, message: String) -> (StatusCode, Json<serde_json::Value>) {
    (
        status,
        Json(serde_json::json!({ "error": { "type": err_type, "message": message } })),
    )
}

/// POST /v1/auth/login — authenticate with username-or-email + password (public, no auth required)
pub async fn login(
    Extension(state): Extension<Arc<AppState>>,
    Json(req): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, (StatusCode, Json<serde_json::Value>)> {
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

    // Try username first, then email
    let user = match gateway_core::storage::User::get_by_username(pool, &req.username).await {
        Ok(Some(u)) => Some(u),
        Ok(None) => match gateway_core::storage::User::get_by_email(pool, &req.username).await {
            Ok(u) => u,
            Err(e) => {
                return Err(err_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "database_error",
                    e.to_string(),
                ));
            }
        },
        Err(e) => {
            return Err(err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "database_error",
                e.to_string(),
            ));
        }
    };

    let user = match user {
        Some(u) => u,
        None => {
            return Err(err_response(
                StatusCode::UNAUTHORIZED,
                "authentication_error",
                "Invalid credentials".into(),
            ));
        }
    };

    // Verify password
    let valid = bcrypt::verify(&req.password, &user.password_hash).map_err(|e| {
        err_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            e.to_string(),
        )
    })?;

    if !valid {
        return Err(err_response(
            StatusCode::UNAUTHORIZED,
            "authentication_error",
            "Invalid credentials".into(),
        ));
    }

    // Update last login
    let _ = gateway_core::storage::User::update_last_login(pool, &user.id).await;

    // Generate JWT
    let jwt = state.jwt.as_ref().ok_or_else(|| {
        err_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "configuration_error",
            "JWT not configured".into(),
        )
    })?;

    let token = jwt.generate_token(&user.id, &user.role).map_err(|e| {
        err_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "token_error",
            e.to_string(),
        )
    })?;

    Ok(Json(LoginResponse {
        token,
        user: UserResponse::from(user),
    }))
}
