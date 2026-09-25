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
