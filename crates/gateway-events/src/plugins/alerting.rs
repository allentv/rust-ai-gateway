use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::plugin::{Plugin, PluginError};
use crate::types::{EventType, GatewayEvent};

/// Configuration for the alerting plugin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AlertingConfig {
    /// Webhook URL for sending alerts (optional).
    #[serde(default)]
    pub webhook_url: Option<String>,
    /// Error rate threshold (0.0-1.0) for alerting.
    #[serde(default = "default_error_threshold")]
    pub error_rate_threshold: f64,
    /// Latency threshold in milliseconds for alerting.
    #[serde(default = "default_latency_threshold")]
    pub latency_threshold_ms: u64,
}

fn default_error_threshold() -> f64 {
    0.1
}

fn default_latency_threshold() -> u64 {
    5000
}

/// Built-in plugin that alerts on errors and rate limit exceeded events.
pub struct AlertingPlugin {
    config: AlertingConfig,
}

impl AlertingPlugin {
    pub fn new() -> Self {
        Self {
            config: AlertingConfig {
                webhook_url: None,
                error_rate_threshold: default_error_threshold(),
                latency_threshold_ms: default_latency_threshold(),
            },
        }
    }
}

impl Default for AlertingPlugin {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Plugin for AlertingPlugin {
    fn name(&self) -> &str {
        "alerting"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn priority(&self) -> u32 {
        300
    }

    fn subscribed_events(&self) -> Vec<EventType> {
        vec![
            EventType::ErrorOccurred,
            EventType::RateLimitExceeded,
            EventType::ProviderHealthChanged,
        ]
    }

    async fn init(&mut self, config: serde_json::Value) -> Result<(), PluginError> {
        if !config.is_null() {
            self.config = serde_json::from_value(config).map_err(|e| PluginError::InitFailed(e.to_string()))?;
        }
        tracing::info!(
            webhook_url = ?self.config.webhook_url,
            "alerting plugin initialized"
        );
        Ok(())
    }

    async fn handle_event(&self, event: &GatewayEvent) -> Result<(), PluginError> {
        match event {
            GatewayEvent::ErrorOccurred {
                request_id,
                error,
                retryable,
            } => {
                tracing::warn!(
                    request_id = ?request_id,
                    error = %error,
                    retryable = retryable,
                    "ALERT: error occurred"
                );
                // In production, would POST to webhook_url if configured
            }
            GatewayEvent::RateLimitExceeded {
                request_id,
                provider,
                retry_after_secs,
            } => {
                tracing::warn!(
                    request_id = %request_id,
                    provider = %provider,
                    retry_after_secs = retry_after_secs,
                    "ALERT: rate limit exceeded"
                );
            }
            GatewayEvent::ProviderHealthChanged { name, healthy } => {
                if !healthy {
                    tracing::warn!(
                        provider = %name,
                        "ALERT: provider unhealthy"
                    );
                } else {
                    tracing::info!(
                        provider = %name,
                        "provider health restored"
                    );
                }
            }
            _ => {}
        }
        Ok(())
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
        let p = AlertingPlugin::new();
        assert_eq!(p.name(), "alerting");
        assert_eq!(p.priority(), 300);
    }

    #[test]
    fn subscribes_to_alert_events() {
        let p = AlertingPlugin::new();
        let events = p.subscribed_events();
        assert!(events.contains(&EventType::ErrorOccurred));
        assert!(events.contains(&EventType::RateLimitExceeded));
        assert!(events.contains(&EventType::ProviderHealthChanged));
    }

    #[tokio::test]
    async fn handle_error_event() {
        let p = AlertingPlugin::new();
        let event = GatewayEvent::ErrorOccurred {
            request_id: Some("r1".into()),
            error: "connection refused".into(),
            retryable: false,
        };
        p.handle_event(&event).await.unwrap();
    }

    #[tokio::test]
    async fn handle_rate_limit_event() {
        let p = AlertingPlugin::new();
        let event = GatewayEvent::RateLimitExceeded {
            request_id: "r1".into(),
            provider: "openai".into(),
            retry_after_secs: 30,
        };
        p.handle_event(&event).await.unwrap();
    }

    #[tokio::test]
    async fn handle_provider_unhealthy() {
        let p = AlertingPlugin::new();
        let event = GatewayEvent::ProviderHealthChanged {
            name: "openai".into(),
            healthy: false,
        };
        p.handle_event(&event).await.unwrap();
    }
}
