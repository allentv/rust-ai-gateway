use async_trait::async_trait;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use crate::plugin::{Plugin, PluginError};
use crate::types::{EventType, GatewayEvent};

/// Configuration for the provider health monitor plugin.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ProviderHealthMonitorConfig {}

/// Health status of a provider.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderHealth {
    pub name: String,
    pub healthy: bool,
}

/// Built-in plugin that tracks provider health state changes.
pub struct ProviderHealthMonitorPlugin {
    health_state: Mutex<HashMap<String, bool>>,
}

impl ProviderHealthMonitorPlugin {
    pub fn new() -> Self {
        Self {
            health_state: Mutex::new(HashMap::new()),
        }
    }

    /// Get current health status for all tracked providers.
    pub fn health_snapshot(&self) -> Vec<ProviderHealth> {
        let state = self.health_state.lock();
        state
            .iter()
            .map(|(name, &healthy)| ProviderHealth {
                name: name.clone(),
                healthy,
            })
            .collect()
    }

    /// Check if a specific provider is healthy.
    pub fn is_healthy(&self, provider: &str) -> Option<bool> {
        let state = self.health_state.lock();
        state.get(provider).copied()
    }
}

impl Default for ProviderHealthMonitorPlugin {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Plugin for ProviderHealthMonitorPlugin {
    fn name(&self) -> &str {
        "provider-health-monitor"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn priority(&self) -> u32 {
        400
    }

    fn subscribed_events(&self) -> Vec<EventType> {
        vec![EventType::ProviderHealthChanged]
    }

    async fn init(&mut self, _config: serde_json::Value) -> Result<(), PluginError> {
        tracing::info!("provider-health-monitor plugin initialized");
        Ok(())
    }

    async fn handle_event(&self, event: &GatewayEvent) -> Result<(), PluginError> {
        if let GatewayEvent::ProviderHealthChanged { name, healthy } = event {
            let mut state = self.health_state.lock();
            state.insert(name.clone(), *healthy);
            tracing::info!(
                provider = %name,
                healthy = healthy,
                tracked_providers = state.len(),
                "provider health updated"
            );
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
        let p = ProviderHealthMonitorPlugin::new();
        assert_eq!(p.name(), "provider-health-monitor");
        assert_eq!(p.priority(), 400);
    }

    #[test]
    fn initial_health_is_empty() {
        let p = ProviderHealthMonitorPlugin::new();
        assert!(p.health_snapshot().is_empty());
    }

    #[tokio::test]
    async fn tracks_provider_health() {
        let p = ProviderHealthMonitorPlugin::new();
        p.handle_event(&GatewayEvent::ProviderHealthChanged {
            name: "openai".into(),
            healthy: true,
        })
        .await
        .unwrap();
        assert_eq!(p.is_healthy("openai"), Some(true));

        p.handle_event(&GatewayEvent::ProviderHealthChanged {
            name: "openai".into(),
            healthy: false,
        })
        .await
        .unwrap();
        assert_eq!(p.is_healthy("openai"), Some(false));
    }

    #[tokio::test]
    async fn tracks_multiple_providers() {
        let p = ProviderHealthMonitorPlugin::new();
        p.handle_event(&GatewayEvent::ProviderHealthChanged {
            name: "openai".into(),
            healthy: true,
        })
        .await
        .unwrap();
        p.handle_event(&GatewayEvent::ProviderHealthChanged {
            name: "anthropic".into(),
            healthy: false,
        })
        .await
        .unwrap();

        let snapshot = p.health_snapshot();
        assert_eq!(snapshot.len(), 2);
    }
}
