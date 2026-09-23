use async_trait::async_trait;

use crate::types::{EventType, GatewayEvent};

/// Errors that plugins may return during their lifecycle.
#[derive(Debug, thiserror::Error)]
pub enum PluginError {
    #[error("plugin initialization failed: {0}")]
    InitFailed(String),

    #[error("event handler failed: {0}")]
    HandlerFailed(String),

    #[error("plugin shutdown failed: {0}")]
    ShutdownFailed(String),
}

/// Trait that every gateway plugin must implement.
///
/// Plugins are registered with the [`EventBus`](crate::bus::EventBus) and
/// receive only the events they declare interest in via
/// [`subscribed_events`](Plugin::subscribed_events).
#[async_trait]
pub trait Plugin: Send + Sync {
    /// Human-readable plugin name.
    fn name(&self) -> &str;

    /// Semver-compatible version string.
    fn version(&self) -> &str;

    /// The set of [`EventType`]s this plugin wants to receive.
    fn subscribed_events(&self) -> Vec<EventType>;

    /// Called once after the plugin is registered. Use `config` for any
    /// plugin-specific JSON configuration.
    async fn init(&mut self, config: serde_json::Value) -> Result<(), PluginError>;

    /// Invoked for every event this plugin is subscribed to.
    async fn handle_event(&self, event: &GatewayEvent) -> Result<(), PluginError>;

    /// Called when the gateway is shutting down. Perform any cleanup here.
    async fn shutdown(&mut self) -> Result<(), PluginError>;
}
