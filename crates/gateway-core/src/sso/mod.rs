//! SSO: OIDC/SAML token validation, group-to-team mapping, attribute
//! extraction, and group-based access control (GBAC).
//!
//! # OIDC approach
//! Discovery (when `issuer_url` is configured) uses `openidconnect`'s
//! `CoreProviderMetadata::discover_async`. JWKS retrieval/caching and raw JWT
//! verification use `reqwest` + `jsonwebtoken` (RS256 against the JWKS key
//! matched by `kid`) so every failure mode maps to a distinct [`SsoError`]
//! variant. JWKS are cached in a `std::sync::Mutex` with a ~10 minute TTL and
//! refreshed once on an unknown `kid`.
//!
//! # SAML approach
//! Validation uses `saml-rs` 0.5.0's raw service-provider surface
//! (`ServiceProvider::parse_unsolicited_login_response`) for the HTTP-POST
//! binding. See [`saml`] module docs for trust notes and known config gaps.

pub mod gbac;
pub mod mapping;
pub mod oidc;
pub mod saml;

pub use gbac::GbacDecision;
pub use mapping::MappedIdentity;
pub use saml::DEFAULT_SAML_ACS_URL;

use gateway_config::schema::{SsoAttributeMapping, SsoConfig, SsoGroupMapping, SsoGroupPermission};
use std::collections::HashMap;

use crate::sso::oidc::OidcValidator;
use crate::sso::saml::SamlValidator;

/// Identity extracted from a validated OIDC token or SAML assertion.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SsoIdentity {
    /// Subject identifier (OIDC `sub` claim / SAML NameID).
    pub sub: String,
    /// Email address, when the IdP provided one.
    pub email: Option<String>,
    /// Display name, when the IdP provided one.
    pub name: Option<String>,
    /// Group membership from the IdP.
    pub groups: Vec<String>,
    /// Department, when the IdP provided one.
    pub department: Option<String>,
    /// Job title, when the IdP provided one.
    pub job_title: Option<String>,
    /// Custom claims mapped via `attribute_mapping.custom`.
    pub extra: HashMap<String, String>,
}

/// Errors produced by SSO validation and configuration.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum SsoError {
    /// OIDC discovery or JWKS retrieval failed (network, HTTP status, bad document).
    #[error("SSO discovery failed: {0}")]
    DiscoveryFailure(String),
    /// Token is malformed, claims are wrong-shaped, or checks failed.
    #[error("SSO token invalid: {0}")]
    InvalidToken(String),
    /// Token `exp` is in the past (beyond leeway).
    #[error("SSO token expired")]
    Expired,
    /// RS256 signature does not match the JWKS key.
    #[error("SSO token signature invalid: {0}")]
    SignatureInvalid(String),
    /// SAML response/assertion failed validation.
    #[error("SAML assertion invalid: {0}")]
    AssertionInvalid(String),
    /// SSO configuration is missing or inconsistent.
    #[error("SSO configuration invalid: {0}")]
    ConfigInvalid(String),
}

/// SSO service: OIDC/SAML validation plus group mapping and GBAC checks.
///
/// Construct with [`SsoService::new`] from a [`SsoConfig`]. When the config
/// only configures SAML, [`SsoService::validate_bearer`] returns
/// [`SsoError::ConfigInvalid`] explaining bearer-OIDC validation is
/// unavailable.
#[derive(Debug)]
pub struct SsoService {
    oidc: Option<OidcValidator>,
    saml: Option<SamlValidator>,
    attribute_mapping: SsoAttributeMapping,
    group_mapping: Vec<SsoGroupMapping>,
    default_role: String,
    group_permissions: Vec<SsoGroupPermission>,
}

impl SsoService {
    /// Validate config shape and build the service.
    ///
    /// OIDC mode is active when `issuer_url` is set (discovery) or `jwks_uri`
    /// is set (explicit endpoints). SAML mode is active when `saml` is set;
    /// SAML validation requires `saml.certificate` (a pinned IdP signing cert
    /// PEM) because `metadata_url` cannot be fetched from this synchronous
    /// constructor — fetch IdP metadata at startup and use
    /// [`SsoService::with_saml_metadata`] instead.
    pub fn new(config: &SsoConfig) -> Result<Self, SsoError> {
        let issuer_url = non_empty(config.issuer_url.as_deref());
        let jwks_uri = non_empty(config.jwks_uri.as_deref());
        let client_id = non_empty(config.client_id.as_deref());

        let oidc = if issuer_url.is_some() || jwks_uri.is_some() {
            Some(OidcValidator::new(
                issuer_url.as_deref(),
                client_id.as_deref(),
                jwks_uri.as_deref(),
            )?)
        } else {
            None
        };

        let attribute_mapping = config.attribute_mapping.clone().unwrap_or_default();
        let saml = match config.saml.as_ref() {
            Some(saml_cfg) => Some(SamlValidator::new(saml_cfg, &attribute_mapping)?),
            None => None,
        };

        if oidc.is_none() && saml.is_none() {
            return Err(SsoError::ConfigInvalid(
                "SSO enabled but no OIDC endpoints (issuer_url or jwks_uri) or SAML configuration present".to_string(),
            ));
        }

        Ok(Self {
            oidc,
            saml,
            attribute_mapping,
            group_mapping: config.group_mapping.clone(),
            default_role: config.default_role.clone(),
            group_permissions: config.group_permissions.clone(),
        })
    }

    /// Build a service whose SAML validator trusts IdP metadata XML fetched by
    /// the caller (e.g. from `saml.metadata_url` at startup). The metadata's
    /// signing certificates are used to verify response signatures; transport
    /// security of the metadata fetch is the caller's responsibility.
    pub fn with_saml_metadata(config: &SsoConfig, metadata_xml: &str) -> Result<Self, SsoError> {
        let attribute_mapping = config.attribute_mapping.clone().unwrap_or_default();
        let saml_cfg = config
            .saml
            .as_ref()
            .ok_or_else(|| SsoError::ConfigInvalid("with_saml_metadata requires config.saml".into()))?;
        let saml = SamlValidator::with_metadata(saml_cfg, metadata_xml, &attribute_mapping)?;

        let issuer_url = non_empty(config.issuer_url.as_deref());
        let jwks_uri = non_empty(config.jwks_uri.as_deref());
        let client_id = non_empty(config.client_id.as_deref());
        let oidc = if issuer_url.is_some() || jwks_uri.is_some() {
            Some(OidcValidator::new(
                issuer_url.as_deref(),
                client_id.as_deref(),
                jwks_uri.as_deref(),
            )?)
        } else {
            None
        };
        if oidc.is_none() {
            return Err(SsoError::ConfigInvalid(
                "SSO enabled but no OIDC endpoints (issuer_url or jwks_uri) present".to_string(),
            ));
        }

        Ok(Self {
            oidc,
            saml: Some(saml),
            attribute_mapping,
            group_mapping: config.group_mapping.clone(),
            default_role: config.default_role.clone(),
            group_permissions: config.group_permissions.clone(),
        })
    }

    /// Validate an OIDC bearer token (RS256) and extract the SSO identity.
    pub async fn validate_bearer(&self, token: &str) -> Result<SsoIdentity, SsoError> {
        match &self.oidc {
            Some(oidc) => oidc.validate(token, &self.attribute_mapping).await,
            None => Err(SsoError::ConfigInvalid(
                "SSO is configured for SAML only; bearer OIDC token validation is unavailable \
                 (no issuer_url or jwks_uri configured)"
                    .to_string(),
            )),
        }
    }

    /// Validate a SAML 2.0 Response (HTTP-POST binding, base64) and extract
    /// the SSO identity. The response must carry a signature verifiable
    /// against the pinned IdP certificate.
    pub fn validate_saml_response(&self, saml_response_b64: &str) -> Result<SsoIdentity, SsoError> {
        match &self.saml {
            Some(saml) => saml.validate(saml_response_b64),
            None => Err(SsoError::ConfigInvalid(
                "SSO is configured for OIDC only; SAML response validation is unavailable \
                 (no saml section configured)"
                    .to_string(),
            )),
        }
    }

    /// Map SSO groups to gateway teams and a role (highest-ranked matched
    /// group wins; unmapped users get `default_role` with no teams).
    pub fn apply_group_mapping(&self, identity: &SsoIdentity) -> MappedIdentity {
        mapping::apply_group_mapping(&self.group_mapping, &self.default_role, identity)
    }

    /// Check GBAC: scan `group_permissions` in config order; the first group
    /// of the user with a permission entry covering (provider, model) allows,
    /// a user group with entries that never covers denies, no covering or
    /// restricting entries means no restriction.
    pub fn gbac_check(&self, identity: &SsoIdentity, provider: &str, model: &str) -> GbacDecision {
        gbac::gbac_check(&self.group_permissions, &identity.groups, provider, model)
    }
}

fn non_empty(value: Option<&str>) -> Option<String> {
    value
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gateway_config::schema::{SamlConfig, SsoResourcePermission};

    const FIXTURE_CERT: &str =
        include_str!("../../../../openspec/changes/enterprise-gateway/fixtures/test-rsa-cert.pem");

    fn sso_config() -> SsoConfig {
        SsoConfig {
            enabled: true,
            ..Default::default()
        }
    }

    fn identity_with_groups(groups: &[&str]) -> SsoIdentity {
        SsoIdentity {
            sub: "user-1".to_string(),
            email: Some("user@example.com".to_string()),
            name: None,
            groups: groups.iter().map(|g| g.to_string()).collect(),
            department: None,
            job_title: None,
            extra: HashMap::new(),
        }
    }

    #[test]
    fn new_rejects_empty_config() {
        let err = SsoService::new(&sso_config()).unwrap_err();
        assert!(matches!(err, SsoError::ConfigInvalid(_)), "got {err:?}");
    }

    #[test]
    fn new_rejects_saml_without_certificate() {
        let mut config = sso_config();
        config.saml = Some(SamlConfig {
            sso_url: Some("https://idp.example.com/sso".to_string()),
            entity_id: Some("urn:gateway:sp".to_string()),
            ..Default::default()
        });
        let err = SsoService::new(&config).unwrap_err();
        assert!(matches!(err, SsoError::ConfigInvalid(_)), "got {err:?}");
        assert!(err.to_string().contains("certificate"), "got {err}");
    }

    #[tokio::test]
    async fn saml_only_validate_bearer_is_config_invalid() {
        let mut config = sso_config();
        config.saml = Some(SamlConfig {
            certificate: Some(FIXTURE_CERT.to_string()),
            entity_id: Some("urn:gateway:sp".to_string()),
            ..Default::default()
        });
        let service = SsoService::new(&config).expect("saml-only service");
        let err = service.validate_bearer("whatever").await.unwrap_err();
        assert!(matches!(err, SsoError::ConfigInvalid(_)), "got {err:?}");
        assert!(
            err.to_string().contains("bearer OIDC"),
            "message should explain bearer-OIDC unavailability, got {err}"
        );
    }

    #[test]
    fn oidc_only_validate_saml_response_is_config_invalid() {
        let mut config = sso_config();
        config.issuer_url = Some("https://idp.example.com".to_string());
        config.jwks_uri = Some("https://idp.example.com/jwks".to_string());
        let service = SsoService::new(&config).expect("oidc-only service");
        let err = service
            .validate_saml_response("bm90LWEtcmVzcG9uc2U=")
            .unwrap_err();
        assert!(matches!(err, SsoError::ConfigInvalid(_)), "got {err:?}");
    }

    #[test]
    fn service_wires_group_mapping() {
        let mut config = sso_config();
        config.issuer_url = Some("https://idp.example.com".to_string());
        config.group_mapping = vec![
            gateway_config::schema::SsoGroupMapping {
                sso_group: "Engineering".to_string(),
                gateway_team: "engineering".to_string(),
                role: "team-lead".to_string(),
            },
            gateway_config::schema::SsoGroupMapping {
                sso_group: "Data-Science".to_string(),
                gateway_team: "data-science".to_string(),
                role: "member".to_string(),
            },
        ];
        config.default_role = "viewer".to_string();
        let service = SsoService::new(&config).expect("service");

        let mapped = service.apply_group_mapping(&identity_with_groups(&["Engineering", "Data-Science"]));
        assert_eq!(mapped.teams, vec!["engineering", "data-science"]);
        assert_eq!(mapped.role, "team-lead");

        let unmapped = service.apply_group_mapping(&identity_with_groups(&["Nobody"]));
        assert!(unmapped.teams.is_empty());
        assert_eq!(unmapped.role, "viewer");
    }

    #[test]
    fn service_wires_gbac() {
        let mut config = sso_config();
        config.issuer_url = Some("https://idp.example.com".to_string());
        config.group_permissions = vec![
            gateway_config::schema::SsoGroupPermission {
                group: "Engineering".to_string(),
                permissions: vec![SsoResourcePermission {
                    provider: "openai".to_string(),
                    models: vec!["gpt-4".to_string()],
                }],
            },
            gateway_config::schema::SsoGroupPermission {
                group: "Platform-Admins".to_string(),
                permissions: vec![SsoResourcePermission {
                    provider: "*".to_string(),
                    models: vec!["*".to_string()],
                }],
            },
        ];
        let service = SsoService::new(&config).expect("service");

        let eng = identity_with_groups(&["Engineering"]);
        assert_eq!(
            service.gbac_check(&eng, "openai", "gpt-4"),
            GbacDecision::Allowed
        );
        assert!(matches!(
            service.gbac_check(&eng, "openai", "gpt-3.5-turbo"),
            GbacDecision::Denied { .. }
        ));

        let admin = identity_with_groups(&["Platform-Admins"]);
        assert_eq!(
            service.gbac_check(&admin, "anthropic", "claude-3-opus"),
            GbacDecision::Allowed
        );
    }

    #[test]
    fn with_saml_metadata_builds_service() {
        let mut config = sso_config();
        config.issuer_url = Some("https://idp.example.com".to_string());
        config.saml = Some(SamlConfig {
            certificate: Some(FIXTURE_CERT.to_string()),
            entity_id: Some("urn:gateway:sp".to_string()),
            ..Default::default()
        });
        // Minimal IdP metadata XML (entity-declared, self-signed shape).
        let metadata = r#"<md:EntityDescriptor xmlns:md="urn:oasis:names:tc:SAML:2.0:metadata" entityID="https://idp.example.com/metadata"><md:IDPSSODescriptor protocolSupportEnumeration="urn:oasis:names:tc:SAML:2.0:protocol"><md:SingleSignOnService Binding="urn:oasis:names:tc:SAML:2.0:bindings:HTTP-POST" Location="https://idp.example.com/sso"/></md:IDPSSODescriptor></md:EntityDescriptor>"#;
        let service = SsoService::with_saml_metadata(&config, metadata).expect("service");
        // Non-SAMLResponse payload fails validation (not construction).
        assert!(
            service
                .validate_saml_response("bm90LWEtcmVzcG9uc2U=")
                .is_err()
        );
    }
}
