use super::super::*;
use super::valid_config;
use crate::schema::CacheInstanceConfig;

// ── Telemetry config tests ──

#[test]
fn test_telemetry_config_defaults() {
    let config = crate::schema::TelemetryConfig::default();
    assert!(!config.enabled);
    assert!(config.endpoint.is_none());
    assert_eq!(config.service_name, "ai-gateway");
    assert_eq!(config.protocol, "grpc");
    assert!(config.headers.is_empty());
}

#[test]
fn test_telemetry_config_round_trip() {
    let yaml = r#"
enabled: true
endpoint: "http://collector:4317"
service_name: "my-gw"
protocol: "http"
headers:
  Authorization: "Bearer token123"
  X-Scope-OrgID: "tenant1"
"#;
    let config: crate::schema::TelemetryConfig = serde_yaml::from_str(yaml).unwrap();
    assert!(config.enabled);
    assert_eq!(config.endpoint.as_deref(), Some("http://collector:4317"));
    assert_eq!(config.service_name, "my-gw");
    assert_eq!(config.protocol, "http");
    assert_eq!(config.headers["Authorization"], "Bearer token123");
    assert_eq!(config.headers["X-Scope-OrgID"], "tenant1");

    // Round-trip: serialize back and deserialize
    let serialized = serde_yaml::to_string(&config).unwrap();
    let deserialized: crate::schema::TelemetryConfig = serde_yaml::from_str(&serialized).unwrap();
    assert_eq!(deserialized.protocol, "http");
    assert_eq!(deserialized.headers.len(), 2);
}

#[test]
fn test_telemetry_config_absent_fields_use_defaults() {
    let yaml = r#"
enabled: true
endpoint: "http://localhost:4317"
"#;
    let config: crate::schema::TelemetryConfig = serde_yaml::from_str(yaml).unwrap();
    assert_eq!(config.protocol, "grpc");
    assert!(config.headers.is_empty());
}

// ── Validation tests ──

#[test]
fn test_validate_valid_config() {
    let config = valid_config();
    assert!(validate(&config).is_ok());
}

#[test]
fn test_validate_invalid_port_zero() {
    let mut config = valid_config();
    config.server.port = 0;
    let err = validate(&config).unwrap_err();
    assert!(matches!(err, ConfigError::Validation(_)));
    assert!(err.to_string().contains("port"));
}

#[test]
fn test_validate_empty_providers() {
    let mut config = valid_config();
    config.providers.clear();
    let err = validate(&config).unwrap_err();
    assert!(matches!(err, ConfigError::Validation(_)));
    assert!(err.to_string().contains("provider"));
}

#[test]
fn test_validate_empty_api_key() {
    let mut config = valid_config();
    config.providers.get_mut("openai").unwrap().api_key = String::new();
    let err = validate(&config).unwrap_err();
    assert!(matches!(err, ConfigError::Validation(_)));
    assert!(err.to_string().contains("API key"));
}

#[test]
fn test_validate_empty_base_url() {
    let mut config = valid_config();
    config.providers.get_mut("openai").unwrap().base_url = String::new();
    let err = validate(&config).unwrap_err();
    assert!(matches!(err, ConfigError::Validation(_)));
    assert!(err.to_string().contains("base URL"));
}

#[test]
fn test_validate_missing_default_provider() {
    let mut config = valid_config();
    config.routing.default_provider = "nonexistent".to_string();
    let err = validate(&config).unwrap_err();
    assert!(matches!(err, ConfigError::Validation(_)));
    assert!(err.to_string().contains("Default provider"));
}

#[test]
fn test_validate_missing_fallback_provider() {
    let mut config = valid_config();
    config
        .routing
        .fallback_providers
        .push("nonexistent".to_string());
    let err = validate(&config).unwrap_err();
    assert!(matches!(err, ConfigError::Validation(_)));
    assert!(err.to_string().contains("Fallback provider"));
}

#[test]
fn test_validate_cache_zero_ttl_when_enabled() {
    let mut config = valid_config();
    config.cache.enabled = true;
    config.cache.ttl_seconds = 0;
    let err = validate(&config).unwrap_err();
    assert!(matches!(err, ConfigError::Validation(_)));
    assert!(err.to_string().contains("TTL"));
}

#[test]
fn test_validate_cache_zero_ttl_when_disabled() {
    let mut config = valid_config();
    config.cache.enabled = false;
    config.cache.ttl_seconds = 0;
    // Should be OK when cache is disabled
    assert!(validate(&config).is_ok());
}

// ── Cache instance validation tests ──

#[test]
fn test_validate_cache_instances_absent_flat_only_ok() {
    // Flat-only YAML: no `instances` key → empty map, flat values unchanged.
    let config = valid_config();
    assert!(config.cache.instances.is_empty());
    assert!(config.cache.enabled);
    assert_eq!(config.cache.backend, "memory");
    assert_eq!(config.cache.ttl_seconds, 3600);
    assert_eq!(config.cache.max_size, 10_000);
    assert!(config.cache.url.is_none());
    assert!(validate(&config).is_ok());
}

#[test]
fn test_validate_cache_instance_redis_without_url_rejected() {
    let mut config = valid_config();
    config.cache.instances.insert(
        "redis-cache".to_string(),
        CacheInstanceConfig {
            backend: "redis".into(),
            ..Default::default()
        },
    );
    let err = validate(&config).unwrap_err();
    assert!(matches!(err, ConfigError::Validation(_)));
    assert!(
        err.to_string()
            .contains("Cache instance 'redis-cache': url is required for backend 'redis'")
    );
}

#[test]
fn test_validate_cache_instance_valkey_without_url_rejected() {
    let mut config = valid_config();
    config.cache.instances.insert(
        "valkey-cache".to_string(),
        CacheInstanceConfig {
            backend: "valkey".into(),
            ..Default::default()
        },
    );
    let err = validate(&config).unwrap_err();
    assert!(matches!(err, ConfigError::Validation(_)));
    assert!(
        err.to_string()
            .contains("Cache instance 'valkey-cache': url is required for backend 'valkey'")
    );
}

#[test]
fn test_validate_cache_instance_response_zero_ttl_rejected() {
    let mut config = valid_config();
    config.cache.instances.insert(
        "response".to_string(),
        CacheInstanceConfig {
            backend: "memory".into(),
            ttl_seconds: 0,
            ..Default::default()
        },
    );
    let err = validate(&config).unwrap_err();
    assert!(matches!(err, ConfigError::Validation(_)));
    assert!(
        err.to_string()
            .contains("Cache instance 'response' TTL must be non-zero when caching is enabled")
    );
}

#[test]
fn test_validate_cache_instance_memory_no_url_ok() {
    let mut config = valid_config();
    config.cache.instances.insert(
        "session".to_string(),
        CacheInstanceConfig {
            backend: "memory".into(),
            ..Default::default()
        },
    );
    assert!(validate(&config).is_ok());
}

#[test]
fn test_validate_cache_instance_redis_with_url_ok() {
    let mut config = valid_config();
    config.cache.instances.insert(
        "response".to_string(),
        CacheInstanceConfig {
            backend: "redis".into(),
            url: Some("redis://localhost:6379".into()),
            ttl_seconds: 120,
            ..Default::default()
        },
    );
    assert!(validate(&config).is_ok());
}

#[test]
fn test_validate_cache_instance_non_response_zero_ttl_ok() {
    // ttl_seconds: 0 is only rejected for the reserved `response` instance.
    let mut config = valid_config();
    config.cache.instances.insert(
        "rate_limit".to_string(),
        CacheInstanceConfig {
            ttl_seconds: 0,
            ..Default::default()
        },
    );
    config.cache.instances.insert(
        "session".to_string(),
        CacheInstanceConfig {
            ttl_seconds: 0,
            ..Default::default()
        },
    );
    assert!(validate(&config).is_ok());
}

#[test]
fn test_validate_cache_instance_disabled_ignored() {
    // Disabled instances are treated as unconfigured: no url/ttl rules apply.
    let mut config = valid_config();
    config.cache.instances.insert(
        "rate_limit".to_string(),
        CacheInstanceConfig {
            backend: "redis".into(),
            enabled: false,
            url: None,
            ..Default::default()
        },
    );
    config.cache.instances.insert(
        "response".to_string(),
        CacheInstanceConfig {
            enabled: false,
            ttl_seconds: 0,
            ..Default::default()
        },
    );
    assert!(validate(&config).is_ok());
}

// ── MCP validation tests ──

#[test]
fn test_validate_mcp_disabled_no_validation() {
    let mut config = valid_config();
    config.mcp.enabled = false;
    config.mcp.servers.insert(
        "bad".to_string(),
        crate::schema::McpServerEntryConfig {
            url: "not-a-url".to_string(),
            api_key: None,
        },
    );
    assert!(validate(&config).is_ok());
}

#[test]
fn test_validate_mcp_server_empty_url_rejected() {
    let mut config = valid_config();
    config.mcp.enabled = true;
    config.mcp.servers.insert(
        "srv".to_string(),
        crate::schema::McpServerEntryConfig {
            url: String::new(),
            api_key: None,
        },
    );
    let err = validate(&config).unwrap_err();
    assert!(
        err.to_string()
            .contains("MCP server 'srv': URL must not be empty")
    );
}

#[test]
fn test_validate_mcp_server_invalid_url_scheme_rejected() {
    let mut config = valid_config();
    config.mcp.enabled = true;
    config.mcp.servers.insert(
        "srv".to_string(),
        crate::schema::McpServerEntryConfig {
            url: "ftp://example.com".to_string(),
            api_key: None,
        },
    );
    let err = validate(&config).unwrap_err();
    assert!(
        err.to_string()
            .contains("URL must start with http:// or https://")
    );
}

#[test]
fn test_validate_mcp_server_valid_urls_ok() {
    let mut config = valid_config();
    config.mcp.enabled = true;
    config.mcp.servers.insert(
        "a".to_string(),
        crate::schema::McpServerEntryConfig {
            url: "https://example.com".to_string(),
            api_key: None,
        },
    );
    config.mcp.servers.insert(
        "b".to_string(),
        crate::schema::McpServerEntryConfig {
            url: "http://localhost:3001".to_string(),
            api_key: None,
        },
    );
    assert!(validate(&config).is_ok());
}

#[test]
fn test_validate_mcp_governance_empty_key_id_rejected() {
    let mut config = valid_config();
    config.mcp.enabled = true;
    config.mcp.governance.keys.insert(
        String::new(),
        crate::schema::McpToolRuleConfig {
            allowed: Some(vec!["search".to_string()]),
            denied: None,
        },
    );
    let err = validate(&config).unwrap_err();
    assert!(
        err.to_string()
            .contains("MCP governance key ID must not be empty")
    );
}

#[test]
fn test_validate_mcp_governance_empty_team_id_rejected() {
    let mut config = valid_config();
    config.mcp.enabled = true;
    config.mcp.governance.teams.insert(
        String::new(),
        crate::schema::McpToolRuleConfig {
            allowed: None,
            denied: Some(vec!["admin".to_string()]),
        },
    );
    let err = validate(&config).unwrap_err();
    assert!(
        err.to_string()
            .contains("MCP governance team ID must not be empty")
    );
}

// ── Governance validation tests ──

#[test]
fn test_validate_governance_none_ok() {
    let mut config = valid_config();
    config.governance = None;
    assert!(validate(&config).is_ok());
}

#[test]
fn test_validate_governance_builtin_ok() {
    let mut config = valid_config();
    config.governance = Some(crate::schema::GovernanceConfig {
        enabled: true,
        engine: crate::schema::PolicyEngineType::Builtin,
        opa: None,
        mcp: Default::default(),
        a2a: Default::default(),
    });
    assert!(validate(&config).is_ok());
}

#[test]
fn test_validate_governance_opa_without_config_rejected() {
    let mut config = valid_config();
    config.governance = Some(crate::schema::GovernanceConfig {
        enabled: true,
        engine: crate::schema::PolicyEngineType::Opa,
        opa: None,
        mcp: Default::default(),
        a2a: Default::default(),
    });
    let err = validate(&config).unwrap_err();
    assert!(
        err.to_string()
            .contains("requires an 'opa' configuration section")
    );
}

#[test]
fn test_validate_governance_opa_invalid_url_rejected() {
    let mut config = valid_config();
    config.governance = Some(crate::schema::GovernanceConfig {
        enabled: true,
        engine: crate::schema::PolicyEngineType::Opa,
        opa: Some(crate::schema::OpaConfig {
            endpoint: "not-a-url".to_string(),
            ..Default::default()
        }),
        mcp: Default::default(),
        a2a: Default::default(),
    });
    let err = validate(&config).unwrap_err();
    assert!(err.to_string().contains("not a valid URL"));
}

#[test]
fn test_validate_governance_opa_zero_timeout_rejected() {
    let mut config = valid_config();
    config.governance = Some(crate::schema::GovernanceConfig {
        enabled: true,
        engine: crate::schema::PolicyEngineType::Opa,
        opa: Some(crate::schema::OpaConfig {
            endpoint: "http://localhost:8181".to_string(),
            timeout_ms: 0,
            ..Default::default()
        }),
        mcp: Default::default(),
        a2a: Default::default(),
    });
    let err = validate(&config).unwrap_err();
    assert!(
        err.to_string()
            .contains("timeout_ms must be greater than 0")
    );
}

#[test]
fn test_validate_governance_opa_valid_config_ok() {
    let mut config = valid_config();
    config.governance = Some(crate::schema::GovernanceConfig {
        enabled: true,
        engine: crate::schema::PolicyEngineType::Opa,
        opa: Some(crate::schema::OpaConfig {
            endpoint: "http://localhost:8181".to_string(),
            timeout_ms: 5000,
            ..Default::default()
        }),
        mcp: Default::default(),
        a2a: Default::default(),
    });
    assert!(validate(&config).is_ok());
}
