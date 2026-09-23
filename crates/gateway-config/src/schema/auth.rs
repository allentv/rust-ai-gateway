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
