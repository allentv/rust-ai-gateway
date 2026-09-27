use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// MCP server connection configuration.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServerEntryConfig {
    /// Server URL (e.g., "https://mcp-server.example.com").
    pub url: String,
    /// Optional API key for authenticating with the server.
    #[serde(default)]
    pub api_key: Option<String>,
}

/// Tool governance rule for a key or team.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpToolRuleConfig {
    /// Tools explicitly allowed. None means all tools allowed (unless denied).
    #[serde(default)]
    pub allowed: Option<Vec<String>>,
    /// Tools explicitly denied. Takes precedence over allowed.
    #[serde(default)]
    pub denied: Option<Vec<String>>,
}

/// MCP governance configuration.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct McpGovernanceConfig {
    /// Per-key tool governance rules.
    #[serde(default)]
    pub keys: HashMap<String, McpToolRuleConfig>,
    /// Per-team tool governance rules.
    #[serde(default)]
    pub teams: HashMap<String, McpToolRuleConfig>,
}

/// MCP gateway configuration.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct McpConfig {
    /// Whether MCP support is enabled.
    #[serde(default = "default_mcp_enabled")]
    pub enabled: bool,
    /// Registered MCP servers.
    #[serde(default)]
    pub servers: HashMap<String, McpServerEntryConfig>,
    /// Tool governance rules.
    #[serde(default)]
    pub governance: McpGovernanceConfig,
}

fn default_mcp_enabled() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn default_mcp_config() {
        let config = McpConfig::default();
        assert!(!config.enabled);
        assert!(config.servers.is_empty());
        assert!(config.governance.keys.is_empty());
        assert!(config.governance.teams.is_empty());
    }

    #[test]
    fn deserialize_full_config() {
        let json = json!({
            "enabled": true,
            "servers": {
                "my-tools": {
                    "url": "https://mcp.example.com",
                    "api_key": "secret"
                },
                "local": {
                    "url": "http://localhost:3001"
                }
            },
            "governance": {
                "keys": {
                    "vk_abc": {
                        "allowed": ["search", "fetch"],
                        "denied": ["admin"]
                    }
                },
                "teams": {
                    "data-team": {
                        "denied": ["admin_tool"]
                    }
                }
            }
        });

        let config: McpConfig = serde_json::from_value(json).unwrap();
        assert!(config.enabled);
        assert_eq!(config.servers.len(), 2);
        assert_eq!(config.servers["my-tools"].url, "https://mcp.example.com");
        assert_eq!(
            config.servers["my-tools"].api_key.as_deref(),
            Some("secret")
        );
        assert!(config.servers["local"].api_key.is_none());

        let key_rule = &config.governance.keys["vk_abc"];
        assert_eq!(
            key_rule.allowed.as_ref().unwrap(),
            &vec!["search".to_string(), "fetch".to_string()]
        );
        assert_eq!(
            key_rule.denied.as_ref().unwrap(),
            &vec!["admin".to_string()]
        );

        let team_rule = &config.governance.teams["data-team"];
        assert!(team_rule.allowed.is_none());
        assert_eq!(
            team_rule.denied.as_ref().unwrap(),
            &vec!["admin_tool".to_string()]
        );
    }

    #[test]
    fn deserialize_minimal_config() {
        let json = json!({
            "enabled": true,
            "servers": {}
        });
        let config: McpConfig = serde_json::from_value(json).unwrap();
        assert!(config.enabled);
        assert!(config.servers.is_empty());
        assert!(config.governance.keys.is_empty());
    }

    #[test]
    fn deserialize_default_when_missing() {
        let json = json!({});
        let config: McpConfig = serde_json::from_value(json).unwrap();
        assert!(!config.enabled);
    }
}
