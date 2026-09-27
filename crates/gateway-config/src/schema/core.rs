use serde::{Deserialize, Serialize};

/// Server configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    #[serde(default = "default_host")]
    pub host: String,
    #[serde(default = "default_port")]
    pub port: u16,
    #[serde(default = "default_workers")]
    pub workers: usize,
}

fn default_host() -> String {
    "0.0.0.0".to_string()
}

fn default_port() -> u16 {
    8080
}

fn default_workers() -> usize {
    std::thread::available_parallelism()
        .ok()
        .map(|n| n.get())
        .unwrap_or(4)
}

/// Provider configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    pub api_key: String,
    pub base_url: String,
    #[serde(default)]
    pub models: Vec<String>,
    #[serde(default)]
    pub rate_limit: Option<RateLimitConfig>,
    // Azure OpenAI specific fields
    #[serde(default)]
    pub deployment: Option<String>,
    #[serde(default)]
    pub api_version: Option<String>,
    // Google Vertex AI specific fields
    #[serde(default)]
    pub project: Option<String>,
    #[serde(default)]
    pub location: Option<String>,
    // AWS Bedrock specific fields
    #[serde(default)]
    pub access_key: Option<String>,
    #[serde(default)]
    pub secret_key: Option<String>,
    #[serde(default)]
    pub region: Option<String>,
}

/// Rate limiting configuration for a provider
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RateLimitConfig {
    pub requests_per_minute: Option<u32>,
    pub tokens_per_minute: Option<u32>,
}

/// Routing configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingConfig {
    pub default_provider: String,
    #[serde(default)]
    pub fallback_providers: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── ServerConfig ───────────────────────────────────────────────

    #[test]
    fn server_config_serde_roundtrip() {
        let cfg = ServerConfig {
            host: "127.0.0.1".into(),
            port: 3000,
            workers: 8,
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: ServerConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.host, "127.0.0.1");
        assert_eq!(decoded.port, 3000);
        assert_eq!(decoded.workers, 8);
    }

    #[test]
    fn server_config_partial_json_uses_defaults() {
        let json = r#"{"host": "localhost"}"#;
        let cfg: ServerConfig = serde_json::from_str(json).unwrap();
        assert_eq!(cfg.host, "localhost");
        assert_eq!(cfg.port, 8080); // default
        assert!(cfg.workers >= 1); // default from available_parallelism or 4
    }

    // ── ProviderConfig ─────────────────────────────────────────────

    #[test]
    fn provider_config_serde_roundtrip() {
        let cfg = ProviderConfig {
            api_key: "sk-abc".into(),
            base_url: "https://api.openai.com/v1".into(),
            models: vec!["gpt-4".into()],
            rate_limit: Some(RateLimitConfig {
                requests_per_minute: Some(60),
                tokens_per_minute: None,
            }),
            deployment: None,
            api_version: None,
            project: None,
            location: None,
            access_key: None,
            secret_key: None,
            region: None,
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: ProviderConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.api_key, "sk-abc");
        assert_eq!(decoded.models, vec!["gpt-4"]);
        assert!(decoded.rate_limit.is_some());
    }

    #[test]
    fn provider_config_optional_rate_limit() {
        let json = r#"{"api_key": "k", "base_url": "https://x.com"}"#;
        let cfg: ProviderConfig = serde_json::from_str(json).unwrap();
        assert!(cfg.rate_limit.is_none());
        assert!(cfg.models.is_empty()); // default
    }

    // ── RoutingConfig ──────────────────────────────────────────────

    #[test]
    fn routing_config_defaults() {
        let json = r#"{"default_provider": "openai"}"#;
        let cfg: RoutingConfig = serde_json::from_str(json).unwrap();
        assert_eq!(cfg.default_provider, "openai");
        assert!(cfg.fallback_providers.is_empty());
    }

    #[test]
    fn routing_config_with_fallbacks() {
        let cfg = RoutingConfig {
            default_provider: "openai".into(),
            fallback_providers: vec!["anthropic".into(), "google".into()],
        };
        let json = serde_json::to_string(&cfg).unwrap();
        let decoded: RoutingConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(decoded.fallback_providers.len(), 2);
    }
}
