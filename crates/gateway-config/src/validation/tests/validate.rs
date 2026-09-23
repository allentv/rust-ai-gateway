//! Tests for config validation rules.

use super::helpers::valid_config;
use crate::validation::{ConfigError, validate};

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
