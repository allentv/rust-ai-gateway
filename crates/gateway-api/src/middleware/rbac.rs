//! RBAC role-enforcement middleware (wave-3 `rbac-api` agent implements this file).
//!
//! Enforces [`gateway_core::rbac`] route→role rules for user-principal
//! (JWT/SSO `Claims`) requests. Requests without a `Claims` extension
//! (API-key auth) pass through unchanged — RBAC must never silently tighten
//! API-key behavior.

use std::str::FromStr;
use std::sync::Arc;

use axum::extract::{Extension, Request};
use axum::http::StatusCode;
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

use gateway_core::auth::jwt::Claims;
use gateway_core::rbac::{Role, authorize, required_role};

use crate::AppState;

fn forbidden_response(message: String) -> Response {
    (
        StatusCode::FORBIDDEN,
        axum::Json(serde_json::json!({
            "error": { "type": "forbidden", "message": message }
        })),
    )
        .into_response()
}

/// Authorize user-principal requests against the gateway RBAC route map.
///
/// Requests without a `Claims` extension (API-key auth) are passed through
/// to `next` untouched. JWT/SSO requests are checked with the role carried
/// in the token; an unrecognized role or a role below the route's required
/// role yields a 403 `{"error":{"type":"forbidden",...}}` response.
pub(crate) async fn rbac(Extension(_state): Extension<Arc<AppState>>, request: Request, next: Next) -> Response {
    let Some(claims) = request.extensions().get::<Claims>().cloned() else {
        return next.run(request).await;
    };

    let Ok(role) = Role::from_str(&claims.role) else {
        return forbidden_response("role in token is not a known gateway role".to_string());
    };

    let method = request.method().as_str();
    let path = request.uri().path();

    let Some(_required) = required_role(method, path) else {
        // Public route — no role check needed.
        return next.run(request).await;
    };

    match authorize(&role, method, path) {
        Ok(()) => next.run(request).await,
        Err(_) => forbidden_response(format!(
            "role '{}' is not permitted to {} {}",
            claims.role, method, path
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use axum::Router;
    use axum::body::Body;
    use axum::http::Method;
    use axum::routing::{delete, get, post};
    use tower::ServiceExt;

    use crate::handlers::tests::{make_state, test_config};

    fn claims(role: &str) -> Claims {
        Claims {
            sub: "user-1".to_string(),
            role: role.to_string(),
            exp: 4_102_444_800, // 2100-01-01, far future
        }
    }

    fn rbac_router(state: Arc<AppState>) -> Router {
        Router::new()
            .route("/v1/models", get(|| async { "ok" }))
            .route("/v1/cache", delete(|| async { "ok" }))
            .route("/v1/users", get(|| async { "ok" }))
            .route("/v1/audit", get(|| async { "ok" }))
            .layer(axum::middleware::from_fn_with_state(state.clone(), rbac))
            .layer(Extension(state))
    }

    fn request(method: Method, uri: &str, with_claims: Option<Claims>) -> Request {
        let mut req = Request::builder()
            .method(method)
            .uri(uri)
            .body(Body::empty())
            .unwrap();
        if let Some(c) = with_claims {
            req.extensions_mut().insert(c);
        }
        req
    }

    #[tokio::test]
    async fn no_claims_passes_through_unchanged() {
        let state = make_state(&test_config()).await;
        let app = rbac_router(state);

        let resp = app
            .oneshot(request(Method::GET, "/v1/models", None))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn viewer_can_read_models() {
        let state = make_state(&test_config()).await;
        let app = rbac_router(state);

        let resp = app
            .oneshot(request(Method::GET, "/v1/models", Some(claims("viewer"))))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn viewer_cannot_delete_cache() {
        let state = make_state(&test_config()).await;
        let app = rbac_router(state);

        let resp = app
            .oneshot(request(Method::DELETE, "/v1/cache", Some(claims("viewer"))))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);

        let body = crate::handlers::tests::body_json(resp).await;
        assert_eq!(body["error"]["type"], "forbidden");
    }

    #[tokio::test]
    async fn admin_can_delete_cache() {
        let state = make_state(&test_config()).await;
        let app = rbac_router(state);

        let resp = app
            .oneshot(request(Method::DELETE, "/v1/cache", Some(claims("admin"))))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn member_cannot_list_users() {
        let state = make_state(&test_config()).await;
        let app = rbac_router(state);

        let resp = app
            .oneshot(request(Method::GET, "/v1/users", Some(claims("member"))))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);

        let body = crate::handlers::tests::body_json(resp).await;
        assert_eq!(body["error"]["type"], "forbidden");
        assert!(
            body["error"]["message"]
                .as_str()
                .unwrap()
                .contains("GET /v1/users"),
            "message should name the method and path: {}",
            body["error"]["message"]
        );
    }

    #[tokio::test]
    async fn unknown_role_in_token_is_forbidden() {
        let state = make_state(&test_config()).await;
        let app = rbac_router(state);

        let resp = app
            .oneshot(request(
                Method::GET,
                "/v1/models",
                Some(claims("superuser")),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::FORBIDDEN);

        let body = crate::handlers::tests::body_json(resp).await;
        assert_eq!(body["error"]["type"], "forbidden");
        assert_eq!(
            body["error"]["message"],
            "role in token is not a known gateway role"
        );
    }

    #[tokio::test]
    async fn team_lead_can_read_audit() {
        // ROUTE_MAP: GET /v1/audit requires TeamLead (gateway-core ground truth).
        let state = make_state(&test_config()).await;
        let app = rbac_router(state);

        let resp = app
            .oneshot(request(Method::GET, "/v1/audit", Some(claims("team-lead"))))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }

    #[tokio::test]
    async fn public_route_needs_no_role() {
        // POST /v1/auth/login is public in ROUTE_MAP — a known low-privilege
        // role passes a public route untouched.
        let state = make_state(&test_config()).await;
        let app = Router::new()
            .route("/v1/auth/login", post(|| async { "ok" }))
            .layer(axum::middleware::from_fn_with_state(state.clone(), rbac))
            .layer(Extension(state));

        let resp = app
            .oneshot(request(
                Method::POST,
                "/v1/auth/login",
                Some(claims("member")),
            ))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
    }
}
