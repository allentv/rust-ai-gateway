use axum::{
    Json,
    extract::{Extension, Path},
    http::StatusCode,
};
use chrono::{Duration, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::Arc;

use gateway_core::auth::jwt::Claims;
use gateway_core::user_store::{InvitationStore, UserStore};

use crate::AppState;

#[derive(Deserialize)]
pub struct CreateInvitationRequest {
    pub email: String,
    #[serde(default = "default_role")]
    pub role: String,
    #[serde(default)]
    pub team_ids: Option<String>,
}

fn default_role() -> String {
    "member".to_string()
}

#[derive(Deserialize)]
pub struct AcceptInvitationRequest {
    pub email: String,
    pub password: String,
    pub display_name: String,
}

#[derive(Serialize)]
pub struct InvitationResponse {
    pub id: String,
    pub email: String,
    pub role: String,
    pub team_ids: String,
    /// Raw token — only returned on creation, not on lookup
    #[serde(skip_serializing_if = "Option::is_none")]
    pub token: Option<String>,
    pub expires_at: String,
    pub accepted_at: Option<String>,
    pub created_at: String,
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

/// Hash a token with SHA-256 for storage.
fn hash_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}

/// Generate a random 32-byte hex token using UUID v4 + additional random bytes.
fn generate_token() -> String {
    use sha2::Digest;
    let mut hasher = Sha256::new();
    hasher.update(uuid::Uuid::new_v4().as_bytes());
    hasher.update(uuid::Uuid::new_v4().as_bytes());
    hex::encode(hasher.finalize())
}

/// POST /v1/invitations — create an invitation (requires admin auth)
pub async fn create_invitation(
    Extension(state): Extension<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Json(req): Json<CreateInvitationRequest>,
) -> Result<(StatusCode, Json<InvitationResponse>), (StatusCode, Json<serde_json::Value>)> {
    require_admin(&claims)?;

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

    // Validate role
    if !["admin", "team-lead", "member", "viewer"].contains(&req.role.as_str()) {
        return Err(err_response(
            StatusCode::BAD_REQUEST,
            "validation_error",
            format!(
                "Invalid role '{}'. Must be one of: admin, team-lead, member, viewer",
                req.role
            ),
        ));
    }

    // Check for duplicate pending invitation
    if InvitationStore::has_pending_invitation_for_email(pool, &req.email)
        .await
        .map_err(|e| {
            err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "database_error",
                e.to_string(),
            )
        })?
    {
        return Err(err_response(
            StatusCode::CONFLICT,
            "conflict",
            "A pending invitation already exists for this email".into(),
        ));
    }

    // Generate token and hash it
    let raw_token = generate_token();
    let token_hash = hash_token(&raw_token);

    // Expiry: configurable, default 7 days
    let expiry_days = state
        .config
        .auth
        .password
        .as_ref()
        .map(|p| p.invitation_expiry_days)
        .unwrap_or(7);
    let expires_at = (Utc::now() + Duration::days(expiry_days as i64)).to_rfc3339();

    let team_ids = req.team_ids.unwrap_or_else(|| "[]".to_string());

    let invitation = InvitationStore::create_invitation(
        pool,
        &req.email,
        &req.role,
        &team_ids,
        &token_hash,
        &expires_at,
    )
    .await
    .map_err(|e| {
        err_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "database_error",
            e.to_string(),
        )
    })?;

    Ok((
        StatusCode::CREATED,
        Json(InvitationResponse {
            id: invitation.id,
            email: invitation.email,
            role: invitation.role,
            team_ids: invitation.team_ids,
            token: Some(raw_token),
            expires_at: invitation.expires_at,
            accepted_at: invitation.accepted_at,
            created_at: invitation.created_at,
        }),
    ))
}

/// POST /v1/invitations/:token/accept — accept an invitation (public endpoint)
pub async fn accept_invitation(
    Extension(state): Extension<Arc<AppState>>,
    Path(token): Path<String>,
    Json(req): Json<AcceptInvitationRequest>,
) -> Result<Json<crate::handlers::users::UserResponse>, (StatusCode, Json<serde_json::Value>)> {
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

    let token_hash = hash_token(&token);

    // Look up invitation by token hash
    let invitation = InvitationStore::get_invitation_by_token_hash(pool, &token_hash)
        .await
        .map_err(|e| {
            err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "database_error",
                e.to_string(),
            )
        })?
        .ok_or_else(|| {
            err_response(
                StatusCode::NOT_FOUND,
                "not_found",
                "Invalid invitation token".into(),
            )
        })?;

    // Check not expired
    let expires_at = chrono::DateTime::parse_from_rfc3339(&invitation.expires_at).map_err(|e| {
        err_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "internal_error",
            format!("Invalid expiry date: {e}"),
        )
    })?;
    if Utc::now() > expires_at.with_timezone(&Utc) {
        return Err(err_response(
            StatusCode::GONE,
            "expired",
            "This invitation has expired".into(),
        ));
    }

    // Check not already accepted
    if invitation.accepted_at.is_some() {
        return Err(err_response(
            StatusCode::NOT_FOUND,
            "not_found",
            "This invitation has already been accepted".into(),
        ));
    }

    // Verify email matches
    if req.email.to_lowercase() != invitation.email {
        return Err(err_response(
            StatusCode::BAD_REQUEST,
            "validation_error",
            "Email does not match the invitation".into(),
        ));
    }

    // Create the user
    let password_hash = gateway_core::auth::password::hash_password(&req.password, 12)
        .map_err(|e| err_response(StatusCode::INTERNAL_SERVER_ERROR, "internal_error", e))?;

    let user = UserStore::create_user(
        pool,
        &req.email,
        Some(&password_hash),
        &req.display_name,
        &invitation.role,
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

    // Set team_ids from invitation
    if invitation.team_ids != "[]" {
        UserStore::update_user(
            pool,
            &user.id,
            None,
            None,
            None,
            Some(&invitation.team_ids),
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
        })?;
    }

    // Mark invitation accepted
    InvitationStore::accept_invitation(pool, &token_hash)
        .await
        .map_err(|e| {
            err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "database_error",
                e.to_string(),
            )
        })?;

    // Re-fetch user to get updated team_ids
    let user = UserStore::get_user(pool, &user.id)
        .await
        .map_err(|e| {
            err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "database_error",
                e.to_string(),
            )
        })?
        .ok_or_else(|| {
            err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "database_error",
                "User disappeared after creation".into(),
            )
        })?;

    Ok(Json(crate::handlers::users::UserResponse::from(user)))
}
