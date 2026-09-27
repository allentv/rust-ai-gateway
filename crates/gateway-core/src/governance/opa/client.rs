use crate::governance::{PolicyDecision, PolicyError, PolicyInput};
use std::time::Duration;

const SENSITIVE_HEADERS: &[&str] = &["authorization", "x-api-key", "cookie"];

/// HTTP client for OPA policy evaluation.
pub struct OpaClient {
    client: reqwest::Client,
    endpoint: String,
    timeout: Duration,
    package: String,
    rule: String,
}

impl OpaClient {
    /// Create a new OPA client from config.
    pub fn new(endpoint: String, timeout_ms: u64, package: String, rule: String) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_millis(timeout_ms))
            .build()
            .expect("failed to build reqwest client");

        Self {
            client,
            endpoint,
            timeout: Duration::from_millis(timeout_ms),
            package,
            rule,
        }
    }

    /// The OPA endpoint URL.
    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    /// The OPA package name.
    pub fn package(&self) -> &str {
        &self.package
    }

    /// The OPA rule name.
    pub fn rule(&self) -> &str {
        &self.rule
    }

    /// Redact sensitive headers before sending to OPA.
    pub fn redact_headers(
        headers: &std::collections::HashMap<String, String>,
    ) -> std::collections::HashMap<String, String> {
        headers
            .iter()
            .map(|(k, v)| {
                if SENSITIVE_HEADERS.contains(&k.to_lowercase().as_str()) {
                    (k.clone(), "[REDACTED]".to_string())
                } else {
                    (k.clone(), v.clone())
                }
            })
            .collect()
    }

    /// Evaluate a policy against OPA.
    pub async fn evaluate(&self, input: &PolicyInput) -> Result<PolicyDecision, PolicyError> {
        let url = format!("{}/v1/data/{}/{}", self.endpoint, self.package, self.rule);

        let redacted_input = serde_json::json!({
            "method": input.method,
            "path": input.path,
            "model": input.model,
            "provider": input.provider,
            "messages": input.messages,
            "headers": Self::redact_headers(&input.headers),
            "user_id": input.user_id,
            "team": input.team,
            "virtual_key": input.virtual_key,
            "metadata": input.metadata,
            "estimated_cost": input.estimated_cost,
            "token_count": input.token_count,
            "region": input.region,
            "timestamp": input.timestamp,
        });

        let body = serde_json::json!({ "input": redacted_input });

        let response = tokio::time::timeout(self.timeout, async {
            self.client
                .post(&url)
                .json(&body)
                .send()
                .await
                .map_err(|e| PolicyError::ConnectionError(e.to_string()))?
                .error_for_status()
                .map_err(|e| PolicyError::ConnectionError(e.to_string()))
        })
        .await
        .map_err(|_| PolicyError::Timeout(self.timeout.as_millis() as u64))?
        .map_err(|e| PolicyError::ConnectionError(e.to_string()))?;

        let json: serde_json::Value = response
            .json()
            .await
            .map_err(|e| PolicyError::EvaluationError(e.to_string()))?;

        parse_opa_result(&json)
    }
}

/// Parse OPA response JSON into a PolicyDecision.
fn parse_opa_result(json: &serde_json::Value) -> Result<PolicyDecision, PolicyError> {
    let result = json
        .get("result")
        .ok_or_else(|| PolicyError::EvaluationError("missing 'result' field".to_string()))?;

    match result {
        serde_json::Value::Bool(true) => Ok(PolicyDecision::Allow),
        serde_json::Value::Bool(false) => Ok(PolicyDecision::Deny {
            reason: "denied by OPA".to_string(),
            status: 403,
        }),
        serde_json::Value::Object(map) => {
            // Handle { "allow": true/false } shape
            if let Some(allow) = map.get("allow") {
                if allow.as_bool() == Some(true) {
                    return Ok(PolicyDecision::Allow);
                }
                return Ok(PolicyDecision::Deny {
                    reason: map
                        .get("reason")
                        .and_then(|r| r.as_str())
                        .unwrap_or("denied by OPA")
                        .to_string(),
                    status: map.get("status").and_then(|s| s.as_u64()).unwrap_or(403) as u16,
                });
            }

            // Handle { "action": "deny", "reason": "..." } shape
            if let Some(action) = map.get("action").and_then(|a| a.as_str()) {
                match action {
                    "allow" => Ok(PolicyDecision::Allow),
                    "deny" => Ok(PolicyDecision::Deny {
                        reason: map
                            .get("reason")
                            .and_then(|r| r.as_str())
                            .unwrap_or("denied by OPA")
                            .to_string(),
                        status: map.get("status").and_then(|s| s.as_u64()).unwrap_or(403) as u16,
                    }),
                    "log" => Ok(PolicyDecision::Log {
                        level: map
                            .get("level")
                            .and_then(|l| l.as_str())
                            .unwrap_or("info")
                            .to_string(),
                    }),
                    "transform" => {
                        let fields = map
                            .get("fields")
                            .and_then(|f| f.as_array())
                            .map(|arr| {
                                arr.iter()
                                    .filter_map(|v| v.as_str().map(String::from))
                                    .collect()
                            })
                            .unwrap_or_default();
                        Ok(PolicyDecision::Transform {
                            transform_type: map
                                .get("transform_type")
                                .and_then(|t| t.as_str())
                                .unwrap_or("redact")
                                .to_string(),
                            fields,
                        })
                    }
                    other => Ok(PolicyDecision::Deny {
                        reason: format!("unknown OPA action: {other}"),
                        status: 403,
                    }),
                }
            } else {
                Err(PolicyError::EvaluationError(format!(
                    "unexpected OPA result object: {result}"
                )))
            }
        }
        other => Err(PolicyError::EvaluationError(format!(
            "unexpected OPA result type: {other}"
        ))),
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
    fn parse_bool_true() {
        let json = serde_json::json!({"result": true});
        assert!(parse_opa_result(&json).unwrap().is_allow());
    }

    #[test]
    fn parse_bool_false() {
        let json = serde_json::json!({"result": false});
        assert!(parse_opa_result(&json).unwrap().is_deny());
    }

    #[test]
    fn parse_object_allow() {
        let json = serde_json::json!({"result": {"allow": true}});
        assert!(parse_opa_result(&json).unwrap().is_allow());
    }

    #[test]
    fn parse_object_deny_with_reason() {
        let json = serde_json::json!({"result": {"allow": false, "reason": "not allowed", "status": 403}});
        let d = parse_opa_result(&json).unwrap();
        assert!(d.is_deny());
    }

    #[test]
    fn parse_action_allow() {
        let json = serde_json::json!({"result": {"action": "allow"}});
        assert!(parse_opa_result(&json).unwrap().is_allow());
    }

    #[test]
    fn parse_action_deny() {
        let json = serde_json::json!({"result": {"action": "deny", "reason": "blocked"}});
        let d = parse_opa_result(&json).unwrap();
        assert!(d.is_deny());
    }

    #[test]
    fn parse_action_log() {
        let json = serde_json::json!({"result": {"action": "log", "level": "warn"}});
        let d = parse_opa_result(&json).unwrap();
        match d {
            PolicyDecision::Log { level } => assert_eq!(level, "warn"),
            _ => panic!("expected Log"),
        }
    }

    #[test]
    fn parse_action_transform() {
        let json = serde_json::json!({"result": {"action": "transform", "transform_type": "redact", "fields": ["email", "phone"]}});
        let d = parse_opa_result(&json).unwrap();
        match d {
            PolicyDecision::Transform {
                transform_type,
                fields,
            } => {
                assert_eq!(transform_type, "redact");
                assert_eq!(fields, vec!["email".to_string(), "phone".to_string()]);
            }
            _ => panic!("expected Transform"),
        }
    }

    #[test]
    fn parse_missing_result() {
        let json = serde_json::json!({});
        assert!(parse_opa_result(&json).is_err());
    }

    #[test]
    fn header_redaction() {
        let mut headers = std::collections::HashMap::new();
        headers.insert("content-type".to_string(), "application/json".to_string());
        headers.insert("Authorization".to_string(), "Bearer token123".to_string());
        headers.insert("X-Api-Key".to_string(), "secret".to_string());
        headers.insert("Cookie".to_string(), "session=abc".to_string());

        let redacted = OpaClient::redact_headers(&headers);
        assert_eq!(redacted["content-type"], "application/json");
        assert_eq!(redacted["Authorization"], "[REDACTED]");
        assert_eq!(redacted["X-Api-Key"], "[REDACTED]");
        assert_eq!(redacted["Cookie"], "[REDACTED]");
    }

    #[test]
    fn client_construction() {
        let client = OpaClient::new(
            "http://localhost:8181".to_string(),
            5000,
            "gateway.auth".to_string(),
            "allow".to_string(),
        );
        assert_eq!(client.endpoint(), "http://localhost:8181");
        assert_eq!(client.package(), "gateway.auth");
        assert_eq!(client.rule(), "allow");
    }
}
