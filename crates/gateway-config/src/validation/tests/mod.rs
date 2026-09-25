mod env_vars_tests;
mod loading_tests;
mod validate_tests;

use crate::schema::GatewayConfig;

/// Creates a valid config for testing.
fn valid_config() -> GatewayConfig {
    let yaml = r#"
server:
  host: "0.0.0.0"
  port: 8080
  workers: 4
providers:
  openai:
    api_key: "test-key"
    base_url: "https://api.openai.com/v1"
    models:
      - gpt-4
routing:
  default_provider: "openai"
  fallback_providers: []
cache:
  enabled: true
  ttl_seconds: 3600
  max_size: 10000
"#;
    serde_yaml::from_str(yaml).unwrap()
}
