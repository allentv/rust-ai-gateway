use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::plugin::{Plugin, PluginError};
use crate::types::{EventType, GatewayEvent};

/// Configuration for the audit logger plugin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLoggerConfig {
    /// Minimum event type to log (default: log all).
    #[serde(default)]
    pub min_level: Option<String>,
}

/// Built-in plugin that logs all events for compliance auditing.
pub struct AuditLoggerPlugin {
    config: AuditLoggerConfig,
}

impl AuditLoggerPlugin {
    pub fn new() -> Self {
        Self {
            config: AuditLoggerConfig { min_level: None },
        }
    }
}

impl Default for AuditLoggerPlugin {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Plugin for AuditLoggerPlugin {
    fn name(&self) -> &str {
        "audit-logger"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn priority(&self) -> u32 {
        100
    }

    fn subscribed_events(&self) -> Vec<EventType> {
        vec![
            EventType::RequestReceived,
            EventType::RequestForwarded,
            EventType::ResponseReceived,
            EventType::ResponseSent,
            EventType::ErrorOccurred,
            EventType::ProviderHealthChanged,
            EventType::RateLimitExceeded,
        ]
    }

    async fn init(&mut self, config: serde_json::Value) -> Result<(), PluginError> {
        if !config.is_null() {
            self.config = serde_json::from_value(config).map_err(|e| PluginError::InitFailed(e.to_string()))?;
        }
        tracing::info!("audit-logger plugin initialized");
        Ok(())
    }

    async fn handle_event(&self, event: &GatewayEvent) -> Result<(), PluginError> {
        match event {
            GatewayEvent::RequestReceived { request_id, .. } => {
                tracing::info!(request_id = %request_id, "audit: request received");
            }
            GatewayEvent::RequestForwarded {
                request_id,
                provider,
                model,
            } => {
                tracing::info!(request_id = %request_id, provider = %provider, model = %model, "audit: request forwarded");
            }
            GatewayEvent::ResponseReceived {
                request_id,
                provider,
                latency_ms,
                tokens_used,
            } => {
                tracing::info!(
                    request_id = %request_id,
                    provider = %provider,
                    latency_ms = latency_ms,
                    tokens_used = ?tokens_used,
                    "audit: response received"
                );
            }
            GatewayEvent::ResponseSent {
                request_id,
                status_code,
            } => {
                tracing::info!(request_id = %request_id, status_code = status_code, "audit: response sent");
            }
            GatewayEvent::ErrorOccurred {
                request_id,
                error,
                retryable,
            } => {
                tracing::warn!(
                    request_id = ?request_id,
                    error = %error,
                    retryable = retryable,
                    "audit: error occurred"
                );
            }
            GatewayEvent::ProviderHealthChanged { name, healthy } => {
                tracing::info!(provider = %name, healthy = healthy, "audit: provider health changed");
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
                    "audit: rate limit exceeded"
                );
            }
            _ => {}
        }
        Ok(())
    }

    async fn shutdown(&mut self) -> Result<(), PluginError> {
        tracing::info!("audit-logger plugin shutting down");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_name_and_priority() {
        let p = AuditLoggerPlugin::new();
        assert_eq!(p.name(), "audit-logger");
        assert_eq!(p.priority(), 100);
    }

    #[test]
    fn subscribes_to_key_events() {
        let p = AuditLoggerPlugin::new();
        let events = p.subscribed_events();
        assert!(events.contains(&EventType::RequestReceived));
        assert!(events.contains(&EventType::ErrorOccurred));
        assert!(events.contains(&EventType::RateLimitExceeded));
    }

    #[tokio::test]
    async fn handle_events_without_error() {
        let p = AuditLoggerPlugin::new();
        let events = vec![
            GatewayEvent::RequestReceived {
                request_id: "r1".into(),
                context: crate::types::EventContext {
                    event_type: EventType::RequestReceived,
                    timestamp: chrono::Utc::now(),
                    trace_id: "t1".into(),
                    metadata: Default::default(),
                },
            },
            GatewayEvent::ResponseSent {
                request_id: "r1".into(),
                status_code: 200,
            },
            GatewayEvent::ErrorOccurred {
                request_id: Some("r1".into()),
                error: "test error".into(),
                retryable: false,
            },
        ];
        for event in &events {
            p.handle_event(event).await.unwrap();
        }
    }
}
