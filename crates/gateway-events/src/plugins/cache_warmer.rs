use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::plugin::{Plugin, PluginError};
use crate::types::{EventType, GatewayEvent};

/// Configuration for the cache warmer plugin.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct CacheWarmerConfig {}

/// Built-in plugin placeholder for cache warming.
///
/// Cache warming is future work. This plugin currently logs ConfigReloaded events
/// as a no-op, demonstrating the plugin lifecycle.
pub struct CacheWarmerPlugin;

impl CacheWarmerPlugin {
    pub fn new() -> Self {
        Self
    }
}

impl Default for CacheWarmerPlugin {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl Plugin for CacheWarmerPlugin {
    fn name(&self) -> &str {
        "cache-warmer"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn priority(&self) -> u32 {
        500
    }

    fn subscribed_events(&self) -> Vec<EventType> {
        vec![EventType::ConfigReloaded]
    }

    async fn init(&mut self, _config: serde_json::Value) -> Result<(), PluginError> {
        tracing::info!("cache-warmer plugin initialized (placeholder)");
        Ok(())
    }

    async fn handle_event(&self, event: &GatewayEvent) -> Result<(), PluginError> {
        if let GatewayEvent::ConfigReloaded { timestamp } = event {
            tracing::debug!(timestamp = %timestamp, "cache-warmer: config reloaded (no-op)");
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
        let p = CacheWarmerPlugin::new();
        assert_eq!(p.name(), "cache-warmer");
        assert_eq!(p.priority(), 500);
    }

    #[test]
    fn subscribes_to_config_reloaded() {
        let p = CacheWarmerPlugin::new();
        let events = p.subscribed_events();
        assert_eq!(events.len(), 1);
        assert!(events.contains(&EventType::ConfigReloaded));
    }

    #[tokio::test]
    async fn handle_config_reloaded() {
        let p = CacheWarmerPlugin::new();
        let event = GatewayEvent::ConfigReloaded {
            timestamp: chrono::Utc::now(),
        };
        p.handle_event(&event).await.unwrap();
    }
}
