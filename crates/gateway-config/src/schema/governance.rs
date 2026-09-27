use serde::{Deserialize, Serialize};

/// Engine backend for policy evaluation.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum PolicyEngineType {
    /// Built-in rule engine (default).
    #[default]
    Builtin,
    /// Open Policy Agent (OPA) external engine.
    Opa,
}

/// Fallback strategy when OPA is unreachable.
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FallbackStrategy {
    /// Deny all requests (secure default).
    #[default]
    Deny,
    /// Allow all requests.
    Allow,
    /// Use cached last-known decisions.
    Cached,
}

/// OPA bundle polling configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpaBundleConfig {
    /// Enable bundle polling.
    #[serde(default)]
    pub enabled: bool,
    /// Bundle URL to poll.
    #[serde(default)]
    pub url: String,
    /// Polling interval in seconds.
    #[serde(default = "default_bundle_poll_interval")]
    pub poll_interval_secs: u64,
}

impl Default for OpaBundleConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            url: String::new(),
            poll_interval_secs: default_bundle_poll_interval(),
        }
    }
}

fn default_bundle_poll_interval() -> u64 {
    60
}

/// OPA connection and evaluation configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OpaConfig {
    /// OPA server endpoint URL (e.g., "http://localhost:8181").
    pub endpoint: String,
    /// Request timeout in milliseconds.
    #[serde(default = "default_opa_timeout")]
    pub timeout_ms: u64,
    /// Fallback strategy when OPA is unreachable.
    #[serde(default)]
    pub fallback: FallbackStrategy,
    /// Bundle polling configuration.
    #[serde(default)]
    pub bundle: OpaBundleConfig,
    /// OPA package name (e.g., "gateway.auth").
    pub package: String,
    /// OPA rule name (e.g., "allow").
    pub rule: String,
}

impl Default for OpaConfig {
    fn default() -> Self {
        Self {
            endpoint: "http://localhost:8181".to_string(),
            timeout_ms: default_opa_timeout(),
            fallback: FallbackStrategy::default(),
            bundle: OpaBundleConfig::default(),
            package: "gateway".to_string(),
            rule: "allow".to_string(),
        }
    }
}

fn default_opa_timeout() -> u64 {
    5000
}

/// MCP-specific OPA governance configuration.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct McpOpaConfig {
    /// Enable OPA evaluation for MCP tools.
    #[serde(default)]
    pub enabled: bool,
    /// OPA package for MCP tool governance.
    #[serde(default)]
    pub package: String,
    /// OPA rule for MCP tool governance.
    #[serde(default)]
    pub rule: String,
}

/// A2A-specific OPA governance configuration.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct A2aOpaConfig {
    /// Enable OPA evaluation for A2A agents.
    #[serde(default)]
    pub enabled: bool,
    /// OPA package for A2A agent governance.
    #[serde(default)]
    pub package: String,
    /// OPA rule for A2A agent governance.
    #[serde(default)]
    pub rule: String,
}

/// MCP governance configuration (config rules + optional OPA).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct McpGovernanceOpaConfig {
    /// OPA evaluation settings for MCP tools.
    #[serde(default)]
    pub opa: McpOpaConfig,
}

/// A2A governance configuration (config rules + optional OPA).
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct A2aGovernanceOpaConfig {
    /// OPA evaluation settings for A2A agents.
    #[serde(default)]
    pub opa: A2aOpaConfig,
}

/// Top-level governance configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GovernanceConfig {
    /// Enable the governance policy engine.
    #[serde(default = "default_true")]
    pub enabled: bool,
    /// Policy engine backend.
    #[serde(default)]
    pub engine: PolicyEngineType,
    /// OPA engine configuration (required when engine = "opa").
    #[serde(default)]
    pub opa: Option<OpaConfig>,
    /// MCP tool governance with optional OPA.
    #[serde(default)]
    pub mcp: McpGovernanceOpaConfig,
    /// A2A agent governance with optional OPA.
    #[serde(default)]
    pub a2a: A2aGovernanceOpaConfig,
}

fn default_true() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn governance_config_defaults() {
        let config = GovernanceConfig {
            enabled: true,
            engine: PolicyEngineType::Builtin,
            opa: None,
            mcp: McpGovernanceOpaConfig::default(),
            a2a: A2aGovernanceOpaConfig::default(),
        };
        assert!(config.enabled);
        assert_eq!(config.engine, PolicyEngineType::Builtin);
        assert!(config.opa.is_none());
    }

    #[test]
    fn opa_config_defaults() {
        let config = OpaConfig::default();
        assert_eq!(config.endpoint, "http://localhost:8181");
        assert_eq!(config.timeout_ms, 5000);
        assert_eq!(config.fallback, FallbackStrategy::Deny);
        assert!(!config.bundle.enabled);
        assert_eq!(config.bundle.poll_interval_secs, 60);
    }

    #[test]
    fn fallback_strategy_default_is_deny() {
        assert_eq!(FallbackStrategy::default(), FallbackStrategy::Deny);
    }

    #[test]
    fn policy_engine_type_default_is_builtin() {
        assert_eq!(PolicyEngineType::default(), PolicyEngineType::Builtin);
    }

    #[test]
    fn serde_roundtrip_governance_config() {
        let config = GovernanceConfig {
            enabled: true,
            engine: PolicyEngineType::Opa,
            opa: Some(OpaConfig {
                endpoint: "http://opa:8181".to_string(),
                timeout_ms: 3000,
                fallback: FallbackStrategy::Cached,
                bundle: OpaBundleConfig {
                    enabled: true,
                    url: "http://opa:8181/bundles/gateway".to_string(),
                    poll_interval_secs: 30,
                },
                package: "gateway.auth".to_string(),
                rule: "allow".to_string(),
            }),
            mcp: McpGovernanceOpaConfig {
                opa: McpOpaConfig {
                    enabled: true,
                    package: "gateway.mcp".to_string(),
                    rule: "allow".to_string(),
                },
            },
            a2a: A2aGovernanceOpaConfig {
                opa: A2aOpaConfig {
                    enabled: true,
                    package: "gateway.a2a".to_string(),
                    rule: "allow".to_string(),
                },
            },
        };
        let json = serde_json::to_string(&config).unwrap();
        let deserialized: GovernanceConfig = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.engine, PolicyEngineType::Opa);
        assert_eq!(
            deserialized.opa.as_ref().unwrap().endpoint,
            "http://opa:8181"
        );
        assert_eq!(deserialized.opa.as_ref().unwrap().timeout_ms, 3000);
        assert_eq!(
            deserialized.opa.as_ref().unwrap().fallback,
            FallbackStrategy::Cached
        );
        assert!(deserialized.opa.as_ref().unwrap().bundle.enabled);
        assert_eq!(deserialized.mcp.opa.package, "gateway.mcp");
        assert_eq!(deserialized.a2a.opa.package, "gateway.a2a");
    }

    #[test]
    fn serde_roundtrip_minimal_config() {
        let json = r#"{"enabled":true,"engine":"builtin"}"#;
        let config: GovernanceConfig = serde_json::from_str(json).unwrap();
        assert!(config.enabled);
        assert_eq!(config.engine, PolicyEngineType::Builtin);
        assert!(config.opa.is_none());
    }

    #[test]
    fn serde_yaml_roundtrip() {
        let yaml = r#"
enabled: true
engine: opa
opa:
  endpoint: "http://localhost:8181"
  timeout_ms: 5000
  fallback: deny
  bundle:
    enabled: false
  package: "gateway"
  rule: "allow"
"#;
        let config: GovernanceConfig = serde_yaml::from_str(yaml).unwrap();
        assert!(config.enabled);
        assert_eq!(config.engine, PolicyEngineType::Opa);
        assert_eq!(config.opa.as_ref().unwrap().package, "gateway");
    }
}
