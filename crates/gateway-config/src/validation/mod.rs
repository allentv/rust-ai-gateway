use std::path::Path;

use crate::schema::GatewayConfig;

/// Configuration validation errors
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    #[error("Failed to read config file: {0}")]
    FileRead(#[from] std::io::Error),

    #[error("Failed to parse config file: {0}")]
    Parse(String),

    #[error("Configuration validation error: {0}")]
    Validation(String),

    #[error("Environment variable not set: {0}")]
    EnvVarMissing(String),
}

/// Load configuration from a YAML file
pub fn load_from_yaml(path: impl AsRef<Path>) -> Result<GatewayConfig, ConfigError> {
    let content = std::fs::read_to_string(path.as_ref())?;
    let config: GatewayConfig = serde_yaml::from_str(&content).map_err(|e| ConfigError::Parse(e.to_string()))?;
    validate(&config)?;
    Ok(config)
}

/// Load configuration from a TOML file
pub fn load_from_toml(path: impl AsRef<Path>) -> Result<GatewayConfig, ConfigError> {
    let content = std::fs::read_to_string(path.as_ref())?;
    let config: GatewayConfig = toml::from_str(&content).map_err(|e| ConfigError::Parse(e.to_string()))?;
    validate(&config)?;
    Ok(config)
}

/// Load configuration from a JSON file
pub fn load_from_json(path: impl AsRef<Path>) -> Result<GatewayConfig, ConfigError> {
    let content = std::fs::read_to_string(path.as_ref())?;
    let config: GatewayConfig = serde_json::from_str(&content).map_err(|e| ConfigError::Parse(e.to_string()))?;
    validate(&config)?;
    Ok(config)
}

/// Auto-detect format from file extension and load configuration
pub fn load_config(path: impl AsRef<Path>) -> Result<GatewayConfig, ConfigError> {
    let path = path.as_ref();
    match path.extension().and_then(|e| e.to_str()) {
        Some("yaml" | "yml") => load_from_yaml(path),
        Some("toml") => load_from_toml(path),
        Some("json") => load_from_json(path),
        Some(ext) => Err(ConfigError::Validation(format!(
            "Unsupported config format: {ext}. Use .yaml, .toml, or .json"
        ))),
        None => Err(ConfigError::Validation(
            "No file extension found. Use .yaml, .toml, or .json".to_string(),
        )),
    }
}

/// Validate the configuration
pub fn validate(config: &GatewayConfig) -> Result<(), ConfigError> {
    // Validate server config
    if config.server.port == 0 {
        return Err(ConfigError::Validation(
            "Server port must be non-zero".to_string(),
        ));
    }

    // Validate TLS config
    let tls = &config.server.tls;
    if tls.enabled {
        if tls.cert_file.is_none() {
            return Err(ConfigError::Validation(
                "TLS enabled but cert_file not set".to_string(),
            ));
        }
        if tls.key_file.is_none() {
            return Err(ConfigError::Validation(
                "TLS enabled but key_file not set".to_string(),
            ));
        }
    }

    // Validate providers
    if config.providers.is_empty() {
        return Err(ConfigError::Validation(
            "At least one provider must be configured".to_string(),
        ));
    }

    for (name, provider) in &config.providers {
        if provider.api_key.is_empty() {
            return Err(ConfigError::Validation(format!(
                "Provider '{name}' API key must not be empty"
            )));
        }
        if provider.base_url.is_empty() {
            return Err(ConfigError::Validation(format!(
                "Provider '{name}' base URL must not be empty"
            )));
        }
    }

    // Validate routing
    if !config
        .providers
        .contains_key(&config.routing.default_provider)
    {
        return Err(ConfigError::Validation(format!(
            "Default provider '{}' is not configured",
            config.routing.default_provider
        )));
    }

    for fallback in &config.routing.fallback_providers {
        if !config.providers.contains_key(fallback) {
            return Err(ConfigError::Validation(format!(
                "Fallback provider '{}' is not configured",
                fallback
            )));
        }
    }

    // Validate cache
    if config.cache.ttl_seconds == 0 && config.cache.enabled {
        return Err(ConfigError::Validation(
            "Cache TTL must be non-zero when caching is enabled".to_string(),
        ));
    }

    // Validate named cache instances
    for (name, inst) in &config.cache.instances {
        if inst.enabled && (inst.backend == "redis" || inst.backend == "valkey") && inst.url.is_none() {
            return Err(ConfigError::Validation(format!(
                "Cache instance '{name}': url is required for backend '{}'",
                inst.backend
            )));
        }
        if name == "response" && inst.enabled && inst.ttl_seconds == 0 {
            return Err(ConfigError::Validation(
                "Cache instance 'response' TTL must be non-zero when caching is enabled".to_string(),
            ));
        }
    }

    // Validate MCP config
    if config.mcp.enabled {
        for (name, server) in &config.mcp.servers {
            if server.url.is_empty() {
                return Err(ConfigError::Validation(format!(
                    "MCP server '{name}': URL must not be empty"
                )));
            }
            // Basic URL scheme check
            if !server.url.starts_with("http://") && !server.url.starts_with("https://") {
                return Err(ConfigError::Validation(format!(
                    "MCP server '{name}': URL must start with http:// or https://"
                )));
            }
        }
        // Validate governance key/team IDs are non-empty
        for key_id in config.mcp.governance.keys.keys() {
            if key_id.is_empty() {
                return Err(ConfigError::Validation(
                    "MCP governance key ID must not be empty".to_string(),
                ));
            }
        }
        for team_id in config.mcp.governance.teams.keys() {
            if team_id.is_empty() {
                return Err(ConfigError::Validation(
                    "MCP governance team ID must not be empty".to_string(),
                ));
            }
        }
    }

    // Validate governance config
    if let Some(governance) = &config.governance
        && governance.engine == crate::schema::PolicyEngineType::Opa
    {
        let opa = governance.opa.as_ref().ok_or_else(|| {
            ConfigError::Validation("Governance engine 'opa' requires an 'opa' configuration section".to_string())
        })?;
        // Validate endpoint is a valid URL
        opa.endpoint.parse::<url::Url>().map_err(|_| {
            ConfigError::Validation(format!(
                "OPA endpoint '{}' is not a valid URL",
                opa.endpoint
            ))
        })?;
        // Validate timeout
        if opa.timeout_ms == 0 {
            return Err(ConfigError::Validation(
                "OPA timeout_ms must be greater than 0".to_string(),
            ));
        }
    }

    // Validate SSO config
    if let Some(sso) = &config.auth.sso {
        if sso.enabled {
            // SSO requires a client ID and either an issuer URL or explicit endpoints.
            if sso.client_id.as_deref().is_none_or(str::is_empty) {
                return Err(ConfigError::Validation(
                    "SSO enabled but client_id not set".to_string(),
                ));
            }
            let has_issuer = sso.issuer_url.as_deref().is_some_and(|v| !v.is_empty());
            let has_endpoints = sso
                .authorization_endpoint
                .as_deref()
                .is_some_and(|v| !v.is_empty())
                && sso.token_endpoint.as_deref().is_some_and(|v| !v.is_empty());
            if !has_issuer && !has_endpoints {
                return Err(ConfigError::Validation(
                    "SSO enabled but neither issuer_url nor authorization_endpoint and token_endpoint are set"
                        .to_string(),
                ));
            }
        }

        // RBAC roles: default_role and every group mapping role.
        const VALID_ROLES: [&str; 4] = ["admin", "team-lead", "member", "viewer"];
        if !VALID_ROLES.contains(&sso.default_role.as_str()) {
            return Err(ConfigError::Validation(format!(
                "SSO default_role '{}' is not a valid role (admin, team-lead, member, viewer)",
                sso.default_role
            )));
        }
        for mapping in &sso.group_mapping {
            if !VALID_ROLES.contains(&mapping.role.as_str()) {
                return Err(ConfigError::Validation(format!(
                    "SSO group mapping '{}' has invalid role '{}' (admin, team-lead, member, viewer)",
                    mapping.sso_group, mapping.role
                )));
            }
        }

        // GBAC: every permission must name at least one model (empty
        // permissions list is allowed and means deny-all).
        for permission in &sso.group_permissions {
            for resource in &permission.permissions {
                if resource.models.is_empty() {
                    return Err(ConfigError::Validation(format!(
                        "SSO group permission '{}': provider '{}' must list at least one model",
                        permission.group, resource.provider
                    )));
                }
            }
        }
    }

    // Validate virtual key config
    if config.virtual_keys.default_tokens_per_minute == Some(0) {
        return Err(ConfigError::Validation(
            "virtual_keys.default_tokens_per_minute must be greater than 0 when set".to_string(),
        ));
    }
    if let Some(budget) = &config.virtual_keys.default_budget {
        if budget.max_cost_micros == Some(0) {
            return Err(ConfigError::Validation(
                "virtual_keys.default_budget.max_cost_micros must be greater than 0 when set".to_string(),
            ));
        }
        if budget.max_tokens == Some(0) {
            return Err(ConfigError::Validation(
                "virtual_keys.default_budget.max_tokens must be greater than 0 when set".to_string(),
            ));
        }
        if budget.max_requests == Some(0) {
            return Err(ConfigError::Validation(
                "virtual_keys.default_budget.max_requests must be greater than 0 when set".to_string(),
            ));
        }
    }

    // Validate audit log config
    if config.audit.retention_days == 0 {
        return Err(ConfigError::Validation(
            "audit.retention_days must be greater than 0".to_string(),
        ));
    }

    // Validate alerting config (threshold rules apply only when enabled)
    if config.alerting.enabled {
        if config.alerting.cost_spike_percent <= 100 {
            return Err(ConfigError::Validation(
                "alerting.cost_spike_percent must be greater than 100 when alerting is enabled".to_string(),
            ));
        }
        if !(1..=100).contains(&config.alerting.error_rate_percent) {
            return Err(ConfigError::Validation(format!(
                "alerting.error_rate_percent must be between 1 and 100, got {}",
                config.alerting.error_rate_percent
            )));
        }
        if config.alerting.window_secs == 0 {
            return Err(ConfigError::Validation(
                "alerting.window_secs must be greater than 0 when alerting is enabled".to_string(),
            ));
        }
        if config.alerting.min_requests == 0 {
            return Err(ConfigError::Validation(
                "alerting.min_requests must be greater than 0 when alerting is enabled".to_string(),
            ));
        }
    }

    Ok(())
}

/// Resolve environment variables in configuration values
///
/// Replaces `${VAR_NAME}` patterns with the corresponding environment variable
/// values. Only the non-comment portion of each line is processed, so `${...}`
/// sequences appearing in YAML/TOML comments are left untouched.
pub fn resolve_env_vars(config_str: &str) -> Result<String, ConfigError> {
    let mut out = String::with_capacity(config_str.len());
    for (i, line) in config_str.split('\n').enumerate() {
        if i > 0 {
            out.push('\n');
        }
        let code_end = comment_start(line);
        let (code, comment) = line.split_at(code_end);
        out.push_str(&resolve_vars_in_text(code)?);
        out.push_str(comment);
    }
    Ok(out)
}

/// Byte index where a comment begins on `line`: a `#` outside quotes that
/// starts the line or follows whitespace (YAML/TOML comment rules).
fn comment_start(line: &str) -> usize {
    let bytes = line.as_bytes();
    let mut in_single = false;
    let mut in_double = false;
    let mut escaped = false;
    for (i, &b) in bytes.iter().enumerate() {
        if escaped {
            escaped = false;
            continue;
        }
        match b {
            b'\\' if in_double => escaped = true,
            b'\'' if !in_double => in_single = !in_single,
            b'"' if !in_single => in_double = !in_double,
            b'#' if !in_single && !in_double && (i == 0 || bytes[i - 1].is_ascii_whitespace()) => {
                return i;
            }
            _ => {}
        }
    }
    bytes.len()
}

/// Substitute `${VAR_NAME}` patterns in `text`; an unset variable is an error.
fn resolve_vars_in_text(text: &str) -> Result<String, ConfigError> {
    let mut result = text.to_string();
    let mut start = 0;
    while let Some(open_pos) = result[start..].find("${") {
        let abs_pos = start + open_pos;
        if let Some(close_pos) = result[abs_pos..].find('}') {
            let var_name = &result[abs_pos + 2..abs_pos + close_pos];
            match std::env::var(var_name) {
                Ok(value) => {
                    let full_range = abs_pos..abs_pos + close_pos + 1;
                    result.replace_range(full_range, &value);
                    start = abs_pos + value.len();
                }
                Err(_) => {
                    return Err(ConfigError::EnvVarMissing(var_name.to_string()));
                }
            }
        } else {
            break;
        }
    }
    Ok(result)
}

/// Load configuration with environment variable resolution
pub fn load_config_with_env(path: impl AsRef<Path>) -> Result<GatewayConfig, ConfigError> {
    let content = std::fs::read_to_string(path.as_ref())?;
    let resolved = resolve_env_vars(&content)?;

    match path.as_ref().extension().and_then(|e| e.to_str()) {
        Some("yaml" | "yml") => {
            let config: GatewayConfig =
                serde_yaml::from_str(&resolved).map_err(|e| ConfigError::Parse(e.to_string()))?;
            validate(&config)?;
            Ok(config)
        }
        Some("toml") => {
            let config: GatewayConfig = toml::from_str(&resolved).map_err(|e| ConfigError::Parse(e.to_string()))?;
            validate(&config)?;
            Ok(config)
        }
        Some("json") => {
            let config: GatewayConfig =
                serde_json::from_str(&resolved).map_err(|e| ConfigError::Parse(e.to_string()))?;
            validate(&config)?;
            Ok(config)
        }
        _ => Err(ConfigError::Validation(
            "Unsupported config format".to_string(),
        )),
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod tls_tests {
    use super::*;
    use crate::schema::{GatewayConfig, ServerConfig, TlsConfig};

    fn base_config() -> GatewayConfig {
        let mut providers = std::collections::HashMap::new();
        providers.insert(
            "openai".to_string(),
            crate::schema::ProviderConfig {
                api_key: "test-key".to_string(),
                base_url: "https://api.openai.com/v1".to_string(),
                models: vec!["gpt-4".to_string()],
                rate_limit: None,
                deployment: None,
                api_version: None,
                project: None,
                location: None,
                access_key: None,
                secret_key: None,
                region: None,
                connection_pool: None,
                tls: None,
            },
        );
        GatewayConfig {
            server: ServerConfig {
                host: "127.0.0.1".to_string(),
                port: 8080,
                workers: 1,
                tls: TlsConfig::default(),
                http2: Default::default(),
                http3: Default::default(),
                limits: Default::default(),
            },
            providers,
            routing: crate::schema::RoutingConfig {
                default_provider: "openai".to_string(),
                fallback_providers: vec![],
            },
            cache: crate::schema::CacheConfig::default(),
            telemetry: Default::default(),
            metering: Default::default(),
            auth: Default::default(),
            storage: Default::default(),
            usage_telemetry: Default::default(),
            events: Default::default(),
            mcp: Default::default(),
            governance: None,
            virtual_keys: Default::default(),
            audit: Default::default(),
            alerting: Default::default(),
        }
    }

    #[test]
    fn test_tls_disabled_passes_validation() {
        let mut config = base_config();
        config.server.tls.enabled = false;
        assert!(validate(&config).is_ok());
    }

    #[test]
    fn test_tls_enabled_with_certs_passes_validation() {
        let mut config = base_config();
        config.server.tls = TlsConfig {
            enabled: true,
            cert_file: Some("/etc/tls/cert.pem".to_string()),
            key_file: Some("/etc/tls/key.pem".to_string()),
            certificates: vec![],
            alpn_protocols: vec![],
            acme: crate::schema::AcmeConfig::default(),
        };
        assert!(validate(&config).is_ok());
    }

    #[test]
    fn test_tls_enabled_without_cert_file_fails() {
        let mut config = base_config();
        config.server.tls = TlsConfig {
            enabled: true,
            cert_file: None,
            key_file: Some("/etc/tls/key.pem".to_string()),
            certificates: vec![],
            alpn_protocols: vec![],
            acme: crate::schema::AcmeConfig::default(),
        };
        let err = validate(&config).unwrap_err();
        assert!(err.to_string().contains("cert_file"));
    }

    #[test]
    fn test_tls_enabled_without_key_file_fails() {
        let mut config = base_config();
        config.server.tls = TlsConfig {
            enabled: true,
            cert_file: Some("/etc/tls/cert.pem".to_string()),
            key_file: None,
            certificates: vec![],
            alpn_protocols: vec![],
            acme: crate::schema::AcmeConfig::default(),
        };
        let err = validate(&config).unwrap_err();
        assert!(err.to_string().contains("key_file"));
    }
}

#[cfg(test)]
mod enterprise_tests {
    use super::*;
    use crate::schema::{
        AuditLogConfig, AuditSink, BudgetLimits, SsoConfig, SsoGroupMapping, SsoGroupPermission, SsoResourcePermission,
        VirtualKeyConfig,
    };

    fn base_config() -> GatewayConfig {
        let yaml = r#"
server:
  host: "127.0.0.1"
  port: 8080
providers:
  openai:
    api_key: "test-key"
    base_url: "https://api.openai.com/v1"
    models:
      - gpt-4
routing:
  default_provider: "openai"
"#;
        serde_yaml::from_str(yaml).unwrap()
    }

    fn sso_config() -> SsoConfig {
        SsoConfig {
            enabled: true,
            client_id: Some("my-app".to_string()),
            issuer_url: Some("https://idp.example.com".to_string()),
            ..Default::default()
        }
    }

    // ── SSO enabled requirements ───────────────────────────────────

    #[test]
    fn test_sso_enabled_with_client_id_and_issuer_passes() {
        let mut config = base_config();
        config.auth.sso = Some(sso_config());
        assert!(validate(&config).is_ok());
    }

    #[test]
    fn test_sso_enabled_without_client_id_fails() {
        let mut config = base_config();
        config.auth.sso = Some(SsoConfig {
            client_id: None,
            ..sso_config()
        });
        let err = validate(&config).unwrap_err();
        assert!(err.to_string().contains("client_id"));
    }

    #[test]
    fn test_sso_enabled_with_explicit_endpoints_passes() {
        let mut config = base_config();
        config.auth.sso = Some(SsoConfig {
            issuer_url: None,
            authorization_endpoint: Some("https://idp.example.com/authorize".to_string()),
            token_endpoint: Some("https://idp.example.com/token".to_string()),
            ..sso_config()
        });
        assert!(validate(&config).is_ok());
    }

    #[test]
    fn test_sso_enabled_without_issuer_or_endpoints_fails() {
        let mut config = base_config();
        config.auth.sso = Some(SsoConfig {
            issuer_url: None,
            ..sso_config()
        });
        let err = validate(&config).unwrap_err();
        assert!(err.to_string().contains("issuer_url"));
    }

    #[test]
    fn test_sso_enabled_with_partial_endpoints_fails() {
        // token_endpoint alone is not enough — both endpoints are required.
        let mut config = base_config();
        config.auth.sso = Some(SsoConfig {
            issuer_url: None,
            token_endpoint: Some("https://idp.example.com/token".to_string()),
            ..sso_config()
        });
        let err = validate(&config).unwrap_err();
        assert!(err.to_string().contains("authorization_endpoint"));
    }

    #[test]
    fn test_sso_disabled_skips_endpoint_checks() {
        let mut config = base_config();
        config.auth.sso = Some(SsoConfig {
            enabled: false,
            ..sso_config()
        });
        // Disabled SSO with no issuer/endpoints is fine (roles still checked).
        assert!(validate(&config).is_ok());
    }

    // ── RBAC roles ─────────────────────────────────────────────────

    #[test]
    fn test_sso_valid_roles_pass() {
        let mut config = base_config();
        config.auth.sso = Some(SsoConfig {
            default_role: "member".to_string(),
            group_mapping: vec![
                SsoGroupMapping {
                    sso_group: "Engineering".into(),
                    gateway_team: "engineering".into(),
                    role: "team-lead".into(),
                },
                SsoGroupMapping {
                    sso_group: "Platform-Admins".into(),
                    gateway_team: "platform-admins".into(),
                    role: "admin".into(),
                },
            ],
            ..sso_config()
        });
        assert!(validate(&config).is_ok());
    }

    #[test]
    fn test_sso_invalid_default_role_fails() {
        let mut config = base_config();
        config.auth.sso = Some(SsoConfig {
            default_role: "superuser".to_string(),
            ..sso_config()
        });
        let err = validate(&config).unwrap_err();
        assert!(err.to_string().contains("default_role"));
    }

    #[test]
    fn test_sso_invalid_group_mapping_role_fails() {
        let mut config = base_config();
        config.auth.sso = Some(SsoConfig {
            group_mapping: vec![SsoGroupMapping {
                sso_group: "Engineering".into(),
                gateway_team: "engineering".into(),
                role: "owner".into(),
            }],
            ..sso_config()
        });
        let err = validate(&config).unwrap_err();
        assert!(err.to_string().contains("invalid role"));
    }

    // ── GBAC group permissions ─────────────────────────────────────

    #[test]
    fn test_gbac_non_empty_models_pass() {
        let mut config = base_config();
        config.auth.sso = Some(SsoConfig {
            group_permissions: vec![SsoGroupPermission {
                group: "Engineering".into(),
                permissions: vec![
                    SsoResourcePermission {
                        provider: "openai".into(),
                        models: vec!["gpt-4".into()],
                    },
                    SsoResourcePermission {
                        provider: "*".into(),
                        models: vec!["*".into()],
                    },
                ],
            }],
            ..sso_config()
        });
        assert!(validate(&config).is_ok());
    }

    #[test]
    fn test_gbac_empty_permissions_vec_passes() {
        // Empty permissions list is allowed (deny-all).
        let mut config = base_config();
        config.auth.sso = Some(SsoConfig {
            group_permissions: vec![SsoGroupPermission {
                group: "Contractors".into(),
                permissions: vec![],
            }],
            ..sso_config()
        });
        assert!(validate(&config).is_ok());
    }

    #[test]
    fn test_gbac_empty_models_fails() {
        let mut config = base_config();
        config.auth.sso = Some(SsoConfig {
            group_permissions: vec![SsoGroupPermission {
                group: "Engineering".into(),
                permissions: vec![SsoResourcePermission {
                    provider: "openai".into(),
                    models: vec![],
                }],
            }],
            ..sso_config()
        });
        let err = validate(&config).unwrap_err();
        assert!(err.to_string().contains("at least one model"));
    }

    // ── Virtual keys ───────────────────────────────────────────────

    #[test]
    fn test_virtual_keys_valid_config_passes() {
        let mut config = base_config();
        config.virtual_keys = VirtualKeyConfig {
            enabled: true,
            default_budget: Some(BudgetLimits {
                max_cost_micros: Some(1_000_000),
                max_tokens: Some(500_000),
                max_requests: Some(1_000),
            }),
            default_tokens_per_minute: Some(600),
        };
        assert!(validate(&config).is_ok());
    }

    #[test]
    fn test_virtual_keys_zero_tokens_per_minute_fails() {
        let mut config = base_config();
        config.virtual_keys = VirtualKeyConfig {
            enabled: true,
            default_budget: None,
            default_tokens_per_minute: Some(0),
        };
        let err = validate(&config).unwrap_err();
        assert!(err.to_string().contains("default_tokens_per_minute"));
    }

    #[test]
    fn test_virtual_keys_zero_budget_field_fails() {
        let mut config = base_config();
        config.virtual_keys = VirtualKeyConfig {
            enabled: true,
            default_budget: Some(BudgetLimits {
                max_cost_micros: Some(0),
                max_tokens: None,
                max_requests: None,
            }),
            default_tokens_per_minute: None,
        };
        let err = validate(&config).unwrap_err();
        assert!(err.to_string().contains("max_cost_micros"));
    }

    #[test]
    fn test_virtual_keys_zero_max_tokens_budget_fails() {
        let mut config = base_config();
        config.virtual_keys = VirtualKeyConfig {
            enabled: true,
            default_budget: Some(BudgetLimits {
                max_cost_micros: None,
                max_tokens: Some(0),
                max_requests: None,
            }),
            default_tokens_per_minute: None,
        };
        let err = validate(&config).unwrap_err();
        assert!(err.to_string().contains("max_tokens"));
    }

    // ── Audit logging ──────────────────────────────────────────────

    #[test]
    fn test_audit_valid_retention_passes() {
        let mut config = base_config();
        config.audit = AuditLogConfig {
            enabled: true,
            retention_days: 30,
            sink: AuditSink::Stdout,
        };
        assert!(validate(&config).is_ok());
    }

    #[test]
    fn test_audit_zero_retention_fails() {
        let mut config = base_config();
        config.audit = AuditLogConfig {
            enabled: true,
            retention_days: 0,
            sink: AuditSink::Storage,
        };
        let err = validate(&config).unwrap_err();
        assert!(err.to_string().contains("retention_days"));
    }

    // ── Alerting ───────────────────────────────────────────────────

    #[test]
    fn test_alerting_disabled_with_bad_numbers_passes() {
        // Threshold rules apply only when alerting is enabled.
        let mut config = base_config();
        config.alerting.cost_spike_percent = 0;
        config.alerting.error_rate_percent = 0;
        config.alerting.window_secs = 0;
        config.alerting.min_requests = 0;
        assert!(validate(&config).is_ok());
    }

    #[test]
    fn test_alerting_defaults_pass_when_enabled() {
        let mut config = base_config();
        config.alerting.enabled = true;
        assert!(validate(&config).is_ok());
    }

    #[test]
    fn test_alerting_cost_spike_must_exceed_100_fails() {
        let mut config = base_config();
        config.alerting.enabled = true;
        config.alerting.cost_spike_percent = 100;
        let err = validate(&config).unwrap_err();
        assert!(err.to_string().contains("cost_spike_percent"));
    }

    #[test]
    fn test_alerting_error_rate_out_of_range_fails() {
        let mut config = base_config();
        config.alerting.enabled = true;
        config.alerting.error_rate_percent = 0;
        let err = validate(&config).unwrap_err();
        assert!(err.to_string().contains("error_rate_percent"));

        config.alerting.error_rate_percent = 101;
        let err = validate(&config).unwrap_err();
        assert!(err.to_string().contains("error_rate_percent"));
    }

    #[test]
    fn test_alerting_error_rate_boundaries_pass() {
        let mut config = base_config();
        config.alerting.enabled = true;
        config.alerting.error_rate_percent = 1;
        assert!(validate(&config).is_ok());
        config.alerting.error_rate_percent = 100;
        assert!(validate(&config).is_ok());
    }

    #[test]
    fn test_alerting_zero_window_fails() {
        let mut config = base_config();
        config.alerting.enabled = true;
        config.alerting.window_secs = 0;
        let err = validate(&config).unwrap_err();
        assert!(err.to_string().contains("window_secs"));
    }

    #[test]
    fn test_alerting_zero_min_requests_fails() {
        let mut config = base_config();
        config.alerting.enabled = true;
        config.alerting.min_requests = 0;
        let err = validate(&config).unwrap_err();
        assert!(err.to_string().contains("min_requests"));
    }
}
