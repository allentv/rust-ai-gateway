use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::plugin::{Plugin, PluginError};
use crate::types::{EventType, GatewayEvent};

/// Configuration for a single header to inject.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeaderRule {
    /// Header name (e.g., "X-Custom-Header").
    pub name: String,
    /// Header value. Supports:
    /// - Static: `"value"`
    /// - Env var: `"${ENV_VAR}"`
    /// - Request header: `"{{request_header:X-Forwarded-For}}"`
    /// - Computed: `"{{trace_id}}"`
    pub value: String,
    /// Optional conditions — header only injected when all match.
    #[serde(default)]
    pub conditions: Vec<HeaderCondition>,
}

/// Condition for conditional header injection.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeaderCondition {
    /// Request header to check.
    pub header: String,
    /// Expected value for equality check.
    #[serde(default)]
    pub equals: Option<String>,
}

/// Configuration for the header injection plugin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HeaderInjectionConfig {
    /// Headers to inject.
    #[serde(default)]
    pub headers: Vec<HeaderRule>,
}

/// Built-in plugin that injects custom headers into requests.
pub struct HeaderInjectionPlugin {
    config: HeaderInjectionConfig,
}

impl HeaderInjectionPlugin {
    pub fn new() -> Self {
        Self {
            config: HeaderInjectionConfig {
                headers: Vec::new(),
            },
        }
    }

    /// Resolve a header value, handling env vars, request headers, and computed values.
    fn resolve_value(value: &str, trace_id: &str) -> String {
        if let Some(env_name) = value.strip_prefix("${").and_then(|s| s.strip_suffix('}')) {
            std::env::var(env_name).unwrap_or_default()
        } else if let Some(header_name) = value
            .strip_prefix("{{request_header:")
            .and_then(|s| s.strip_suffix("}}"))
        {
            // In a real implementation, this would read from the request.
            // For now, return empty string as placeholder.
            tracing::debug!(
                header = header_name,
                "request header forwarding (placeholder)"
            );
            String::new()
        } else if value == "{{trace_id}}" {
            trace_id.to_string()
        } else {
            value.to_string()
        }
    }

    /// Check if all conditions are met for a header.
    fn conditions_met(_conditions: &[HeaderCondition], _request_headers: &[(String, String)]) -> bool {
        // In a real implementation, this would check request headers.
        // For now, return true (all conditions met).
        true
    }
}

impl Default for HeaderInjectionPlugin {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Plugin for HeaderInjectionPlugin {
    fn name(&self) -> &str {
        "header-injection"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn priority(&self) -> u32 {
        100
    }

    fn subscribed_events(&self) -> Vec<EventType> {
        vec![EventType::RequestReceived]
    }

    async fn init(&mut self, config: serde_json::Value) -> Result<(), PluginError> {
        self.config = serde_json::from_value(config).map_err(|e| PluginError::InitFailed(e.to_string()))?;
        tracing::info!(
            headers = self.config.headers.len(),
            "header-injection plugin initialized"
        );
        Ok(())
    }

    async fn handle_event(&self, event: &GatewayEvent) -> Result<(), PluginError> {
        match event {
            GatewayEvent::RequestReceived { request_id, .. } => {
                let trace_id = request_id.clone();
                for rule in &self.config.headers {
                    if Self::conditions_met(&rule.conditions, &[]) {
                        let resolved = Self::resolve_value(&rule.value, &trace_id);
                        tracing::debug!(
                            header = %rule.name,
                            value = %resolved,
                            request_id = %request_id,
                            "injecting header"
                        );
                    }
                }
                Ok(())
            }
            _ => Ok(()),
        }
    }

    async fn shutdown(&mut self) -> Result<(), PluginError> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_name_and_priority() {
        let p = HeaderInjectionPlugin::new();
        assert_eq!(p.name(), "header-injection");
        assert_eq!(p.priority(), 100);
    }

    #[test]
    fn resolve_static_value() {
        let resolved = HeaderInjectionPlugin::resolve_value("hello", "trace-1");
        assert_eq!(resolved, "hello");
    }

    #[test]
    fn resolve_env_var() {
        // SAFETY: test-only, single-threaded test runner
        unsafe { std::env::set_var("TEST_HEADER_VALUE", "from-env") };
        let resolved = HeaderInjectionPlugin::resolve_value("${TEST_HEADER_VALUE}", "trace-1");
        assert_eq!(resolved, "from-env");
        unsafe { std::env::remove_var("TEST_HEADER_VALUE") };
    }

    #[test]
    fn resolve_trace_id() {
        let resolved = HeaderInjectionPlugin::resolve_value("{{trace_id}}", "trace-42");
        assert_eq!(resolved, "trace-42");
    }

    #[tokio::test]
    async fn init_with_config() {
        let mut p = HeaderInjectionPlugin::new();
        let config = serde_json::json!({
            "headers": [
                {"name": "X-Test", "value": "val"}
            ]
        });
        p.init(config).await.unwrap();
        assert_eq!(p.config.headers.len(), 1);
        assert_eq!(p.config.headers[0].name, "X-Test");
    }

    #[tokio::test]
    async fn handle_request_received() {
        let p = HeaderInjectionPlugin::new();
        let event = GatewayEvent::RequestReceived {
            request_id: "req-1".into(),
            context: crate::types::EventContext {
                event_type: crate::types::EventType::RequestReceived,
                timestamp: chrono::Utc::now(),
                trace_id: "trace-1".into(),
                metadata: Default::default(),
            },
        };
        // Should not error
        p.handle_event(&event).await.unwrap();
    }
}
