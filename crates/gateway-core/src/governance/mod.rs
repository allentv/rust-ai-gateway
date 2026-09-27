pub mod engine;
pub mod middleware;
pub mod opa;

use std::collections::HashMap;

use serde::{Deserialize, Serialize};

/// Input to the policy engine — carries all request context.
#[derive(Debug, Clone, Serialize)]
pub struct PolicyInput {
    /// HTTP method (GET, POST, etc.).
    pub method: String,
    /// Request path.
    pub path: String,
    /// Target model name.
    pub model: Option<String>,
    /// Target provider name.
    pub provider: Option<String>,
    /// Chat messages (serialized).
    pub messages: Option<Vec<serde_json::Value>>,
    /// Request headers (sensitive values redacted before OPA).
    pub headers: HashMap<String, String>,
    /// Authenticated user ID.
    pub user_id: Option<String>,
    /// Team assignment.
    pub team: Option<String>,
    /// Virtual key ID.
    pub virtual_key: Option<String>,
    /// Arbitrary metadata from the key or request.
    pub metadata: Option<HashMap<String, serde_json::Value>>,
    /// Estimated cost in USD.
    pub estimated_cost: Option<f64>,
    /// Estimated token count.
    pub token_count: Option<u32>,
    /// Request origin region.
    pub region: Option<String>,
    /// Request timestamp (ISO 8601).
    pub timestamp: String,
}

/// Policy engine decision.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PolicyDecision {
    /// Allow the request to proceed.
    Allow,
    /// Deny the request.
    Deny {
        /// Human-readable reason.
        reason: String,
        /// HTTP status code to return.
        status: u16,
    },
    /// Allow but log the decision.
    Log {
        /// Log level (info, warn, error).
        level: String,
    },
    /// Transform the request/response.
    Transform {
        /// Transform type (e.g., "redact").
        transform_type: String,
        /// Fields to transform.
        fields: Vec<String>,
    },
}

impl PolicyDecision {
    /// Returns true if this decision denies the request.
    pub fn is_deny(&self) -> bool {
        matches!(self, PolicyDecision::Deny { .. })
    }

    /// Returns true if this decision allows the request.
    pub fn is_allow(&self) -> bool {
        matches!(self, PolicyDecision::Allow)
    }
}

/// Errors from policy evaluation.
#[derive(Debug, thiserror::Error)]
pub enum PolicyError {
    /// OPA evaluation timed out.
    #[error("policy evaluation timed out after {0}ms")]
    Timeout(u64),

    /// Could not connect to the policy engine.
    #[error("connection error: {0}")]
    ConnectionError(String),

    /// Policy evaluation failed.
    #[error("evaluation error: {0}")]
    EvaluationError(String),

    /// Invalid policy engine configuration.
    #[error("configuration error: {0}")]
    ConfigError(String),
}

impl From<PolicyError> for crate::error::GatewayError {
    fn from(err: PolicyError) -> Self {
        match err {
            PolicyError::Timeout(ms) => crate::error::GatewayError::Timeout(ms),
            PolicyError::ConnectionError(msg) => {
                crate::error::GatewayError::Internal(format!("policy engine connection: {msg}"))
            }
            PolicyError::EvaluationError(msg) => {
                crate::error::GatewayError::Internal(format!("policy evaluation: {msg}"))
            }
            PolicyError::ConfigError(msg) => crate::error::GatewayError::Configuration(format!("policy engine: {msg}")),
        }
    }
}

/// Trait for policy evaluation backends.
#[async_trait::async_trait]
pub trait PolicyEngine: Send + Sync {
    /// Evaluate a policy decision for the given input.
    async fn evaluate(&self, input: &PolicyInput) -> Result<PolicyDecision, PolicyError>;

    /// Human-readable engine name (e.g., "builtin", "opa").
    fn name(&self) -> &str;

    /// Returns true if the engine is reachable and healthy.
    fn is_healthy(&self) -> bool;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn policy_decision_is_deny() {
        let d = PolicyDecision::Deny {
            reason: "blocked".to_string(),
            status: 403,
        };
        assert!(d.is_deny());
        assert!(!d.is_allow());
    }

    #[test]
    fn policy_decision_is_allow() {
        let d = PolicyDecision::Allow;
        assert!(d.is_allow());
        assert!(!d.is_deny());
    }

    #[test]
    fn policy_decision_log_not_deny_or_allow() {
        let d = PolicyDecision::Log {
            level: "warn".to_string(),
        };
        assert!(!d.is_deny());
        assert!(!d.is_allow());
    }

    #[test]
    fn policy_input_serializes_to_json() {
        let input = PolicyInput {
            method: "POST".to_string(),
            path: "/v1/chat/completions".to_string(),
            model: Some("gpt-4".to_string()),
            provider: Some("openai".to_string()),
            messages: None,
            headers: HashMap::new(),
            user_id: Some("user-1".to_string()),
            team: Some("engineering".to_string()),
            virtual_key: Some("key-123".to_string()),
            metadata: None,
            estimated_cost: Some(0.05),
            token_count: Some(150),
            region: Some("us-east-1".to_string()),
            timestamp: "2026-09-27T10:00:00Z".to_string(),
        };
        let json = serde_json::to_value(&input).unwrap();
        assert_eq!(json["method"], "POST");
        assert_eq!(json["model"], "gpt-4");
        assert_eq!(json["estimated_cost"], 0.05);
        assert_eq!(json["token_count"], 150);
    }

    #[test]
    fn policy_error_to_gateway_error() {
        let err = PolicyError::Timeout(5000);
        let gw: crate::error::GatewayError = err.into();
        let msg = gw.to_string();
        assert!(msg.contains("5000"));
    }

    #[test]
    fn policy_error_connection_to_gateway_error() {
        let err = PolicyError::ConnectionError("refused".to_string());
        let gw: crate::error::GatewayError = err.into();
        let msg = gw.to_string();
        assert!(msg.contains("refused"));
    }

    #[test]
    fn policy_error_evaluation_to_gateway_error() {
        let err = PolicyError::EvaluationError("bad rego".to_string());
        let gw: crate::error::GatewayError = err.into();
        let msg = gw.to_string();
        assert!(msg.contains("bad rego"));
    }

    #[test]
    fn policy_error_config_to_gateway_error() {
        let err = PolicyError::ConfigError("missing endpoint".to_string());
        let gw: crate::error::GatewayError = err.into();
        let msg = gw.to_string();
        assert!(msg.contains("missing endpoint"));
    }
}
