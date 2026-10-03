//! SSO login (OIDC), OAuth callback, and SAML ACS handlers.
//!
//! - `GET /v1/sso/login` — build the IdP authorization URL (OIDC only).
//! - `GET /v1/sso/callback` — exchange the authorization code for an `id_token`,
//!   validate it, provision the user, and issue a local JWT.
//! - `POST /saml/acs` — validate a SAML HTTP-POST `SAMLResponse`, provision the
//!   user, and issue a local JWT (IdP-initiated flow).

use std::collections::HashMap;
use std::sync::Arc;

use axum::Json;
use axum::extract::{Extension, Form, Query};
use axum::http::StatusCode;
use gateway_config::schema::SsoConfig;
use gateway_core::sso::{MappedIdentity, SsoError, SsoIdentity, SsoService};
use gateway_core::storage::User;
use gateway_core::user_store::UserStore;

use crate::AppState;

type HandlerError = (StatusCode, Json<serde_json::Value>);

fn err_response(status: StatusCode, err_type: &str, message: impl Into<String>) -> HandlerError {
    (
        status,
        Json(serde_json::json!({ "error": { "type": err_type, "message": message.into() } })),
    )
}

fn sso_config(state: &AppState) -> Result<&SsoConfig, HandlerError> {
    state.config.auth.sso.as_ref().ok_or_else(|| {
        err_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "config_error",
            "SSO is not configured",
        )
    })
}

/// Provision (or merge) the local user for an SSO identity:
/// merge/create by email → group mapping → SSO attributes → role/team update.
/// Shared by the OIDC callback and SAML ACS handlers.
async fn provision(
    state: &Arc<AppState>,
    service: &SsoService,
    identity: SsoIdentity,
) -> Result<(User, MappedIdentity), HandlerError> {
    let backend = state.storage.as_ref().ok_or_else(|| {
        err_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "storage_error",
            "Storage backend unavailable",
        )
    })?;
    let pool = backend.pool().as_pool();

    let email = identity
        .email
        .clone()
        .unwrap_or_else(|| identity.sub.clone());
    let sso_idp = state
        .config
        .auth
        .sso
        .as_ref()
        .and_then(|cfg| {
            cfg.issuer_url
                .clone()
                .or_else(|| cfg.saml.as_ref().and_then(|s| s.entity_id.clone()))
        })
        .unwrap_or_else(|| "sso".to_string());

    let user = UserStore::merge_or_create_sso_user(
        pool,
        &email,
        identity.name.as_deref().unwrap_or(""),
        &identity.sub,
        &sso_idp,
    )
    .await
    .map_err(|err| {
        tracing::error!(error = %err, email = %email, "SSO user merge/create failed");
        err_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "storage_error",
            "Failed to provision SSO user",
        )
    })?;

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
    UserStore::set_sso_attributes(
        pool,
        &user.id,
        identity.department.as_deref(),
        identity.job_title.as_deref(),
        attrs_json.as_deref(),
    )
    .await
    .map_err(|err| {
        tracing::error!(error = %err, user_id = %user.id, "SSO attribute update failed");
        err_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "storage_error",
            "Failed to store SSO attributes",
        )
    })?;

    // Group mapping wins on every SSO login: always rewrite role + teams.
    let teams_json = serde_json::to_string(&mapped.teams).unwrap_or_else(|_| "[]".to_string());
    let user = UserStore::update_user(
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
    .map_err(|err| {
        tracing::error!(error = %err, user_id = %user.id, "SSO user update failed");
        err_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "storage_error",
            "Failed to update SSO user",
        )
    })?
    .ok_or_else(|| {
        err_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "storage_error",
            "SSO user not found after provisioning",
        )
    })?;

    Ok((user, mapped))
}

fn issue_local_jwt(state: &AppState, user_id: &str, role: &str) -> Result<String, HandlerError> {
    let jwt = state.jwt.as_ref().ok_or_else(|| {
        err_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "config_error",
            "Local JWT manager is not configured",
        )
    })?;
    jwt.generate_token(user_id, role).map_err(|err| {
        tracing::error!(error = %err, "failed to issue local JWT for SSO user");
        err_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "token_error",
            "Failed to issue session token",
        )
    })
}

fn success_response(user: &User, mapped: &MappedIdentity, token: String) -> Json<serde_json::Value> {
    Json(serde_json::json!({
        "token": token,
        "role": mapped.role,
        "user": {
            "id": user.id,
            "email": user.email,
            "display_name": user.display_name,
        },
    }))
}

/// 401 for SSO validation failures; variant details included, no secrets echoed.
fn sso_validation_error(err: SsoError) -> HandlerError {
    let message = match err {
        SsoError::Expired => "SSO token expired".to_string(),
        SsoError::DiscoveryFailure(detail)
        | SsoError::InvalidToken(detail)
        | SsoError::SignatureInvalid(detail)
        | SsoError::AssertionInvalid(detail)
        | SsoError::ConfigInvalid(detail) => format!("SSO token invalid: {detail}"),
        other => format!("SSO token invalid: {other}"),
    };
    err_response(StatusCode::UNAUTHORIZED, "authentication_error", message)
}

/// GET /v1/sso/login — build the OIDC authorization URL.
pub async fn login(Extension(state): Extension<Arc<AppState>>) -> Result<Json<serde_json::Value>, HandlerError> {
    let config = sso_config(&state)?;

    if config.issuer_url.is_none() && config.saml.is_some() {
        return Err(err_response(
            StatusCode::BAD_REQUEST,
            "validation_error",
            "SAML SP-initiated login not supported; POST to /saml/acs",
        ));
    }

    let authorization_endpoint = config
        .authorization_endpoint
        .clone()
        .or_else(|| {
            config
                .issuer_url
                .as_ref()
                .map(|issuer| format!("{}/authorize", issuer.trim_end_matches('/')))
        })
        .ok_or_else(|| {
            err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "config_error",
                "SSO authorization endpoint is not configured (set authorization_endpoint or issuer_url)",
            )
        })?;

    let redirect_uri = config
        .redirect_uri
        .as_deref()
        .filter(|v| !v.is_empty())
        .ok_or_else(|| {
            err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "config_error",
                "SSO redirect_uri is not configured",
            )
        })?;

    let state_param = uuid::Uuid::new_v4().to_string();
    let mut url = reqwest::Url::parse(&authorization_endpoint).map_err(|err| {
        err_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            "config_error",
            format!("SSO authorization endpoint is invalid: {err}"),
        )
    })?;
    url.query_pairs_mut()
        .append_pair("client_id", config.client_id.as_deref().unwrap_or(""))
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("scope", &config.scopes.join(" "))
        .append_pair("response_type", "code")
        .append_pair("state", &state_param);

    Ok(Json(serde_json::json!({
        "authorization_url": url.to_string(),
        "state": state_param,
    })))
}

/// GET /v1/sso/callback?code=&state= — exchange the authorization code,
/// validate the `id_token`, provision the user, issue a local JWT.
pub async fn callback(
    Extension(state): Extension<Arc<AppState>>,
    Query(params): Query<HashMap<String, String>>,
) -> Result<Json<serde_json::Value>, HandlerError> {
    let code = params
        .get("code")
        .filter(|c| !c.is_empty())
        .ok_or_else(|| {
            err_response(
                StatusCode::BAD_REQUEST,
                "validation_error",
                "Missing authorization code",
            )
        })?;

    let config = sso_config(&state)?;
    let token_endpoint = config
        .token_endpoint
        .clone()
        .or_else(|| {
            config
                .issuer_url
                .as_ref()
                .map(|issuer| format!("{}/token", issuer.trim_end_matches('/')))
        })
        .ok_or_else(|| {
            err_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                "config_error",
                "SSO token endpoint is not configured (set token_endpoint or issuer_url)",
            )
        })?;

    let service = state.sso.as_deref().ok_or_else(|| {
        err_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "config_error",
            "SSO service is not configured",
        )
    })?;
    if state.jwt.is_none() {
        return Err(err_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "config_error",
            "Local JWT manager is not configured",
        ));
    }

    let response = reqwest::Client::new()
        .post(&token_endpoint)
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", config.redirect_uri.as_deref().unwrap_or("")),
            ("client_id", config.client_id.as_deref().unwrap_or("")),
            (
                "client_secret",
                config.client_secret.as_deref().unwrap_or(""),
            ),
        ])
        .send()
        .await
        .map_err(|err| {
            tracing::warn!(error = %err, endpoint = %token_endpoint, "OIDC token exchange request failed");
            err_response(
                StatusCode::BAD_GATEWAY,
                "upstream_error",
                format!("OIDC token exchange failed: {err}"),
            )
        })?;

    if !response.status().is_success() {
        let status = response.status().as_u16();
        return Err(err_response(
            StatusCode::UNAUTHORIZED,
            "authentication_error",
            format!("OIDC token exchange failed: HTTP {status}"),
        ));
    }

    let body: serde_json::Value = response.json().await.map_err(|err| {
        err_response(
            StatusCode::UNAUTHORIZED,
            "authentication_error",
            format!("OIDC token exchange failed: invalid JSON response: {err}"),
        )
    })?;
    let id_token = body
        .get("id_token")
        .and_then(|v| v.as_str())
        .ok_or_else(|| {
            err_response(
                StatusCode::UNAUTHORIZED,
                "authentication_error",
                "OIDC token exchange failed: response missing id_token",
            )
        })?;

    let identity = service
        .validate_bearer(id_token)
        .await
        .map_err(sso_validation_error)?;
    let (user, mapped) = provision(&state, service, identity).await?;
    let token = issue_local_jwt(&state, &user.id, &mapped.role)?;
    Ok(success_response(&user, &mapped, token))
}

/// POST /saml/acs — SAML HTTP-POST assertion consumer service
/// (`gateway_core::sso::DEFAULT_SAML_ACS_URL` path `/saml/acs`).
pub async fn saml_acs(
    Extension(state): Extension<Arc<AppState>>,
    Form(form): Form<HashMap<String, String>>,
) -> Result<Json<serde_json::Value>, HandlerError> {
    let saml_response = form
        .get("SAMLResponse")
        .filter(|v| !v.is_empty())
        .ok_or_else(|| {
            err_response(
                StatusCode::BAD_REQUEST,
                "validation_error",
                "Missing SAMLResponse form field",
            )
        })?;

    let service = state.sso.as_deref().ok_or_else(|| {
        err_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "config_error",
            "SSO service is not configured",
        )
    })?;
    if state.jwt.is_none() {
        return Err(err_response(
            StatusCode::SERVICE_UNAVAILABLE,
            "config_error",
            "Local JWT manager is not configured",
        ));
    }

    let identity = service
        .validate_saml_response(saml_response)
        .map_err(sso_validation_error)?;
    let (user, mapped) = provision(&state, service, identity).await?;
    let token = issue_local_jwt(&state, &user.id, &mapped.role)?;
    Ok(success_response(&user, &mapped, token))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Request, header};
    use axum::routing::{get, post};
    use gateway_config::schema::{SamlConfig, SsoAttributeMapping, SsoCustomAttribute, SsoGroupMapping, StorageConfig};
    use gateway_core::auth::jwt::JwtManager;
    use gateway_core::storage::{StorageBackend, StorageFactory};
    use serde_json::Value;
    use tower::ServiceExt;

    use crate::handlers::tests::{EnterpriseStateOpts, body_json, enterprise_state, test_config};

    const FIXTURE_CERT: &str =
        include_str!("../../../../openspec/changes/enterprise-gateway/fixtures/test-rsa-cert.pem");
    /// See `middleware/sso.rs` tests for provenance/regeneration of these
    /// fixture-signed constants.
    const FIXTURE_TOKEN: &str = "eyJhbGciOiJSUzI1NiIsInR5cCI6IkpXVCIsImtpZCI6ImZpeHR1cmUifQ.eyJzdWIiOiJzc28tdXNlci0xIiwiaXNzIjoiaHR0cHM6Ly9pZHAuZXhhbXBsZS5jb20iLCJhdWQiOiJndy1jbGllbnQiLCJleHAiOjQxMDI0NDQ4MDAsImVtYWlsIjoiYWxpY2VAZXhhbXBsZS5jb20iLCJuYW1lIjoiQWxpY2UgRXhhbXBsZSIsImdyb3VwcyI6WyJFbmdpbmVlcmluZyJdLCJkZXBhcnRtZW50IjoiUiZEIiwiam9iX3RpdGxlIjoiRW5naW5lZXIiLCJjdXN0b206dGVhbSI6InRlYW0tNDIifQ.grZPfJO-uF3V5DvBduknqBwByyu24ZoosEZZ7rTJtS98mk5fKnXsJhP5zcEmkxSdxQCOkTQWdjAPYLJJVPG4mQhDZhhCcdDk6FSCr_ZF42eQ_-IRqWwswzkJRnqJrvJUPZIJwEyWQS3Z9ME6k-6O7L1VDB6wNP91y-LIanR4MPF-8F5RGvIVsN9KI5HZb24IKItMAndsGj0xGDTDzw33l2ctolMZ6vefQ7FE6TSZkVOd6grp4Gxylqc0C5sWWXOVpeSGV3-ltcDBKK4JsT3RCmQ0lBGtSIK01Wyhv0z7G3SnnDFdektT4e7WI7LkfVvgC_bA_oyqkaiHEhd2Flaqcg";
    const FIXTURE_JWKS: &str = r#"{"keys":[{"kty":"RSA","kid":"fixture","n":"pRIC7xMVqmhJoCK0S0PsOM1o1BjfbNKuUeeR02xidlC8im3PXt69QK4EqAD9QURl34Q1Tim7DW-JAC7FWLuw3QKub5j_1PD3Xd4L0HVX7C6RKDTRQqHQ8ElxATedU8cRFeYYKdy9Emfw63p-QDPrkh04HEgQrfW-D2CdyFO7nnVtHbXg2fpn9OEcXKW6imBjTbd0961a8A0qXsXdDyS7Ki6iwXLjEV1ciFQHqGzIw5SV1f0h4JKKWdEIJtDqaiVgHO74_dIYty2UbymyVwHnXt_uijDxqncKGbzOnSFNwTEMpi3V6W2SANVhXnsEn43FbZeV7c1teK-qSAoucwGt_Q","e":"AQAB"}]}"#;

    fn oidc_config() -> SsoConfig {
        SsoConfig {
            enabled: true,
            issuer_url: Some("https://idp.example.com".to_string()),
            client_id: Some("gw-client".to_string()),
            client_secret: Some("gw-secret".to_string()),
            redirect_uri: Some("https://gateway.local/v1/sso/callback".to_string()),
            scopes: vec!["openid".to_string(), "email".to_string()],
            jwks_uri: Some("http://127.0.0.1:9/jwks".to_string()),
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

    fn saml_only_config() -> SsoConfig {
        SsoConfig {
            enabled: true,
            issuer_url: None,
            saml: Some(SamlConfig {
                sso_url: Some("https://idp.example.com/sso".to_string()),
                entity_id: Some("urn:gateway:sp".to_string()),
                certificate: Some(FIXTURE_CERT.to_string()),
                ..Default::default()
            }),
            ..Default::default()
        }
    }

    async fn state_with_sso(
        config: &SsoConfig,
        service: Option<SsoService>,
        storage: Option<Arc<dyn StorageBackend>>,
        jwt: Option<Arc<JwtManager>>,
    ) -> Arc<AppState> {
        let mut cfg = test_config();
        cfg.auth.sso = Some(config.clone());
        enterprise_state(
            &cfg,
            EnterpriseStateOpts {
                sso: service.map(Arc::new),
                storage,
                jwt,
                ..Default::default()
            },
        )
        .await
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

    /// State with `config` + a service built from it; optionally a local JWT manager.
    async fn state_with_service(config: &SsoConfig, jwt: bool) -> Arc<AppState> {
        let service = SsoService::new(config).unwrap();
        state_with_sso(
            config,
            Some(service),
            None,
            jwt.then(|| Arc::new(JwtManager::new(b"t", 24))),
        )
        .await
    }

    /// Storage-backed state for `provision()` tests (no `state.sso` — provision takes the service directly).
    async fn provision_state() -> (Arc<AppState>, SsoService) {
        let config = oidc_config();
        let service = SsoService::new(&config).unwrap();
        let mut cfg = test_config();
        cfg.auth.sso = Some(config);
        let storage = sqlite_storage().await;
        let state = enterprise_state(
            &cfg,
            EnterpriseStateOpts {
                storage: Some(storage),
                ..Default::default()
            },
        )
        .await;
        (state, service)
    }

    /// Mock IdP serving `/token` (returns `id_token` = fixture token) and `/jwks`.
    async fn start_mock_idp() -> String {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let token = FIXTURE_TOKEN.to_string();
        let jwks: Value = serde_json::from_str(FIXTURE_JWKS).unwrap();
        let app = axum::Router::new()
            .route(
                "/token",
                post(move || {
                    let token = token.clone();
                    async move { Json(serde_json::json!({ "id_token": token })) }
                }),
            )
            .route(
                "/jwks",
                get(move || {
                    let jwks = jwks.clone();
                    async move { Json(jwks) }
                }),
            );
        tokio::spawn(async move {
            axum::serve(listener, app).await.unwrap();
        });
        format!("http://{addr}")
    }

    fn app(state: Arc<AppState>) -> axum::Router {
        axum::Router::new()
            .route("/v1/sso/login", get(login))
            .route("/v1/sso/callback", get(callback))
            .route("/saml/acs", post(saml_acs))
            .layer(axum::extract::Extension(state))
    }

    fn get_req(uri: &str) -> Request<Body> {
        Request::builder().uri(uri).body(Body::empty()).unwrap()
    }

    fn post_form(uri: &str, body: &str) -> Request<Body> {
        Request::builder()
            .method("POST")
            .uri(uri)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .body(Body::from(body.to_string()))
            .unwrap()
    }

    fn identity(sub: &str, email: &str, groups: &[&str]) -> SsoIdentity {
        SsoIdentity {
            sub: sub.to_string(),
            email: Some(email.to_string()),
            name: Some("Alice Example".to_string()),
            groups: groups.iter().map(|g| g.to_string()).collect(),
            department: Some("R&D".to_string()),
            job_title: Some("Engineer".to_string()),
            extra: HashMap::from([("team_id".to_string(), "team-42".to_string())]),
        }
    }

    #[tokio::test]
    async fn login_saml_only_returns_400() {
        let state = state_with_sso(&saml_only_config(), None, None, None).await;
        let resp = app(state).oneshot(get_req("/v1/sso/login")).await.unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        let body = body_json(resp).await;
        assert_eq!(body["error"]["type"], "validation_error");
        assert!(
            body["error"]["message"].as_str().unwrap().contains("SAML"),
            "got {}",
            body["error"]["message"]
        );
    }

    #[tokio::test]
    async fn login_oidc_builds_authorization_url() {
        let state = state_with_sso(&oidc_config(), None, None, None).await;
        let resp = app(state).oneshot(get_req("/v1/sso/login")).await.unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = body_json(resp).await;
        let url = body["authorization_url"].as_str().unwrap();
        assert!(
            url.starts_with("https://idp.example.com/authorize?"),
            "got {url}"
        );
        assert!(url.contains("client_id=gw-client"), "got {url}");
        assert!(url.contains("response_type=code"), "got {url}");
        assert!(url.contains("scope=openid+email"), "got {url}");
        assert!(url.contains("redirect_uri="), "got {url}");
        let state_param = body["state"].as_str().unwrap();
        assert!(!state_param.is_empty());
        assert!(url.contains(&format!("state={state_param}")), "got {url}");
    }

    #[tokio::test]
    async fn login_missing_config_returns_500() {
        let mut no_redirect = oidc_config();
        no_redirect.redirect_uri = None;
        let state = state_with_sso(&no_redirect, None, None, None).await;
        let resp = app(state).oneshot(get_req("/v1/sso/login")).await.unwrap();
        assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body_json(resp).await["error"]["type"], "config_error");

        let mut no_endpoints = oidc_config();
        no_endpoints.issuer_url = None;
        no_endpoints.authorization_endpoint = None;
        let state = state_with_sso(&no_endpoints, None, None, None).await;
        let resp = app(state).oneshot(get_req("/v1/sso/login")).await.unwrap();
        assert_eq!(resp.status(), StatusCode::INTERNAL_SERVER_ERROR);
        assert_eq!(body_json(resp).await["error"]["type"], "config_error");
    }

    #[tokio::test]
    async fn callback_missing_code_returns_400() {
        let config = oidc_config();
        let state = state_with_service(&config, true).await;
        let resp = app(state)
            .oneshot(get_req("/v1/sso/callback"))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        let body = body_json(resp).await;
        assert_eq!(body["error"]["type"], "validation_error");
    }

    #[tokio::test]
    async fn callback_exchange_transport_error_returns_502() {
        let mut config = oidc_config();
        config.token_endpoint = Some("http://127.0.0.1:9/token".to_string());
        let state = state_with_service(&config, true).await;
        let resp = app(state)
            .oneshot(get_req("/v1/sso/callback?code=abc"))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_GATEWAY);
        let body = body_json(resp).await;
        assert_eq!(body["error"]["type"], "upstream_error");
    }

    #[tokio::test]
    async fn callback_missing_jwt_returns_503() {
        let config = oidc_config();
        let state = state_with_service(&config, false).await;
        let resp = app(state)
            .oneshot(get_req("/v1/sso/callback?code=abc"))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::SERVICE_UNAVAILABLE);
        let body = body_json(resp).await;
        assert_eq!(body["error"]["type"], "config_error");
    }

    #[tokio::test]
    async fn callback_exchanges_code_and_returns_local_jwt() {
        let base = start_mock_idp().await;
        let mut config = oidc_config();
        config.token_endpoint = Some(format!("{base}/token"));
        config.jwks_uri = Some(format!("{base}/jwks"));
        let service = SsoService::new(&config).unwrap();
        let jwt = Arc::new(JwtManager::new(b"test-secret", 24));
        let storage = sqlite_storage().await;
        let state = state_with_sso(&config, Some(service), Some(storage), Some(jwt.clone())).await;
        let resp = app(state.clone())
            .oneshot(get_req("/v1/sso/callback?code=fake-code&state=xyz"))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::OK);
        let body = body_json(resp).await;
        let token = body["token"].as_str().unwrap();
        assert!(!token.is_empty());
        assert_eq!(body["role"], "team-lead");
        assert_eq!(body["user"]["email"], "alice@example.com");
        assert_eq!(body["user"]["display_name"], "Alice Example");
        let claims = jwt.validate_token(token).expect("local JWT validates");
        assert_eq!(claims.role, "team-lead");
        let pool = state.storage.as_ref().unwrap().pool().as_pool();
        let user = UserStore::get_user(pool, &claims.sub)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(user.email, "alice@example.com");
        assert_eq!(user.team_ids, r#"["engineering"]"#);
    }

    #[tokio::test]
    async fn saml_acs_missing_samlresponse_returns_400() {
        let config = saml_only_config();
        let state = state_with_service(&config, true).await;
        let resp = app(state)
            .oneshot(post_form("/saml/acs", "RelayState=xyz"))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::BAD_REQUEST);
        let body = body_json(resp).await;
        assert_eq!(body["error"]["type"], "validation_error");
    }

    #[tokio::test]
    async fn saml_acs_invalid_response_returns_401() {
        let config = saml_only_config();
        let state = state_with_service(&config, true).await;
        let resp = app(state)
            .oneshot(post_form("/saml/acs", "SAMLResponse=bm90LWEtcmVzcG9uc2U="))
            .await
            .unwrap();
        assert_eq!(resp.status(), StatusCode::UNAUTHORIZED);
        let body = body_json(resp).await;
        assert_eq!(body["error"]["type"], "authentication_error");
    }

    #[tokio::test]
    async fn provision_maps_groups_and_stores_attributes() {
        let (state, service) = provision_state().await;
        let (user, mapped) = provision(
            &state,
            &service,
            identity("idp-1", "bob@example.com", &["Engineering"]),
        )
        .await
        .unwrap();
        assert_eq!(mapped.role, "team-lead");
        assert_eq!(mapped.teams, vec!["engineering"]);
        assert_eq!(user.role, "team-lead");
        assert_eq!(user.team_ids, r#"["engineering"]"#);
        assert_eq!(user.email, "bob@example.com");
        assert_eq!(user.auth_method, "sso");
        assert_eq!(user.department.as_deref(), Some("R&D"));
        assert_eq!(user.job_title.as_deref(), Some("Engineer"));
        let attrs: Value = serde_json::from_str(user.sso_attributes.as_deref().unwrap()).unwrap();
        assert_eq!(attrs["team_id"], "team-42");
    }

    #[tokio::test]
    async fn provision_same_email_merges_into_one_user() {
        let (state, service) = provision_state().await;
        let (first, _) = provision(
            &state,
            &service,
            identity("idp-1", "bob@example.com", &["Engineering"]),
        )
        .await
        .unwrap();
        let (second, mapped) = provision(
            &state,
            &service,
            identity("idp-2", "bob@example.com", &["Engineering"]),
        )
        .await
        .unwrap();
        assert_eq!(first.id, second.id, "same email merges into one user");
        assert_eq!(second.role, mapped.role, "mapping wins on re-login");
        assert_eq!(second.role, "team-lead");
        assert_eq!(second.sso_subject.as_deref(), Some("idp-2"));
        assert_eq!(second.auth_method, "merged");
        let pool = state.storage.as_ref().unwrap().pool().as_pool();
        assert_eq!(UserStore::user_count(pool).await.unwrap(), 1);
    }

    #[tokio::test]
    async fn provision_without_storage_returns_503() {
        let config = oidc_config();
        let service = SsoService::new(&config).unwrap();
        let state = state_with_sso(&config, None, None, None).await;
        let err = provision(
            &state,
            &service,
            identity("idp-1", "bob@example.com", &["Engineering"]),
        )
        .await
        .unwrap_err();
        assert_eq!(err.0, StatusCode::SERVICE_UNAVAILABLE);
        assert_eq!(err.1["error"]["type"], "storage_error");
    }
}
