use super::{PolicyDecision, PolicyEngine, PolicyError};

/// Built-in policy engine — default engine that allows all requests.
///
/// This is a placeholder until the builtin engine from the governance spec is implemented.
pub struct BuiltinEngine;

#[async_trait::async_trait]
impl PolicyEngine for BuiltinEngine {
    async fn evaluate(&self, _input: &super::PolicyInput) -> Result<PolicyDecision, PolicyError> {
        Ok(PolicyDecision::Allow)
    }

    fn name(&self) -> &str {
        "builtin"
    }

    fn is_healthy(&self) -> bool {
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn builtin_engine_allows_all() {
        let engine = BuiltinEngine;
        let input = super::super::PolicyInput {
            method: "POST".to_string(),
            path: "/v1/chat/completions".to_string(),
            model: None,
            provider: None,
            messages: None,
            headers: std::collections::HashMap::new(),
            user_id: None,
            team: None,
            virtual_key: None,
            metadata: None,
            estimated_cost: None,
            token_count: None,
            region: None,
            timestamp: "2026-09-27T10:00:00Z".to_string(),
        };
        let decision = engine.evaluate(&input).await.unwrap();
        assert!(decision.is_allow());
    }

    #[test]
    fn builtin_engine_is_healthy() {
        assert!(BuiltinEngine.is_healthy());
    }

    #[test]
    fn builtin_engine_name() {
        assert_eq!(BuiltinEngine.name(), "builtin");
    }
}
