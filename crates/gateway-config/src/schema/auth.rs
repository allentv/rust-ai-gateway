use serde::{Deserialize, Serialize};

use super::RateLimitConfig;

/// Password-based authentication configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasswordAuthConfig {
    /// Session expiry in hours (default: 24).
    #[serde(default = "default_session_expiry_hours")]
    pub session_expiry_hours: u64,
    /// bcrypt cost factor (default: 12).
    #[serde(default = "default_bcrypt_cost")]
    pub bcrypt_cost: u32,
    /// Invitation expiry in days (default: 7).
    #[serde(default = "default_invitation_expiry_days")]
    pub invitation_expiry_days: u32,
}

impl Default for PasswordAuthConfig {
    fn default() -> Self {
        Self {
            session_expiry_hours: default_session_expiry_hours(),
            bcrypt_cost: default_bcrypt_cost(),
            invitation_expiry_days: default_invitation_expiry_days(),
        }
    }
}

fn default_session_expiry_hours() -> u64 {
    24
}

fn default_bcrypt_cost() -> u32 {
    12
}

fn default_invitation_expiry_days() -> u32 {
    7
}

/// SSO configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SsoConfig {
    /// Enable SSO login. When true, password login is disabled.
    #[serde(default)]
    pub enabled: bool,
    /// OIDC issuer URL for token validation.
    pub issuer_url: Option<String>,
    /// OIDC client ID.
    pub client_id: Option<String>,
    /// OIDC client secret. Supports `${ENV_VAR}` substitution.
    pub client_secret: Option<String>,
    /// OIDC scopes requested at login (default: openid, profile, email).
    #[serde(default = "default_sso_scopes")]
    pub scopes: Vec<String>,
    /// Redirect URI registered with the IdP.
    pub redirect_uri: Option<String>,
    /// Explicit authorization endpoint override (when IdP discovery is unavailable).
    pub authorization_endpoint: Option<String>,
    /// Explicit token endpoint override (when IdP discovery is unavailable).
    pub token_endpoint: Option<String>,
    /// Explicit JWKS URI override (when IdP discovery is unavailable).
    pub jwks_uri: Option<String>,
    /// SAML 2.0 configuration (alternative to OIDC).
    #[serde(default)]
    pub saml: Option<SamlConfig>,
    /// SSO group → gateway team/role mappings.
    #[serde(default)]
    pub group_mapping: Vec<SsoGroupMapping>,
    /// Role assigned to users with no matching group mapping (default `"viewer"`).
    #[serde(default = "default_sso_role")]
    pub default_role: String,
    /// OIDC/SAML attribute extraction mapping.
    #[serde(default)]
    pub attribute_mapping: Option<SsoAttributeMapping>,
    /// Group-based access control (GBAC) permissions per SSO group.
    #[serde(default)]
    pub group_permissions: Vec<SsoGroupPermission>,
}

impl Default for SsoConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            issuer_url: None,
            client_id: None,
            client_secret: None,
            scopes: default_sso_scopes(),
            redirect_uri: None,
            authorization_endpoint: None,
            token_endpoint: None,
            jwks_uri: None,
            saml: None,
            group_mapping: Vec::new(),
            default_role: default_sso_role(),
            attribute_mapping: None,
            group_permissions: Vec::new(),
        }
    }
}

fn default_sso_scopes() -> Vec<String> {
    vec![
        "openid".to_string(),
        "profile".to_string(),
        "email".to_string(),
    ]
}

fn default_sso_role() -> String {
    "viewer".to_string()
}

/// SAML 2.0 configuration (alternative to OIDC).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SamlConfig {
    /// IdP metadata XML URL.
    pub metadata_url: Option<String>,
    /// SAML single sign-on service URL.
    pub sso_url: Option<String>,
    /// Gateway SAML entity ID (audience/receiver).
    pub entity_id: Option<String>,
    /// IdP signing certificate (PEM).
    pub certificate: Option<String>,
}

/// Maps an SSO group to a gateway team and role.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SsoGroupMapping {
    /// Group name from the IdP (OIDC `groups` claim or SAML groups).
    pub sso_group: String,
    /// Gateway team the user is assigned to on login.
    pub gateway_team: String,
    /// Role assigned within the team (`admin`, `team-lead`, `member`, `viewer`).
    pub role: String,
}

/// OIDC/SAML attribute extraction mapping.
///
/// Each field names the IdP claim the gateway attribute is read from.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SsoAttributeMapping {
    /// Claim holding the subject/user ID (default `"sub"`).
    #[serde(default = "default_sso_attr_user_id")]
    pub user_id: String,
    /// Claim holding the email address (default `"email"`).
    #[serde(default = "default_sso_attr_email")]
    pub email: String,
    /// Claim holding the display name (default `"name"`).
    #[serde(default = "default_sso_attr_name")]
    pub name: String,
    /// Claim holding group membership (default `"groups"`).
    #[serde(default = "default_sso_attr_groups")]
    pub groups: String,
    /// Claim holding the department (default `"department"`).
    #[serde(default = "default_sso_attr_department")]
    pub department: String,
    /// Claim holding the job title (default `"job_title"`).
    #[serde(default = "default_sso_attr_job_title")]
    pub job_title: String,
    /// Custom attribute mappings for IdP-specific claims.
    #[serde(default)]
    pub custom: Vec<SsoCustomAttribute>,
}

impl Default for SsoAttributeMapping {
    fn default() -> Self {
        Self {
            user_id: default_sso_attr_user_id(),
            email: default_sso_attr_email(),
            name: default_sso_attr_name(),
            groups: default_sso_attr_groups(),
            department: default_sso_attr_department(),
            job_title: default_sso_attr_job_title(),
            custom: Vec::new(),
        }
    }
}

fn default_sso_attr_user_id() -> String {
    "sub".to_string()
}

fn default_sso_attr_email() -> String {
    "email".to_string()
}

fn default_sso_attr_name() -> String {
    "name".to_string()
}

fn default_sso_attr_groups() -> String {
    "groups".to_string()
}

fn default_sso_attr_department() -> String {
    "department".to_string()
}

fn default_sso_attr_job_title() -> String {
    "job_title".to_string()
}

/// Custom attribute mapping for an IdP-specific claim.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SsoCustomAttribute {
    /// Claim name in the IdP token/assertion (e.g. `"custom:team"`).
    pub sso_claim: String,
    /// Gateway user attribute the claim is stored as (e.g. `"team_id"`).
    pub gateway_attribute: String,
}

/// Group-based access control (GBAC) permissions for one SSO group.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SsoGroupPermission {
    /// SSO group name (e.g. `"Engineering"`).
    pub group: String,
    /// Provider/model permissions granted to the group.
    /// An empty list is allowed and means deny-all.
    #[serde(default)]
    pub permissions: Vec<SsoResourcePermission>,
}

/// Provider/model access granted by a GBAC group permission.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SsoResourcePermission {
    /// Provider name, or `"*"` for all providers.
    pub provider: String,
    /// Model names the group may access, or `["*"]` for all models.
    /// Must not be empty.
    #[serde(default)]
    pub models: Vec<String>,
}

/// Authentication configuration: API key validation for incoming requests
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuthConfig {
    /// Accepted API keys. Empty list means open mode (any key accepted).
    #[serde(default)]
    pub api_keys: Vec<String>,
    /// Reject requests without a key when true.
    #[serde(default = "default_auth_required")]
    pub required: bool,
    /// Optional per-key request rate limit.
    #[serde(default)]
    pub rate_limit: Option<RateLimitConfig>,
    /// Password-based authentication settings.
    #[serde(default)]
    pub password: Option<PasswordAuthConfig>,
    /// SSO/OIDC configuration.
    #[serde(default)]
    pub sso: Option<SsoConfig>,
}

impl Default for AuthConfig {
    fn default() -> Self {
        Self {
            api_keys: Vec::new(),
            required: default_auth_required(),
            rate_limit: None,
            password: Some(PasswordAuthConfig::default()),
            sso: None,
        }
    }
}

fn default_auth_required() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── PasswordAuthConfig ─────────────────────────────────────────

    #[test]
    fn password_auth_config_defaults() {
        let cfg = PasswordAuthConfig::default();
        assert_eq!(cfg.session_expiry_hours, 24);
        assert_eq!(cfg.bcrypt_cost, 12);
        assert_eq!(cfg.invitation_expiry_days, 7);
    }

    #[test]
    fn password_auth_config_serde_roundtrip() {
        let cfg = PasswordAuthConfig {
            session_expiry_hours: 48,
            bcrypt_cost: 8,
            invitation_expiry_days: 14,
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: PasswordAuthConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.session_expiry_hours, 48);
        assert_eq!(decoded.bcrypt_cost, 8);
        assert_eq!(decoded.invitation_expiry_days, 14);
    }

    // ── SsoConfig ──────────────────────────────────────────────────

    #[test]
    fn sso_config_defaults() {
        let json = r#"{}"#;
        let cfg: SsoConfig = serde_json::from_str(json).unwrap();
        assert!(!cfg.enabled);
        assert!(cfg.issuer_url.is_none());
        assert!(cfg.client_id.is_none());
    }

    #[test]
    fn sso_config_partial_json_uses_defaults() {
        let json = r#"{}"#;
        let cfg: SsoConfig = serde_json::from_str(json).unwrap();
        assert!(!cfg.enabled);
        assert!(cfg.client_secret.is_none());
        assert_eq!(cfg.scopes, vec!["openid", "profile", "email"]);
        assert!(cfg.redirect_uri.is_none());
        assert!(cfg.authorization_endpoint.is_none());
        assert!(cfg.token_endpoint.is_none());
        assert!(cfg.jwks_uri.is_none());
        assert!(cfg.saml.is_none());
        assert!(cfg.group_mapping.is_empty());
        assert_eq!(cfg.default_role, "viewer");
        assert!(cfg.attribute_mapping.is_none());
        assert!(cfg.group_permissions.is_empty());
    }

    #[test]
    fn sso_config_serde_roundtrip() {
        let cfg = SsoConfig {
            enabled: true,
            issuer_url: Some("https://idp.example.com".into()),
            client_id: Some("my-app".into()),
            client_secret: Some("secret".into()),
            scopes: vec!["openid".into(), "groups".into()],
            redirect_uri: Some("https://gw.example.com/callback".into()),
            authorization_endpoint: None,
            token_endpoint: None,
            jwks_uri: Some("https://idp.example.com/jwks".into()),
            saml: Some(SamlConfig {
                metadata_url: Some("https://idp.example.com/metadata".into()),
                sso_url: Some("https://idp.example.com/sso".into()),
                entity_id: Some("https://gw.example.com/saml".into()),
                certificate: Some("-----BEGIN CERTIFICATE-----".into()),
            }),
            group_mapping: vec![SsoGroupMapping {
                sso_group: "Engineering".into(),
                gateway_team: "engineering".into(),
                role: "team-lead".into(),
            }],
            default_role: "member".into(),
            attribute_mapping: Some(SsoAttributeMapping::default()),
            group_permissions: vec![],
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: SsoConfig = serde_json::from_str(&json).unwrap();
        assert!(decoded.enabled);
        assert_eq!(decoded.client_secret.as_deref(), Some("secret"));
        assert_eq!(decoded.scopes, vec!["openid", "groups"]);
        assert_eq!(
            decoded.jwks_uri.as_deref(),
            Some("https://idp.example.com/jwks")
        );
        let saml = decoded.saml.unwrap();
        assert_eq!(
            saml.metadata_url.as_deref(),
            Some("https://idp.example.com/metadata")
        );
        assert_eq!(
            saml.entity_id.as_deref(),
            Some("https://gw.example.com/saml")
        );
        assert_eq!(decoded.group_mapping[0].sso_group, "Engineering");
        assert_eq!(decoded.group_mapping[0].role, "team-lead");
        assert_eq!(decoded.default_role, "member");
        assert!(decoded.attribute_mapping.is_some());
    }

    // ── SamlConfig ─────────────────────────────────────────────────

    #[test]
    fn saml_config_defaults() {
        let cfg = SamlConfig::default();
        assert!(cfg.metadata_url.is_none());
        assert!(cfg.sso_url.is_none());
        assert!(cfg.entity_id.is_none());
        assert!(cfg.certificate.is_none());
    }

    #[test]
    fn saml_config_partial_json_uses_defaults() {
        let json = r#"{"sso_url": "https://idp.example.com/sso"}"#;
        let cfg: SamlConfig = serde_json::from_str(json).unwrap();
        assert_eq!(cfg.sso_url.as_deref(), Some("https://idp.example.com/sso"));
        assert!(cfg.metadata_url.is_none());
        assert!(cfg.entity_id.is_none());
        assert!(cfg.certificate.is_none());
    }

    #[test]
    fn saml_config_serde_roundtrip() {
        let cfg = SamlConfig {
            metadata_url: Some("https://idp.example.com/metadata".into()),
            sso_url: Some("https://idp.example.com/sso".into()),
            entity_id: Some("https://gw.example.com/saml".into()),
            certificate: Some("-----BEGIN CERTIFICATE-----".into()),
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: SamlConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(
            decoded.metadata_url.as_deref(),
            Some("https://idp.example.com/metadata")
        );
        assert_eq!(
            decoded.sso_url.as_deref(),
            Some("https://idp.example.com/sso")
        );
        assert_eq!(
            decoded.entity_id.as_deref(),
            Some("https://gw.example.com/saml")
        );
        assert_eq!(
            decoded.certificate.as_deref(),
            Some("-----BEGIN CERTIFICATE-----")
        );
    }

    // ── SsoGroupMapping ────────────────────────────────────────────

    #[test]
    fn sso_group_mapping_serde_roundtrip() {
        let cfg = SsoGroupMapping {
            sso_group: "Platform-Admins".into(),
            gateway_team: "platform-admins".into(),
            role: "admin".into(),
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: SsoGroupMapping = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.sso_group, "Platform-Admins");
        assert_eq!(decoded.gateway_team, "platform-admins");
        assert_eq!(decoded.role, "admin");
    }

    // ── SsoAttributeMapping ────────────────────────────────────────

    #[test]
    fn sso_attribute_mapping_defaults_match_spec_claims() {
        let cfg = SsoAttributeMapping::default();
        assert_eq!(cfg.user_id, "sub");
        assert_eq!(cfg.email, "email");
        assert_eq!(cfg.name, "name");
        assert_eq!(cfg.groups, "groups");
        assert_eq!(cfg.department, "department");
        assert_eq!(cfg.job_title, "job_title");
        assert!(cfg.custom.is_empty());
    }

    #[test]
    fn sso_attribute_mapping_partial_json_uses_defaults() {
        let json = r#"{"custom": [{"sso_claim": "custom:team", "gateway_attribute": "team_id"}]}"#;
        let cfg: SsoAttributeMapping = serde_json::from_str(json).unwrap();
        assert_eq!(cfg.user_id, "sub"); // default
        assert_eq!(cfg.groups, "groups"); // default
        assert_eq!(cfg.custom.len(), 1);
        assert_eq!(cfg.custom[0].sso_claim, "custom:team");
        assert_eq!(cfg.custom[0].gateway_attribute, "team_id");
    }

    #[test]
    fn sso_attribute_mapping_serde_roundtrip() {
        let cfg = SsoAttributeMapping {
            user_id: "user".into(),
            email: "mail".into(),
            name: "display".into(),
            groups: "roles".into(),
            department: "dept".into(),
            job_title: "title".into(),
            custom: vec![SsoCustomAttribute {
                sso_claim: "custom:team".into(),
                gateway_attribute: "team_id".into(),
            }],
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: SsoAttributeMapping = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.user_id, "user");
        assert_eq!(decoded.email, "mail");
        assert_eq!(decoded.name, "display");
        assert_eq!(decoded.groups, "roles");
        assert_eq!(decoded.department, "dept");
        assert_eq!(decoded.job_title, "title");
        assert_eq!(decoded.custom[0].sso_claim, "custom:team");
        assert_eq!(decoded.custom[0].gateway_attribute, "team_id");
    }

    // ── SsoGroupPermission / SsoResourcePermission ─────────────────

    #[test]
    fn sso_group_permission_serde_roundtrip() {
        let cfg = SsoGroupPermission {
            group: "Platform-Admins".into(),
            permissions: vec![SsoResourcePermission {
                provider: "*".into(),
                models: vec!["*".into()],
            }],
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: SsoGroupPermission = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.group, "Platform-Admins");
        assert_eq!(decoded.permissions.len(), 1);
        assert_eq!(decoded.permissions[0].provider, "*");
        assert_eq!(decoded.permissions[0].models, vec!["*"]);
    }

    #[test]
    fn sso_group_permission_empty_permissions_defaults_to_deny_all() {
        let json = r#"{"group": "Contractors"}"#;
        let cfg: SsoGroupPermission = serde_json::from_str(json).unwrap();
        assert_eq!(cfg.group, "Contractors");
        assert!(cfg.permissions.is_empty());
    }

    // ── Spec YAML examples ─────────────────────────────────────────

    #[test]
    fn spec_group_mapping_yaml_deserializes() {
        // Exact example from openspec/specs/enterprise-features/spec.md.
        let yaml = r#"
group_mapping:
  - sso_group: "Engineering"
    gateway_team: "engineering"
    role: "team-lead"
  - sso_group: "Engineering-Backend"
    gateway_team: "backend-team"
    role: "member"
  - sso_group: "Engineering-Frontend"
    gateway_team: "frontend-team"
    role: "member"
  - sso_group: "Data-Science"
    gateway_team: "data-science"
    role: "member"
  - sso_group: "Platform-Admins"
    gateway_team: "platform-admins"
    role: "admin"
default_role: "viewer"
"#;
        let cfg: SsoConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(cfg.group_mapping.len(), 5);
        assert_eq!(cfg.group_mapping[0].sso_group, "Engineering");
        assert_eq!(cfg.group_mapping[0].gateway_team, "engineering");
        assert_eq!(cfg.group_mapping[0].role, "team-lead");
        assert_eq!(cfg.group_mapping[4].sso_group, "Platform-Admins");
        assert_eq!(cfg.group_mapping[4].role, "admin");
        assert_eq!(cfg.default_role, "viewer");
    }

    #[test]
    fn spec_attribute_mapping_yaml_deserializes() {
        // Exact example from openspec/specs/enterprise-features/spec.md.
        let yaml = r#"
attribute_mapping:
  user_id: "sub"
  email: "email"
  name: "name"
  groups: "groups"
  department: "department"
  job_title: "job_title"
  custom:
    - sso_claim: "custom:team"
      gateway_attribute: "team_id"
"#;
        let cfg: SsoConfig = serde_yaml::from_str(yaml).unwrap();
        let mapping = cfg.attribute_mapping.unwrap();
        assert_eq!(mapping.user_id, "sub");
        assert_eq!(mapping.email, "email");
        assert_eq!(mapping.name, "name");
        assert_eq!(mapping.groups, "groups");
        assert_eq!(mapping.department, "department");
        assert_eq!(mapping.job_title, "job_title");
        assert_eq!(mapping.custom.len(), 1);
        assert_eq!(mapping.custom[0].sso_claim, "custom:team");
        assert_eq!(mapping.custom[0].gateway_attribute, "team_id");
    }

    #[test]
    fn spec_group_permissions_yaml_deserializes() {
        // Exact example from openspec/specs/enterprise-features/spec.md.
        let yaml = r#"
group_permissions:
  - group: "Engineering"
    permissions:
      - provider: "openai"
        models: ["gpt-4", "gpt-3.5-turbo"]
      - provider: "anthropic"
        models: ["claude-3-opus"]
  - group: "Data-Science"
    permissions:
      - provider: "openai"
        models: ["gpt-4"]
  - group: "Platform-Admins"
    permissions:
      - provider: "*"
        models: ["*"]
"#;
        let cfg: SsoConfig = serde_yaml::from_str(yaml).unwrap();
        assert_eq!(cfg.group_permissions.len(), 3);
        let engineering = &cfg.group_permissions[0];
        assert_eq!(engineering.group, "Engineering");
        assert_eq!(engineering.permissions.len(), 2);
        assert_eq!(engineering.permissions[0].provider, "openai");
        assert_eq!(
            engineering.permissions[0].models,
            vec!["gpt-4", "gpt-3.5-turbo"]
        );
        assert_eq!(engineering.permissions[1].provider, "anthropic");
        assert_eq!(engineering.permissions[1].models, vec!["claude-3-opus"]);
        let data_science = &cfg.group_permissions[1];
        assert_eq!(data_science.permissions[0].models, vec!["gpt-4"]);
        let platform_admins = &cfg.group_permissions[2];
        assert_eq!(platform_admins.permissions[0].provider, "*");
        assert_eq!(platform_admins.permissions[0].models, vec!["*"]);
    }

    // ── AuthConfig ─────────────────────────────────────────────────

    #[test]
    fn auth_config_default_values() {
        let cfg = AuthConfig::default();
        assert!(cfg.api_keys.is_empty());
        assert!(!cfg.required);
        assert!(cfg.rate_limit.is_none());
        assert!(cfg.password.is_some());
        assert!(cfg.sso.is_none());
    }

    #[test]
    fn auth_config_serde_roundtrip() {
        let cfg = AuthConfig {
            api_keys: vec!["sk-test".into()],
            required: true,
            rate_limit: Some(RateLimitConfig {
                requests_per_minute: Some(60),
                tokens_per_minute: Some(1000),
            }),
            password: None,
            sso: Some(SsoConfig {
                enabled: true,
                issuer_url: Some("https://idp.example.com".into()),
                client_id: Some("my-app".into()),
                ..Default::default()
            }),
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: AuthConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.api_keys, vec!["sk-test"]);
        assert!(decoded.required);
        assert!(decoded.password.is_none());
        let sso = decoded.sso.unwrap();
        assert!(sso.enabled);
        assert_eq!(sso.issuer_url.unwrap(), "https://idp.example.com");
    }

    #[test]
    fn auth_config_partial_json_uses_defaults() {
        let json = r#"{"api_keys": ["key1"]}"#;
        let cfg: AuthConfig = serde_json::from_str(json).unwrap();
        assert_eq!(cfg.api_keys, vec!["key1"]);
        assert!(!cfg.required); // default
        assert!(cfg.password.is_none()); // Option defaults to None with #[serde(default)]
    }

    #[test]
    fn auth_config_empty_api_keys_open_mode() {
        let cfg = AuthConfig::default();
        // Empty api_keys + required=false = open mode (any key accepted)
        assert!(cfg.api_keys.is_empty());
        assert!(!cfg.required);
    }
}
