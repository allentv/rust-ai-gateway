//! SSO bearer-token middleware.
//!
//! When an [`SsoService`] is configured, requests carrying a non-API-key
//! `Authorization: Bearer` token have it validated as an OIDC bearer token.
//! On success the local user is provisioned/merged, SSO attributes and
//! group-mapped teams/role are stored, and JWT [`Claims`] are inserted into
//! the request extensions for downstream auth/RBAC. API keys (`sk-`/`gw_`
//! prefixes) and non-bearer credentials pass through untouched.

use axum::Json;
use axum::extract::{Extension, Request};
use axum::http::{StatusCode, header::AUTHORIZATION};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use std::sync::Arc;

use gateway_core::auth::jwt::Claims;
use gateway_core::sso::SsoError;
use gateway_core::user_store::UserStore;

use crate::AppState;

/// Validate an SSO bearer token, provision the user, and inject [`Claims`].
///
/// Passes the request through unchanged when SSO is not configured, when the
/// request carries no `Bearer` credential, or when the token is an API key
/// (`sk-`/`gw_` prefix — handled by API-key auth downstream).
pub(crate) async fn sso_bearer(
    Extension(state): Extension<Arc<AppState>>,
    mut request: Request,
    next: Next,
) -> Response {
    let Some(service) = state.sso.clone() else {
        return next.run(request).await;
    };

    let Some(token) = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|h| h.to_str().ok())
        .and_then(|h| h.strip_prefix("Bearer "))
        .map(str::to_string)
    else {
        return next.run(request).await;
    };

    if token.starts_with("sk-") || token.starts_with("gw_") {
        return next.run(request).await;
    }

    let identity = match service.validate_bearer(&token).await {
        Ok(identity) => identity,
        Err(err) => return sso_auth_error_response(&err),
    };

    let Some(pool) = state
        .storage
        .as_ref()
        .map(|backend| backend.pool().as_pool())
    else {
        return storage_error_response("Storage backend unavailable");
    };

    let email = identity
        .email
        .clone()
        .unwrap_or_else(|| identity.sub.clone());
    let sso_idp = sso_idp_label(&state);

    let user = match UserStore::merge_or_create_sso_user(
        pool,
        &email,
        identity.name.as_deref().unwrap_or(""),
        &identity.sub,
        &sso_idp,
    )
    .await
    {
        Ok(user) => user,
        Err(err) => {
            tracing::error!(error = %err, email = %email, "SSO user merge/create failed");
            return storage_error_response("Failed to provision SSO user");
        }
    };

    let mapped = service.apply_group_mapping(&identity);

    let mut attrs = identity.extra.clone();
    attrs.extend(
        mapped
            .attributes
            .iter()
            .map(|(k, v)| (k.clone(), v.clone())),
    );
    let attrs_json = if attrs.is_empty() {
        None
    } else {
        Some(serde_json::to_string(&attrs).unwrap_or_else(|_| "{}".to_string()))
    };
    if let Err(err) = UserStore::set_sso_attributes(
        pool,
        &user.id,
        identity.department.as_deref(),
        identity.job_title.as_deref(),
        attrs_json.as_deref(),
    )
    .await
    {
        tracing::error!(error = %err, user_id = %user.id, "SSO attribute update failed");
        return storage_error_response("Failed to store SSO attributes");
    }

    // Group mapping wins on every SSO login: always rewrite role + teams.
    let teams_json = serde_json::to_string(&mapped.teams).unwrap_or_else(|_| "[]".to_string());
    let user = match UserStore::update_user(
        pool,
        &user.id,
        None,
        None,
        Some(&mapped.role),
        Some(&teams_json),
        None,
        None,
    )
    .await
    {
        Ok(Some(user)) => user,
        Ok(None) => {
            tracing::error!(user_id = %user.id, "SSO user disappeared during provisioning");
            return storage_error_response("SSO user not found after provisioning");
        }
        Err(err) => {
            tracing::error!(error = %err, user_id = %user.id, "SSO user update failed");
            return storage_error_response("Failed to update SSO user");
        }
    };

    let claims = Claims {
        sub: user.id.clone(),
        role: mapped.role.clone(),
        exp: usize::try_from(chrono::Utc::now().timestamp().max(0))
            .unwrap_or(usize::MAX)
            .saturating_add(24 * 3600),
    };
    request.extensions_mut().insert(claims);

    next.run(request).await
}

/// IdP label stored on the user: OIDC issuer URL, else SAML entity ID, else `"sso"`.
fn sso_idp_label(state: &AppState) -> String {
    state
        .config
        .auth
        .sso
        .as_ref()
        .and_then(|cfg| {
            cfg.issuer_url
                .clone()
                .or_else(|| cfg.saml.as_ref().and_then(|s| s.entity_id.clone()))
        })
        .unwrap_or_else(|| "sso".to_string())
}

/// 401 response for any SSO validation failure. Variant details are included;
/// configuration/secret values are never echoed.
fn sso_auth_error_response(err: &SsoError) -> Response {
    let message = match err {
        SsoError::Expired => "SSO token expired".to_string(),
        SsoError::DiscoveryFailure(detail)
        | SsoError::InvalidToken(detail)
        | SsoError::SignatureInvalid(detail)
        | SsoError::AssertionInvalid(detail)
        | SsoError::ConfigInvalid(detail) => format!("SSO token invalid: {detail}"),
        other => format!("SSO token invalid: {other}"),
    };
    (
        StatusCode::UNAUTHORIZED,
        Json(serde_json::json!({
            "error": { "type": "authentication_error", "message": message }
        })),
    )
        .into_response()
}

fn storage_error_response(message: &str) -> Response {
    (
        StatusCode::SERVICE_UNAVAILABLE,
        Json(serde_json::json!({
            "error": { "type": "storage_error", "message": message }
        })),
    )
        .into_response()
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, header};
    use axum::routing::get;
    use gateway_config::schema::{
        SamlConfig, SsoAttributeMapping, SsoConfig, SsoCustomAttribute, SsoGroupMapping, StorageConfig,
    };
    use gateway_core::sso::SsoService;
    use gateway_core::storage::{StorageBackend, StorageFactory};
    use tower::ServiceExt;

    use crate::handlers::tests::{EnterpriseStateOpts, body_json, enterprise_state, make_state, test_config};

    const FIXTURE_CERT: &str =
        include_str!("../../../../openspec/changes/enterprise-gateway/fixtures/test-rsa-cert.pem");
    /// RS256 token signed by `fixtures/test-rsa-key.pem` (kid `fixture`),
    /// precomputed so tests stay hermetic (gateway-api has no signing crate).
    /// Claims: sub `sso-user-1`, iss `https://idp.example.com`, aud
    /// `gw-client`, exp 4102444800 (year 2100), email/name/groups/department/
    /// job_title/`custom:team`. Regenerate:
    /// `H=$(printf '{"alg":"RS256","typ":"JWT","kid":"fixture"}' | openssl base64 -A | tr '+/' '-_' | tr -d '=')`
    /// `P=$(printf '%s' '<payload json>' | openssl base64 -A | tr '+/' '-_' | tr -d '=')`
    /// `S=$(printf '%s' "$H.$P" | openssl dgst -sha256 -sign fixtures/test-rsa-key.pem | openssl base64 -A | tr '+/' '-_' | tr -d '=')`
    const FIXTURE_TOKEN: &str = "eyJhbGciOiJSUzI1NiIsInR5cCI6IkpXVCIsImtpZCI6ImZpeHR1cmUifQ.eyJzdWIiOiJzc28tdXNlci0xIiwiaXNzIjoiaHR0cHM6Ly9pZHAuZXhhbXBsZS5jb20iLCJhdWQiOiJndy1jbGllbnQiLCJleHAiOjQxMDI0NDQ4MDAsImVtYWlsIjoiYWxpY2VAZXhhbXBsZS5jb20iLCJuYW1lIjoiQWxpY2UgRXhhbXBsZSIsImdyb3VwcyI6WyJFbmdpbmVlcmluZyJdLCJkZXBhcnRtZW50IjoiUiZEIiwiam9iX3RpdGxlIjoiRW5naW5lZXIiLCJjdXN0b206dGVhbSI6InRlYW0tNDIifQ.grZPfJO-uF3V5DvBduknqBwByyu24ZoosEZZ7rTJtS98mk5fKnXsJhP5zcEmkxSdxQCOkTQWdjAPYLJJVPG4mQhDZhhCcdDk6FSCr_ZF42eQ_-IRqWwswzkJRnqJrvJUPZIJwEyWQS3Z9ME6k-6O7L1VDB6wNP91y-LIanR4MPF-8F5RGvIVsN9KI5HZb24IKItMAndsGj0xGDTDzw33l2ctolMZ6vefQ7FE6TSZkVOd6grp4Gxylqc0C5sWWXOVpeSGV3-ltcDBKK4JsT3RCmQ0lBGtSIK01Wyhv0z7G3SnnDFdektT4e7WI7LkfVvgC_bA_oyqkaiHEhd2Flaqcg";
    /// JWKS whose `fixture` key matches `fixtures/test-rsa-cert.pem`
    /// (`n` = base64url modulus, `e` = 65537).
    const FIXTURE_JWKS: &str = r#"{"keys":[{"kty":"RSA","kid":"fixture","n":"pRIC7xMVqmhJoCK0S0PsOM1o1BjfbNKuUeeR02xidlC8im3PXt69QK4EqAD9QURl34Q1Tim7DW-JAC7FWLuw3QKub5j_1PD3Xd4L0HVX7C6RKDTRQqHQ8ElxATedU8cRFeYYKdy9Emfw63p-QDPrkh04HEgQrfW-D2CdyFO7nnVtHbXg2fpn9OEcXKW6imBjTbd0961a8A0qXsXdDyS7Ki6iwXLjEV1ciFQHqGzIw5SV1f0h4JKKWdEIJtDqaiVgHO74_dIYty2UbymyVwHnXt_uijDxqncKGbzOnSFNwTEMpi3V6W2SANVhXnsEn43FbZeV7c1teK-qSAoucwGt_Q","e":"AQAB"}]}"#;

    fn saml_only_config() -> SsoConfig {
        SsoConfig {
            enabled: true,
            issuer_url: None,
            saml: Some(SamlConfig {
                certificate: Some(FIXTURE_CERT.to_string()),
                entity_id: Some("urn:gateway:sp".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    fn oidc_e2e_config(jwks_uri: String) -> SsoConfig {
        SsoConfig {
            enabled: true,
            issuer_url: Some("https://idp.example.com".to_string()),
            client_id: Some("gw-client".to_string()),
            redirect_uri: Some("https://gateway.local/v1/sso/callback".to_string()),
            jwks_uri: Some(jwks_uri),
            attribute_mapping: Some(SsoAttributeMapping {
                custom: vec![SsoCustomAttribute {
                    sso_claim: "custom:team".to_string(),
                    gateway_attribute: "team_id".to_string(),
                }],
                ..Default::default()
            }),
            group_mapping: vec![SsoGroupMapping {
                sso_group: "Engineering".to_string(),
                gateway_team: "engineering".to_string(),
                role: "team-lead".to_string(),
            }],
            default_role: "viewer".to_string(),
            ..Default::default()
        }
    }

    /// Start a one-route server exposing the fixture JWKS; returns its `/jwks` URL.
    async fn start_jwks_server() -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let jwks: serde_json::Value = serde_json::from_str(FIXTURE_JWKS).unwrap();
        let app = axum::Router::new().route(
            "/jwks",
            get(move || {
                let jwks = jwks.clone();
                async move { Json(jwks) }
            }),
        );
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        format!("http://{addr}/jwks")
    }

    async fn sqlite_storage() -> Arc<dyn StorageBackend> {
        let backend = StorageFactory::create(&StorageConfig {
            backend: "sqlite".into(),
            database_url: None,
            database_path: ":memory:".into(),
            max_connections: 1,
        })
        .await
        .unwrap();
        backend.run_migrations().await.unwrap();
        backend
    }

    async fn echo(request: Request<Body>) -> Json<serde_json::Value> {
        let claims = request.extensions().get::<Claims>().cloned();
        Json(serde_json::json!({ "ok": true, "claims": claims }))
    }

    fn app(state: Arc<AppState>) -> axum::Router {
        axum::Router::new()
            .route("/test", get(echo))
            .layer(axum::middleware::from_fn(sso_bearer))
            .layer(axum::extract::Extension(state))
    }

    fn bearer_request(token: &str) -> Request<Body> {
        Request::builder()
            .uri("/test")
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap()
    }

    #[tokio::test]
    async fn sso_disabled_passes_through_to_handler() {
        let state = make_state(&test_config()).await;
        let app = app(state);
        let resp = app.oneshot(bearer_request("opaque-token")).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = body_json(resp).await;
        assert_eq!(body["ok"], true);
        assert!(body["claims"].is_null(), "no claims without SSO");
    }

    #[tokio::test]
    async fn non_bearer_and_api_key_tokens_pass_through() {
        let mut config = test_config();
        config.auth.sso = Some(saml_only_config());
        let service = SsoService::new(config.auth.sso.as_ref().unwrap()).unwrap();
        let state = enterprise_state(
            &config,
            EnterpriseStateOpts {
                sso: Some(Arc::new(service)),
                ..Default::default()
            },
        )
        .await;
        let app = app(state);
        for auth in [
            None,
            Some("Basic dXNlcjpwYXNz"),
            Some("Bearer sk-test-key"),
            Some("Bearer gw_test_key"),
        ] {
            let mut builder = Request::builder().uri("/test");
            if let Some(value) = auth {
                builder = builder.header(header::AUTHORIZATION, value);
            }
            let resp = app
                .clone()
                .oneshot(builder.body(Body::empty()).unwrap())
                .await
                .unwrap();
            assert_eq!(resp.status(), StatusCode::OK, "auth={auth:?}");
        }
    }

    #[tokio::test]
    async fn saml_only_bearer_token_is_rejected_with_401() {
        let mut config = test_config();
        config.auth.sso = Some(saml_only_config());
        let service = SsoService::new(config.auth.sso.as_ref().unwrap()).unwrap();
        let state = enterprise_state(
            &config,
            EnterpriseStateOpts {
                sso: Some(Arc::new(service)),
                ..Default::default()
            },
        )
        .await;
        let app = app(state);
        let resp = app
            .oneshot(bearer_request("some-oidc-token"))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
        let body = body_json(resp).await;
        assert_eq!(body["error"]["type"], "authentication_error");
        let message = body["error"]["message"].as_str().unwrap();
        assert!(message.starts_with("SSO token invalid"), "got {message}");
        assert!(message.contains("SAML only"), "got {message}");
    }

    #[tokio::test]
    async fn valid_token_without_storage_returns_503() {
        let config = oidc_e2e_config(start_jwks_server().await);
        let service = SsoService::new(&config).unwrap();
        let mut cfg = test_config();
        cfg.auth.sso = Some(config);
        let state = enterprise_state(
            &cfg,
            EnterpriseStateOpts {
                sso: Some(Arc::new(service)),
                ..Default::default()
            },
        )
        .await;
        let app = app(state);
        let resp = app.oneshot(bearer_request(FIXTURE_TOKEN)).await.unwrap();
        assert_eq!(resp.status(), StatusCode::SERVICE_UNAVAILABLE);
        let body = body_json(resp).await;
        assert_eq!(body["error"]["type"], "storage_error");
    }

    #[tokio::test]
    async fn fixture_bearer_token_provisions_user_and_inserts_claims() {
        let config = oidc_e2e_config(start_jwks_server().await);
        let service = SsoService::new(&config).unwrap();
        let mut cfg = test_config();
        cfg.auth.sso = Some(config);
        let storage = sqlite_storage().await;
        let state = enterprise_state(
            &cfg,
            EnterpriseStateOpts {
                sso: Some(Arc::new(service)),
                storage: Some(storage),
                ..Default::default()
            },
        )
        .await;
        let app = app(state.clone());
        let resp = app.oneshot(bearer_request(FIXTURE_TOKEN)).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = body_json(resp).await;
        let user_id = body["claims"]["sub"].as_str().unwrap().to_string();
        assert_eq!(body["claims"]["role"], "team-lead");

        let pool = state.storage.as_ref().unwrap().pool().as_pool();
        let user = UserStore::get_user(pool, &user_id).await.unwrap().unwrap();
        assert_eq!(user.email, "alice@example.com");
        assert_eq!(user.display_name, "Alice Example");
        assert_eq!(user.role, "team-lead");
        assert_eq!(user.team_ids, r#"["engineering"]"#);
        assert_eq!(user.department.as_deref(), Some("R&D"));
        assert_eq!(user.job_title.as_deref(), Some("Engineer"));
        assert_eq!(user.sso_subject.as_deref(), Some("sso-user-1"));
        assert_eq!(user.sso_idp.as_deref(), Some("https://idp.example.com"));
        assert_eq!(user.auth_method, "sso");
        let attrs: serde_json::Value = serde_json::from_str(user.sso_attributes.as_deref().unwrap()).unwrap();
        assert_eq!(attrs["team_id"], "team-42");
    }
}
