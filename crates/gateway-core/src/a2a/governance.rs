use std::collections::HashMap;

use crate::governance::opa::OpaClient;
use crate::governance::{PolicyDecision, PolicyError, PolicyInput};
use std::sync::Arc;

/// OPA input for A2A agent governance evaluation.
#[derive(Debug, Clone, serde::Serialize)]
pub struct A2aGovernanceInput {
    pub action: String,
    pub agent_id: String,
    pub agent_url: String,
    pub virtual_key: Option<String>,
    pub team: Option<String>,
    pub user_id: Option<String>,
    pub metadata: Option<HashMap<String, serde_json::Value>>,
    pub timestamp: String,
}

/// A2A agent governance: evaluates config rules first, then OPA.
pub struct A2aAgentGovernance {
    /// Allowed agents (config-level).
    pub allowed_agents: Vec<String>,
    /// Denied agents (config-level, takes precedence).
    pub denied_agents: Vec<String>,
    /// OPA client for advanced policy evaluation (optional).
    pub opa: Option<Arc<OpaClient>>,
    /// OPA package name.
    pub package: String,
    /// OPA rule name.
    pub rule: String,
}

impl A2aAgentGovernance {
    /// Create a new A2A agent governance instance.
    pub fn new(
        allowed_agents: Vec<String>,
        denied_agents: Vec<String>,
        opa: Option<Arc<OpaClient>>,
        package: String,
        rule: String,
    ) -> Self {
        Self {
            allowed_agents,
            denied_agents,
            opa,
            package,
            rule,
        }
    }

    /// Evaluate whether an agent call is allowed.
    pub async fn evaluate(
        &self,
        agent_id: &str,
        _agent_url: &str,
        key_id: Option<&str>,
        team: Option<&str>,
        user_id: Option<&str>,
    ) -> Result<bool, PolicyError> {
        // Phase 1: Config rules
        // Deny list takes precedence
        if self.denied_agents.iter().any(|d| d == agent_id) {
            tracing::info!(agent = agent_id, "A2A agent denied by config");
            return Ok(false);
        }

        // If allow list is non-empty, agent must be in it
        if !self.allowed_agents.is_empty() && !self.allowed_agents.iter().any(|a| a == agent_id) {
            tracing::info!(agent = agent_id, "A2A agent not in allow list");
            return Ok(false);
        }

        // Phase 2: OPA evaluation (if configured)
        if let Some(opa) = &self.opa {
            let input = PolicyInput {
                method: "POST".to_string(),
                path: "/v1/a2a/agents/call".to_string(),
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
                    tracing::info!(agent = agent_id, reason = %reason, "A2A agent denied by OPA");
                    Ok(false)
                }
                Ok(_) => Ok(true),
                Err(e) => {
                    tracing::warn!(error = %e, "OPA evaluation failed for A2A agent");
                    // On OPA failure, default to allow (config already passed)
                    Ok(true)
                }
            }
        } else {
            Ok(true)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deny_list_blocks() {
        let gov = A2aAgentGovernance::new(
            vec![],
            vec!["blocked-agent".to_string()],
            None,
            "gateway.a2a".into(),
            "allow".into(),
        );
        let rt = tokio::runtime::Runtime::new().unwrap();
        let result = rt.block_on(gov.evaluate("blocked-agent", "http://agent.test", None, None, None));
        assert!(!result.unwrap());
    }

    #[test]
    fn allow_list_restricts() {
        let gov = A2aAgentGovernance::new(
            vec!["approved-agent".to_string()],
            vec![],
            None,
            "gateway.a2a".into(),
            "allow".into(),
        );
        let rt = tokio::runtime::Runtime::new().unwrap();

        // Approved agent
        let result = rt.block_on(gov.evaluate("approved-agent", "http://agent.test", None, None, None));
        assert!(result.unwrap());

        // Unknown agent
        let result = rt.block_on(gov.evaluate("unknown-agent", "http://agent.test", None, None, None));
        assert!(!result.unwrap());
    }

    #[test]
    fn empty_lists_allow_all() {
        let gov = A2aAgentGovernance::new(vec![], vec![], None, "gateway.a2a".into(), "allow".into());
        let rt = tokio::runtime::Runtime::new().unwrap();
        let result = rt.block_on(gov.evaluate("any-agent", "http://agent.test", None, None, None));
        assert!(result.unwrap());
    }

    #[test]
    fn deny_overrides_allow() {
        let gov = A2aAgentGovernance::new(
            vec!["agent-1".to_string()],
            vec!["agent-1".to_string()],
            None,
            "gateway.a2a".into(),
            "allow".into(),
        );
        let rt = tokio::runtime::Runtime::new().unwrap();
        let result = rt.block_on(gov.evaluate("agent-1", "http://agent.test", None, None, None));
        assert!(!result.unwrap());
    }

    #[test]
    fn opa_input_serializes() {
        let input = A2aGovernanceInput {
            action: "call".to_string(),
            agent_id: "agent-1".to_string(),
            agent_url: "http://agent.test".to_string(),
            virtual_key: Some("key-1".to_string()),
            team: Some("engineering".to_string()),
            user_id: Some("user-1".to_string()),
            metadata: None,
            timestamp: "2026-09-27T10:00:00Z".to_string(),
        };
        let json = serde_json::to_value(&input).unwrap();
        assert_eq!(json["agent_id"], "agent-1");
        assert_eq!(json["action"], "call");
    }
}
