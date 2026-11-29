use axum::Json;
use axum::extract::{Extension, Request};
use axum::http::{StatusCode, header::AUTHORIZATION};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use std::sync::Arc;

use gateway_events::types::GatewayEvent;

use super::RequestId;
use crate::AppState;

/// Require a valid API key or JWT session token for all routes except
/// liveness/readiness probes, login endpoint, and static UI files.
///
/// Generates a unique `request_id` and stores it in request extensions for
/// downstream middlewares. Publishes a `RequestReceived` event.
pub(crate) async fn auth(Extension(state): Extension<Arc<AppState>>, mut request: Request, next: Next) -> Response {
    let request_id = uuid::Uuid::new_v4().to_string();

    state.event_bus.publish(GatewayEvent::RequestReceived {
        request_id: request_id.clone(),
        context: gateway_events::types::EventContext {
            event_type: gateway_events::types::EventType::RequestReceived,
            timestamp: chrono::Utc::now(),
            trace_id: request_id.clone(),
            metadata: std::collections::HashMap::new(),
        },
    });

    // Store request_id in extensions for downstream middlewares.
    request.extensions_mut().insert(RequestId(request_id));

    let path = request.uri().path();
    // Public routes: liveness/readiness, login, invitation accept, UI static files
    if path == "/health"
        || path == "/ready"
        || path == "/v1/auth/login"
        || path == "/v1/sso/login"
        || path == "/v1/sso/callback"
        || path == "/saml/acs"
        || path.ends_with("/accept")
        || path == "/ui"
        || path.starts_with("/ui/")
    {
        return next.run(request).await;
    }

    // Extract auth header as owned String to avoid borrow conflicts.
    let auth_header: Option<String> = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .map(|s| s.to_owned());

    // ── 1. Try API key authentication ──────────────────────────────────
    let api_key_ok = if let Some(ks) = &state.key_store {
        if let Some(header) = &auth_header {
            // Accept both `Authorization: Bearer <key>` and the raw key value,
            // matching the AuthManager branch (storage disabled) which strips
            // the prefix itself.
            let key = header.strip_prefix("Bearer ").unwrap_or(header);
            match ks.validate_key(key).await {
                Ok(Some((id, label))) => {
                    request
                        .extensions_mut()
                        .insert(gateway_core::middleware::ValidatedApiKey { key_id: id, label });
                    true
                }
                _ => false,
            }
        } else if !state.config.auth.required {
            // No key provided but auth not required — pass through.
            true
        } else {
            false
        }
    } else if let Some(am) = &state.auth_manager {
        if let Some(header) = &auth_header {
            match am.validate_api_key(Some(header)) {
                Ok(Some(validated)) => {
                    request.extensions_mut().insert(validated);
                    true
                }
                _ => false,
            }
        } else {
            false
        }
    } else {
        // Legacy AuthValidator fallback.
        if let Some(header) = &auth_header {
            match state
                .auth
                .read()
                .await
                .validate_api_key(Some(header.as_str()))
            {
                Ok(Some(validated)) => {
                    request.extensions_mut().insert(validated);
                    true
                }
                _ => false,
            }
        } else {
            false
        }
    };

    // ── 2. Try JWT Bearer token ───────────────────────────────────────
    if !api_key_ok
        && let Some(header) = &auth_header
        && let Some(token) = header.strip_prefix("Bearer ")
        && !token.starts_with("sk-")
        && !token.starts_with("gw_")
        && let Some(jwt) = &state.jwt
    {
        match jwt.validate_token(token) {
            Ok(claims) => {
                request.extensions_mut().insert(claims);
                return next.run(request).await;
            }
            Err(e) => {
                tracing::debug!("JWT validation failed: {e}");
            }
        }
    }

    // ── 3. SSO bearer token (OIDC/SAML) ──────────────────────────────
    // Delegated to the SSO middleware: validates the bearer via the SSO
    // service, provisions/updates the user, applies group mapping, and
    // inserts Claims on success — or returns its own 401.
    if !api_key_ok
        && state.sso.is_some()
        && let Some(header) = &auth_header
        && let Some(token) = header.strip_prefix("Bearer ")
        && !token.starts_with("sk-")
        && !token.starts_with("gw_")
    {
        return super::sso::sso_bearer(Extension(state.clone()), request, next).await;
    }

    // ── 4. All auth methods failed ─────────────────────────────────────
    if api_key_ok {
        return next.run(request).await;
    }

    tracing::warn!("Auth failed: no valid API key or JWT token");
    state.instruments.error_count.add(
        1,
        &[
            opentelemetry::KeyValue::new("error_type", "auth_failure"),
            opentelemetry::KeyValue::new("path", request.uri().path().to_string()),
        ],
    );
    let body = Json(
        serde_json::json!({ "error": { "type": "authentication_error", "message": "No valid API key or JWT token provided" } }),
    );
    (StatusCode::UNAUTHORIZED, body).into_response()
}
