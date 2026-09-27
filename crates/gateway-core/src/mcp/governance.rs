use std::collections::HashMap;

use super::types::ToolRule;

/// Tool governance engine: checks per-key and per-team allow/deny rules.
///
/// Precedence (highest wins):
/// 1. Team deny list
/// 2. Team allow list
/// 3. Key deny list
/// 4. Key allow list
/// 5. Default: all tools allowed
#[derive(Debug, Clone, Default)]
pub struct ToolGovernance {
    /// Per-key tool rules.
    pub key_rules: HashMap<String, ToolRule>,
    /// Per-team tool rules.
    pub team_rules: HashMap<String, ToolRule>,
}

impl ToolGovernance {
    /// Create governance from config-level rule maps.
    pub fn from_config(key_rules: HashMap<String, ToolRule>, team_rules: HashMap<String, ToolRule>) -> Self {
        Self {
            key_rules,
            team_rules,
        }
    }

    /// Check whether `tool_name` is allowed for the given key and team.
    ///
    /// Returns `Ok(true)` if allowed, `Err` with a descriptive message if denied.
    pub fn is_allowed(&self, tool_name: &str, key_id: Option<&str>, team: Option<&str>) -> Result<bool, String> {
        // 1. Team deny (highest precedence)
        if let Some(team) = team
            && let Some(rule) = self.team_rules.get(team)
            && let Some(denied) = &rule.denied
            && denied.iter().any(|d| d == tool_name)
        {
            return Err(format!("tool '{tool_name}' is denied for team '{team}'"));
        }

        // 2. Team allow
        if let Some(team) = team
            && let Some(rule) = self.team_rules.get(team)
            && let Some(allowed) = &rule.allowed
        {
            if !allowed.iter().any(|a| a == tool_name) {
                return Err(format!(
                    "tool '{tool_name}' is not in allow list for team '{team}'"
                ));
            }
            return Ok(true);
        }

        // 3. Key deny
        if let Some(key_id) = key_id
            && let Some(rule) = self.key_rules.get(key_id)
            && let Some(denied) = &rule.denied
            && denied.iter().any(|d| d == tool_name)
        {
            return Err(format!("tool '{tool_name}' is denied for key '{key_id}'"));
        }

        // 4. Key allow
        if let Some(key_id) = key_id
            && let Some(rule) = self.key_rules.get(key_id)
            && let Some(allowed) = &rule.allowed
        {
            if !allowed.iter().any(|a| a == tool_name) {
                return Err(format!(
                    "tool '{tool_name}' is not in allow list for key '{key_id}'"
                ));
            }
            return Ok(true);
        }

        // 5. Default: all allowed
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn governance() -> ToolGovernance {
        let mut key_rules = HashMap::new();
        key_rules.insert(
            "key_limited".to_string(),
            ToolRule {
                allowed: Some(vec!["search".into(), "fetch".into()]),
                denied: None,
            },
        );
        key_rules.insert(
            "key_denied".to_string(),
            ToolRule {
                allowed: None,
                denied: Some(vec!["admin".into()]),
            },
        );

        let mut team_rules = HashMap::new();
        team_rules.insert(
            "team_limited".to_string(),
            ToolRule {
                allowed: Some(vec!["search".into()]),
                denied: None,
            },
        );
        team_rules.insert(
            "team_denied".to_string(),
            ToolRule {
                allowed: None,
                denied: Some(vec!["admin".into()]),
            },
        );

        ToolGovernance::from_config(key_rules, team_rules)
    }

    #[test]
    fn no_rules_allows_everything() {
        let gov = ToolGovernance::default();
        assert!(gov.is_allowed("anything", None, None).unwrap());
        assert!(
            gov.is_allowed("anything", Some("key1"), Some("team1"))
                .unwrap()
        );
    }

    #[test]
    fn key_allow_list_restricts() {
        let gov = governance();
        assert!(gov.is_allowed("search", Some("key_limited"), None).unwrap());
        assert!(gov.is_allowed("fetch", Some("key_limited"), None).unwrap());
        let err = gov
            .is_allowed("admin", Some("key_limited"), None)
            .unwrap_err();
        assert!(err.contains("not in allow list"));
    }

    #[test]
    fn key_deny_list_blocks() {
        let gov = governance();
        let err = gov
            .is_allowed("admin", Some("key_denied"), None)
            .unwrap_err();
        assert!(err.contains("denied for key"));
        assert!(gov.is_allowed("search", Some("key_denied"), None).unwrap());
    }

    #[test]
    fn team_deny_overrides_key_allow() {
        let gov = governance();
        let err = gov
            .is_allowed("admin", Some("key_limited"), Some("team_denied"))
            .unwrap_err();
        assert!(err.contains("denied for team"));
    }

    #[test]
    fn team_allow_restricts() {
        let gov = governance();
        assert!(
            gov.is_allowed("search", None, Some("team_limited"))
                .unwrap()
        );
        let err = gov
            .is_allowed("fetch", None, Some("team_limited"))
            .unwrap_err();
        assert!(err.contains("not in allow list for team"));
    }

    #[test]
    fn team_allow_overrides_key_deny() {
        let gov = governance();
        assert!(
            gov.is_allowed("search", Some("key_denied"), Some("team_limited"))
                .unwrap()
        );
    }

    #[test]
    fn no_key_no_team_allows_all() {
        let gov = governance();
        assert!(gov.is_allowed("admin", None, None).unwrap());
        assert!(gov.is_allowed("search", None, None).unwrap());
    }

    #[test]
    fn from_config_constructs_correctly() {
        let gov = ToolGovernance::from_config(HashMap::new(), HashMap::new());
        assert!(gov.key_rules.is_empty());
        assert!(gov.team_rules.is_empty());
    }
}

// ── OPA-backed tool governance ──

use std::sync::Arc;

use crate::governance::opa::OpaClient;
use crate::governance::{PolicyDecision, PolicyError, PolicyInput};

/// OPA input for MCP tool governance evaluation.
#[derive(Debug, Clone, serde::Serialize)]
pub struct McpGovernanceInput {
    pub action: String,
    pub tool_name: String,
    pub tool_arguments: Option<serde_json::Value>,
    pub virtual_key: Option<String>,
    pub team: Option<String>,
    pub user_id: Option<String>,
    pub metadata: Option<HashMap<String, serde_json::Value>>,
    pub timestamp: String,
}

/// Two-phase MCP tool governance: config rules first, then OPA.
///
/// Config deny short-circuits (no OPA call). Config allow or no-match → OPA evaluates.
pub struct McpToolGovernance {
    /// Config-level tool governance (fast path, in-memory).
    pub config: ToolGovernance,
    /// OPA client for advanced policy evaluation (optional).
    pub opa: Option<Arc<OpaClient>>,
    /// OPA package name.
    pub package: String,
    /// OPA rule name.
    pub rule: String,
}

impl McpToolGovernance {
    /// Create a new MCP tool governance instance.
    pub fn new(config: ToolGovernance, opa: Option<Arc<OpaClient>>, package: String, rule: String) -> Self {
        Self {
            config,
            opa,
            package,
            rule,
        }
    }

    /// Evaluate whether a tool call is allowed.
    ///
    /// Phase 1: Config rules (deny short-circuits).
    /// Phase 2: OPA evaluation (if configured and config allows).
    pub async fn evaluate(
        &self,
        tool_name: &str,
        key_id: Option<&str>,
        team: Option<&str>,
        user_id: Option<&str>,
        _arguments: Option<&serde_json::Value>,
    ) -> Result<bool, PolicyError> {
        // Phase 1: Config rules
        match self.config.is_allowed(tool_name, key_id, team) {
            Ok(true) => { /* config allows, proceed to OPA */ }
            Ok(false) => return Ok(false),
            Err(reason) => {
                tracing::info!(tool = tool_name, reason = %reason, "MCP tool denied by config");
                return Ok(false);
            }
        }

        // Phase 2: OPA evaluation (if configured)
        if let Some(opa) = &self.opa {
            let input = PolicyInput {
                method: "POST".to_string(),
                path: "/v1/mcp/tools/call".to_string(),
                model: None,
                provider: None,
                messages: None,
                headers: HashMap::new(),
                user_id: user_id.map(String::from),
                team: team.map(String::from),
                virtual_key: key_id.map(String::from),
                metadata: None,
                estimated_cost: None,
                token_count: None,
                region: None,
                timestamp: chrono::Utc::now().to_rfc3339(),
            };

            match opa.evaluate(&input).await {
                Ok(PolicyDecision::Allow) => Ok(true),
                Ok(PolicyDecision::Deny { reason, .. }) => {
                    tracing::info!(tool = tool_name, reason = %reason, "MCP tool denied by OPA");
                    Ok(false)
                }
                Ok(_) => Ok(true), // Log/Transform → allow
                Err(e) => {
                    tracing::warn!(error = %e, "OPA evaluation failed for MCP tool");
                    // On OPA failure, default to allow (config already passed)
                    Ok(true)
                }
            }
        } else {
            // No OPA configured, config passed → allow
            Ok(true)
        }
    }
}

#[cfg(test)]
mod opa_tests {
    use super::*;

    #[test]
    fn opa_input_serializes() {
        let input = McpGovernanceInput {
            action: "call".to_string(),
            tool_name: "search".to_string(),
            tool_arguments: Some(serde_json::json!({"query": "test"})),
            virtual_key: Some("key-1".to_string()),
            team: Some("engineering".to_string()),
            user_id: Some("user-1".to_string()),
            metadata: None,
            timestamp: "2026-09-27T10:00:00Z".to_string(),
        };
        let json = serde_json::to_value(&input).unwrap();
        assert_eq!(json["tool_name"], "search");
        assert_eq!(json["action"], "call");
    }

    #[tokio::test]
    async fn config_deny_short_circuits_no_opa() {
        let mut key_rules = HashMap::new();
        key_rules.insert(
            "key-1".to_string(),
            ToolRule {
                allowed: Some(vec!["search".to_string()]),
                denied: None,
            },
        );
        let config = ToolGovernance::from_config(key_rules, HashMap::new());
        let gov = McpToolGovernance::new(config, None, "gateway.mcp".into(), "allow".into());

        let result = gov
            .evaluate("admin", Some("key-1"), None, None, None)
            .await
            .unwrap();
        assert!(!result);
    }

    #[tokio::test]
    async fn config_allow_no_opa_allows() {
        let config = ToolGovernance::default();
        let gov = McpToolGovernance::new(config, None, "gateway.mcp".into(), "allow".into());

        let result = gov
            .evaluate("search", None, None, None, None)
            .await
            .unwrap();
        assert!(result);
    }
}
