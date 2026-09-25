use std::collections::HashSet;

use tokio::sync::Mutex;

use crate::bus::EventBus;
use crate::plugin::{Plugin, PluginError};
use crate::types::GatewayEvent;

#[cfg(test)]
mod tests;

/// A registered plugin with its event filter set.
struct PluginEntry {
    plugin: Box<dyn Plugin>,
    subscribed: HashSet<crate::types::EventType>,
}

/// Manages the lifecycle of gateway plugins: registration, initialization,
/// event dispatch, and shutdown.
///
/// Plugins are registered with [`PluginManager::register`], and receive events
/// through [`dispatch`](PluginManager::dispatch) which filters events based on
/// each plugin's declared [`subscribed_events`](Plugin::subscribed_events).
pub struct PluginManager {
    #[allow(dead_code)]
    bus: EventBus,
    plugins: Mutex<Vec<PluginEntry>>,
}

impl PluginManager {
    /// Creates a new plugin manager backed by the given event bus.
    pub fn new(bus: EventBus) -> Self {
        Self {
            bus,
            plugins: Mutex::new(Vec::new()),
        }
    }

    /// Registers a plugin and initializes it with the given config.
    ///
    /// The plugin will only receive events matching its
    /// [`subscribed_events`](Plugin::subscribed_events) when dispatched via
    /// [`dispatch`](PluginManager::dispatch).
    pub async fn register(&self, mut plugin: Box<dyn Plugin>, config: serde_json::Value) -> Result<(), PluginError> {
        let subscribed: HashSet<_> = plugin.subscribed_events().into_iter().collect();

        plugin.init(config).await?;

        tracing::info!(
            plugin = plugin.name(),
            version = plugin.version(),
            "plugin registered"
        );

        self.plugins
            .lock()
            .await
            .push(PluginEntry { plugin, subscribed });

        Ok(())
    }

    /// Dispatches an event to all registered plugins that are subscribed to
    /// this event type.
    ///
    /// Each matching plugin's handler runs concurrently. Errors are logged but
    /// do not stop delivery to other plugins.
    pub async fn dispatch(&self, event: &GatewayEvent) {
        let plugins = self.plugins.lock().await;
        let event_type = event.event_type();
        for entry in plugins.iter() {
            if entry.subscribed.contains(&event_type)
                && let Err(e) = entry.plugin.handle_event(event).await
            {
                tracing::error!(
                    plugin = entry.plugin.name(),
                    error = %e,
                    "plugin event handler failed"
                );
            }
        }
    }

    /// Shuts down all registered plugins, calling each plugin's
    /// [`shutdown`](Plugin::shutdown) method.
    pub async fn shutdown_all(&self) {
        let mut plugins = self.plugins.lock().await;
        for mut entry in plugins.drain(..) {
            if let Err(e) = entry.plugin.shutdown().await {
                tracing::error!(
                    plugin = entry.plugin.name(),
                    error = %e,
                    "plugin shutdown failed"
                );
            }
        }
    }

    /// Returns the number of registered plugins.
    pub async fn plugin_count(&self) -> usize {
        self.plugins.lock().await.len()
    }
}

impl std::fmt::Debug for PluginManager {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PluginManager").finish_non_exhaustive()
    }
}
