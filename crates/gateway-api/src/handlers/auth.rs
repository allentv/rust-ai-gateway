use axum::{Json, extract::Extension, http::StatusCode};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, LazyLock, Mutex};
use std::time::Instant;

use super::users::UserResponse;
use crate::AppState;

#[derive(Deserialize)]
pub struct LoginRequest {
    pub email: String,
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

// ── Login rate limiter ─────────────────────────────────────────────────────
// 5 attempts per 60 seconds per IP. Uses a static mutex-guarded HashMap.

const LOGIN_RATE_LIMIT: u32 = 5;
const LOGIN_RATE_WINDOW_SECS: u64 = 60;

static LOGIN_RATE_LIMITER: LazyLock<Mutex<HashMap<String, (u32, Instant)>>> =
    LazyLock::new(|| Mutex::new(HashMap::new()));

/// Returns `Ok(())` if the request is allowed, or `Err(429)` if rate-limited.
fn check_login_rate_limit(ip: &str) -> Result<(), (StatusCode, Json<serde_json::Value>)> {
    let mut map = LOGIN_RATE_LIMITER.lock().map_err(|_| {
        err_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            "Rate limiter lock poisoned".into(),
        )
    })?;

    let now = Instant::now();
    let entry = map.entry(ip.to_string()).or_insert((0, now));

    // Reset window if expired
    if now.duration_since(entry.1).as_secs() >= LOGIN_RATE_WINDOW_SECS {
        *entry = (0, now);
    }

    entry.0 += 1;
    if entry.0 > LOGIN_RATE_LIMIT {
        return Err(err_response(
            StatusCode::TOO_MANY_REQUESTS,
            "rate_limit_error",
            format!("Too many login attempts. Try again in {LOGIN_RATE_WINDOW_SECS} seconds."),
        ));
    }

    Ok(())
}

/// POST /v1/auth/login — authenticate with email + password (public, no auth required)
pub async fn login(
    Extension(state): Extension<Arc<AppState>>,
    Json(req): Json<LoginRequest>,
) -> Result<Json<LoginResponse>, (StatusCode, Json<serde_json::Value>)> {
    // ── SSO gate ───────────────────────────────────────────────────────
    if state.password_auth_disabled {
        return Err(err_response(
            StatusCode::FORBIDDEN,
            "authentication_error",
            "Password login is disabled. Use SSO.".into(),
        ));
    }

    // ── Rate limit check ───────────────────────────────────────────────
    // Extract IP from forwarded header or default to "unknown"
    let ip = "unknown".to_string(); // TODO: extract from ConnectInfo when available
    check_login_rate_limit(&ip)?;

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

    // Look up user by email (UserStore normalizes to lowercase)
    let user = match gateway_core::user_store::UserStore::get_user_by_email(pool, &req.email).await {
        Ok(Some(u)) => u,
        Ok(None) => {
            return Err(err_response(
                StatusCode::UNAUTHORIZED,
                "authentication_error",
                "Invalid credentials".into(),
            ));
        }
        Err(e) => {
            return Err(err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "database_error",
                e.to_string(),
            ));
        }
    };

    // Check if user is deactivated
    if user.deactivated_at.is_some() {
        return Err(err_response(
            StatusCode::UNAUTHORIZED,
            "authentication_error",
            "Account is deactivated".into(),
        ));
    }

    // Verify password — SSO-only users have no password_hash
    let password_hash = user.password_hash.as_deref().unwrap_or("");
    let valid = gateway_core::auth::password::verify_password(&req.password, password_hash)
        .map_err(|e| err_response(StatusCode::INTERNAL_SERVER_ERROR, "internal_error", e))?;

    if !valid {
        return Err(err_response(
            StatusCode::UNAUTHORIZED,
            "authentication_error",
            "Invalid credentials".into(),
        ));
    }

    // Update last login — no-op on UserStore (updated_at maintained by updates)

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
