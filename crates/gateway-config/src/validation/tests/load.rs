//! Tests for config file loading (YAML, TOML, JSON, auto-detect, errors).

use crate::validation::{ConfigError, load_config, load_from_json, load_from_toml, load_from_yaml};

#[test]
fn test_load_from_yaml_valid() {
    let dir = std::env::temp_dir().join("gateway_test_yaml");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("test.yaml");
    let yaml = r#"
server:
  host: "127.0.0.1"
  port: 9090
  workers: 2
providers:
  openai:
    api_key: "sk-test"
    base_url: "https://api.openai.com/v1"
    models:
      - gpt-4
routing:
  default_provider: "openai"
  fallback_providers: []
"#;
    std::fs::write(&path, yaml).unwrap();
    let config = load_from_yaml(&path).unwrap();
    assert_eq!(config.server.port, 9090);
    assert_eq!(config.server.host, "127.0.0.1");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn test_load_from_toml_valid() {
    let dir = std::env::temp_dir().join("gateway_test_toml");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("test.toml");
    let toml = r#"
[server]
host = "127.0.0.1"
port = 9090
workers = 2

[providers.openai]
api_key = "sk-test"
base_url = "https://api.openai.com/v1"
models = ["gpt-4"]

[routing]
default_provider = "openai"
fallback_providers = []
"#;
    std::fs::write(&path, toml).unwrap();
    let config = load_from_toml(&path).unwrap();
    assert_eq!(config.server.port, 9090);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn test_load_from_json_valid() {
    let dir = std::env::temp_dir().join("gateway_test_json");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("test.json");
    let json = r#"{
        "server": {
            "host": "127.0.0.1",
            "port": 9090,
            "workers": 2
        },
        "providers": {
            "openai": {
                "api_key": "sk-test",
                "base_url": "https://api.openai.com/v1",
                "models": ["gpt-4"]
            }
        },
        "routing": {
            "default_provider": "openai",
            "fallback_providers": []
        }
    }"#;
    std::fs::write(&path, json).unwrap();
    let config = load_from_json(&path).unwrap();
    assert_eq!(config.server.port, 9090);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn test_load_config_auto_detect_yaml() {
    let dir = std::env::temp_dir().join("gateway_test_auto");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.yaml");
    let yaml = r#"
server:
  host: "0.0.0.0"
  port: 3000
  workers: 1
providers:
  openai:
    api_key: "key"
    base_url: "https://api.openai.com/v1"
routing:
  default_provider: "openai"
"#;
    std::fs::write(&path, yaml).unwrap();
    let config = load_config(&path).unwrap();
    assert_eq!(config.server.port, 3000);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn test_load_config_auto_detect_toml() {
    let dir = std::env::temp_dir().join("gateway_test_auto_toml");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.toml");
    let toml = r#"
[server]
host = "0.0.0.0"
port = 3000
workers = 1

[providers.openai]
api_key = "key"
base_url = "https://api.openai.com/v1"

[routing]
default_provider = "openai"
"#;
    std::fs::write(&path, toml).unwrap();
    let config = load_config(&path).unwrap();
    assert_eq!(config.server.port, 3000);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn test_load_config_auto_detect_json() {
    let dir = std::env::temp_dir().join("gateway_test_auto_json");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.json");
    let json = r#"{
        "server": { "host": "0.0.0.0", "port": 3000, "workers": 1 },
        "providers": { "openai": { "api_key": "key", "base_url": "https://api.openai.com/v1" } },
        "routing": { "default_provider": "openai" }
    }"#;
    std::fs::write(&path, json).unwrap();
    let config = load_config(&path).unwrap();
    assert_eq!(config.server.port, 3000);
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn test_load_config_unsupported_extension() {
    let dir = std::env::temp_dir().join("gateway_test_unsupported");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.xml");
    std::fs::write(&path, "<config/>").unwrap();
    let err = load_config(&path).unwrap_err();
    assert!(err.to_string().contains("Unsupported"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn test_load_config_no_extension() {
    let dir = std::env::temp_dir().join("gateway_test_noext");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config");
    std::fs::write(&path, "data").unwrap();
    let err = load_config(&path).unwrap_err();
    assert!(err.to_string().contains("No file extension"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn test_load_config_file_not_found() {
    let result = load_config("/nonexistent/path/config.yaml");
    assert!(result.is_err());
    assert!(matches!(result.unwrap_err(), ConfigError::FileRead(_)));
}

#[test]
fn test_load_from_yaml_invalid_yaml() {
    let dir = std::env::temp_dir().join("gateway_test_bad_yaml");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("bad.yaml");
    std::fs::write(&path, "{{{{invalid yaml}}}}").unwrap();
    let err = load_from_yaml(&path).unwrap_err();
    assert!(matches!(err, ConfigError::Parse(_)));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn test_load_from_yaml_validation_failure() {
    let dir = std::env::temp_dir().join("gateway_test_invalid_yaml");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("invalid.yaml");
    let yaml = r#"
server:
  host: "0.0.0.0"
  port: 0
  workers: 1
providers: {}
routing:
  default_provider: "none"
"#;
    std::fs::write(&path, yaml).unwrap();
    let err = load_from_yaml(&path).unwrap_err();
    assert!(matches!(err, ConfigError::Validation(_)));
    std::fs::remove_dir_all(&dir).unwrap();
}
