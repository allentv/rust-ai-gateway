use axum::{
    Json,
    extract::{Extension, Path},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use gateway_core::auth::jwt::Claims;
use gateway_core::rbac::Role;
use gateway_core::user_store::UserStore;
use std::str::FromStr;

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

#[derive(Deserialize)]
pub struct SetRoleRequest {
    pub role: String,
}

/// PATCH /v1/users/:id/role — set a user's role (requires admin auth)
pub async fn set_user_role(
    Extension(state): Extension<Arc<AppState>>,
    Extension(claims): Extension<Claims>,
    Path(id): Path<String>,
    Json(req): Json<SetRoleRequest>,
) -> Result<Json<UserResponse>, (StatusCode, Json<serde_json::Value>)> {
    require_admin(&claims)?;

    let role = Role::from_str(&req.role).map_err(|_| {
        err_response(
            StatusCode::BAD_REQUEST,
            "invalid_role",
            "role must be one of admin, team-lead, member, viewer".into(),
        )
    })?;
    let role_kebab = role.to_string();

    let pool = get_pool(&state)?;

    let user = UserStore::update_user(pool, &id, None, None, Some(&role_kebab), None, None, None)
        .await
        .map_err(|e| {
            err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "storage_error",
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

#[cfg(test)]
mod tests {
    use super::*;

    use axum::Router;
    use axum::body::Body;
    use axum::extract::Request;
    use axum::http::{Method, header};
    use axum::routing::get;
    use tower::ServiceExt;

    use gateway_config::schema::StorageConfig;
    use gateway_core::storage::StorageFactory;

    use crate::handlers::tests::{EnterpriseStateOpts, body_json, enterprise_state, test_config};

    fn admin_claims() -> Claims {
        Claims {
            sub: "admin-1".to_string(),
            role: "admin".to_string(),
            exp: 4_102_444_800, // 2100-01-01, far future
        }
    }

    fn claims_with_role(role: &str) -> Claims {
        Claims {
            sub: "user-1".to_string(),
            role: role.to_string(),
            exp: 4_102_444_800,
        }
    }

    /// Storage-backed AppState with the users table migrated.
    async fn users_state() -> Arc<AppState> {
        let config = test_config();
        let storage = StorageFactory::create(&StorageConfig {
            backend: "sqlite".to_string(),
            database_url: None,
            database_path: ":memory:".to_string(),
            max_connections: 1,
        })
        .await
        .expect("storage backend");
        storage.run_migrations().await.expect("migrations");
        enterprise_state(
            &config,
            EnterpriseStateOpts {
                storage: Some(storage),
                ..Default::default()
            },
        )
        .await
    }

    fn users_router(state: Arc<AppState>) -> Router {
        Router::new()
            .route("/v1/users/:id/role", axum::routing::patch(set_user_role))
            .route("/v1/users/:id", get(get_user))
            .layer(Extension(state))
    }

    fn patch_role_req(id: &str, role: &str, claims: Claims) -> Request {
        let mut req = Request::builder()
            .method(Method::PATCH)
            .uri(format!("/v1/users/{id}/role"))
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(serde_json::json!({ "role": role }).to_string()))
            .unwrap();
        req.extensions_mut().insert(claims);
        req
    }

    #[tokio::test]
    async fn patch_role_admin_sets_role_roundtrip() {
        let state = users_state().await;
        let pool = state.storage.as_ref().unwrap().pool().as_pool();
        let user = UserStore::create_user(
            pool,
            "role-user@example.com",
            None,
            "Role User",
            "member",
            "password",
        )
        .await
        .expect("create user");

        let app = users_router(state.clone());
        let resp = app
            .clone()
            .oneshot(patch_role_req(&user.id, "admin", admin_claims()))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = body_json(resp).await;
        assert_eq!(body["role"], "admin");

        // Roundtrip: GET /v1/users/:id reflects the new role.
        let mut req = Request::builder()
            .method(Method::GET)
            .uri(format!("/v1/users/{}", user.id))
            .body(Body::empty())
            .unwrap();
        req.extensions_mut().insert(admin_claims());
        let resp = app.oneshot(req).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = body_json(resp).await;
        assert_eq!(body["role"], "admin");
    }

    #[tokio::test]
    async fn patch_role_invalid_role_returns_400() {
        let state = users_state().await;
        let app = users_router(state);

        let resp = app
            .oneshot(patch_role_req("any-id", "superuser", admin_claims()))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        let body = body_json(resp).await;
        assert_eq!(body["error"]["type"], "invalid_role");
        assert_eq!(
            body["error"]["message"],
            "role must be one of admin, team-lead, member, viewer"
        );
    }

    #[tokio::test]
    async fn patch_role_nonexistent_user_returns_404() {
        let state = users_state().await;
        let app = users_router(state);

        let resp = app
            .oneshot(patch_role_req("no-such-user", "viewer", admin_claims()))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::NOT_FOUND);
        let body = body_json(resp).await;
        assert_eq!(body["error"]["type"], "not_found");
    }

    #[tokio::test]
    async fn patch_role_non_admin_returns_403() {
        let state = users_state().await;
        let pool = state.storage.as_ref().unwrap().pool().as_pool();
        let user = UserStore::create_user(
            pool,
            "member-call@example.com",
            None,
            "Member Caller",
            "member",
            "password",
        )
        .await
        .expect("create user");

        let app = users_router(state);
        let resp = app
            .oneshot(patch_role_req(
                &user.id,
                "admin",
                claims_with_role("member"),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);
        let body = body_json(resp).await;
        assert_eq!(body["error"]["type"], "authorization_error");
    }
}
