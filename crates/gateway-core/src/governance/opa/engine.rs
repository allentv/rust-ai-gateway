use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use moka::sync::Cache;

use super::client::OpaClient;
use crate::governance::{PolicyDecision, PolicyEngine, PolicyError, PolicyInput};
use gateway_config::schema::FallbackStrategy;

/// OPA-backed policy engine with fallback and caching.
pub struct OpaEngine {
    client: OpaClient,
    fallback: FallbackStrategy,
    /// Cache of recent decisions for cached fallback (keyed by input hash).
    cache: Cache<String, PolicyDecision>,
    /// Timestamp of last successful evaluation (epoch millis).
    last_success: Arc<AtomicU64>,
}

impl OpaEngine {
    /// Create a new OPA engine from config.
    pub fn new(endpoint: String, timeout_ms: u64, package: String, rule: String, fallback: FallbackStrategy) -> Self {
        let client = OpaClient::new(endpoint, timeout_ms, package, rule);
        let cache = Cache::builder()
            .max_capacity(1000)
            .time_to_live(Duration::from_secs(60))
            .build();

        Self {
            client,
            fallback,
            cache,
            last_success: Arc::new(AtomicU64::new(0)),
        }
    }

    fn cache_key(input: &PolicyInput) -> String {
        use sha2::{Digest, Sha256};
        let json = serde_json::to_vec(input).expect("PolicyInput always serializable");
        let hash = Sha256::digest(&json);
        format!("{hash:x}")
    }
}

#[async_trait::async_trait]
impl PolicyEngine for OpaEngine {
    async fn evaluate(&self, input: &PolicyInput) -> Result<PolicyDecision, PolicyError> {
        match self.client.evaluate(input).await {
            Ok(decision) => {
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_millis() as u64;
                self.last_success.store(now, Ordering::Relaxed);
                self.cache.insert(Self::cache_key(input), decision.clone());
                Ok(decision)
            }
            Err(err) => {
                tracing::warn!(error = %err, "OPA evaluation failed, applying fallback");
                match self.fallback {
                    FallbackStrategy::Deny => Ok(PolicyDecision::Deny {
                        reason: format!("OPA unavailable: {err}"),
                        status: 503,
                    }),
                    FallbackStrategy::Allow => Ok(PolicyDecision::Allow),
                    FallbackStrategy::Cached => {
                        let key = Self::cache_key(input);
                        match self.cache.get(&key) {
                            Some(decision) => Ok(decision),
                            None => Ok(PolicyDecision::Deny {
                                reason: "OPA unavailable, no cached decision".to_string(),
                                status: 503,
                            }),
                        }
                    }
                }
            }
        }
    }

    fn name(&self) -> &str {
        "opa"
    }

    fn is_healthy(&self) -> bool {
        let last = self.last_success.load(Ordering::Relaxed);
        if last == 0 {
            // No evaluations attempted yet — consider healthy.
            return true;
        }
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis() as u64;
        now.saturating_sub(last) < 60_000
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_input() -> PolicyInput {
        PolicyInput {
            method: "POST".to_string(),
            path: "/v1/chat/completions".to_string(),
            model: Some("gpt-4".to_string()),
            provider: Some("openai".to_string()),
            messages: None,
            headers: std::collections::HashMap::new(),
            user_id: Some("user-1".to_string()),
            team: Some("engineering".to_string()),
            virtual_key: Some("key-123".to_string()),
            metadata: None,
            estimated_cost: Some(0.05),
            token_count: Some(150),
            region: Some("us-east-1".to_string()),
            timestamp: "2026-09-27T10:00:00Z".to_string(),
        }
    }

    #[test]
    fn engine_construction() {
        let engine = OpaEngine::new(
            "http://localhost:8181".to_string(),
            5000,
            "gateway".to_string(),
            "allow".to_string(),
            FallbackStrategy::Deny,
        );
        assert_eq!(engine.name(), "opa");
        assert!(engine.is_healthy());
    }

    #[tokio::test]
    async fn evaluate_deny_fallback_on_unreachable() {
        let engine = OpaEngine::new(
            "http://127.0.0.1:19999".to_string(), // unreachable
            200,
            "gateway".to_string(),
            "allow".to_string(),
            FallbackStrategy::Deny,
        );
        let input = make_input();
        let decision = engine.evaluate(&input).await.unwrap();
        assert!(decision.is_deny());
    }

    #[tokio::test]
    async fn evaluate_allow_fallback_on_unreachable() {
        let engine = OpaEngine::new(
            "http://127.0.0.1:19999".to_string(),
            200,
            "gateway".to_string(),
            "allow".to_string(),
            FallbackStrategy::Allow,
        );
        let input = make_input();
        let decision = engine.evaluate(&input).await.unwrap();
        assert!(decision.is_allow());
    }

    #[tokio::test]
    async fn evaluate_cached_fallback_no_cache_miss() {
        let engine = OpaEngine::new(
            "http://127.0.0.1:19999".to_string(),
            200,
            "gateway".to_string(),
            "allow".to_string(),
            FallbackStrategy::Cached,
        );
        let input = make_input();
        let decision = engine.evaluate(&input).await.unwrap();
        // No cached decision, should deny
        assert!(decision.is_deny());
    }

    #[test]
    fn is_healthy_after_success() {
        let engine = OpaEngine::new(
            "http://localhost:8181".to_string(),
            5000,
            "gateway".to_string(),
            "allow".to_string(),
            FallbackStrategy::Deny,
        );
        assert!(engine.is_healthy()); // no evaluations yet

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64;
        engine.last_success.store(now, Ordering::Relaxed);
        assert!(engine.is_healthy());
    }

    #[test]
    fn is_unhealthy_after_stale() {
        let engine = OpaEngine::new(
            "http://localhost:8181".to_string(),
            5000,
            "gateway".to_string(),
            "allow".to_string(),
            FallbackStrategy::Deny,
        );
        // Set last success to 2 minutes ago
        let stale = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_millis() as u64
            - 120_000;
        engine.last_success.store(stale, Ordering::Relaxed);
        assert!(!engine.is_healthy());
    }

    #[test]
    fn cache_key_deterministic() {
        let input = make_input();
        let k1 = OpaEngine::cache_key(&input);
        let k2 = OpaEngine::cache_key(&input);
        assert_eq!(k1, k2);
    }

    #[test]
    fn cache_key_differs_for_different_input() {
        let mut a = make_input();
        a.model = Some("gpt-4".to_string());
        let mut b = make_input();
        b.model = Some("gpt-3.5-turbo".to_string());
        assert_ne!(OpaEngine::cache_key(&a), OpaEngine::cache_key(&b));
    }
}
