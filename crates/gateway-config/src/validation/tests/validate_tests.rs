use super::super::*;
use super::valid_config;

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
