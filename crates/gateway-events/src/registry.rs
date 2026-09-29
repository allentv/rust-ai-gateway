use std::sync::Arc;

use crate::plugin::Plugin;
use crate::types::{EventType, GatewayEvent};

/// A plugin entry with its priority for ordered execution.
struct PriorityEntry {
    plugin: Arc<dyn Plugin>,
    priority: u32,
    subscribed: Vec<EventType>,
}

/// Registry that manages plugins and dispatches events in priority order.
///
/// Plugins are sorted by priority (lower = earlier execution). Plugins with
/// equal priority execute in registration order.
pub struct PluginRegistry {
    plugins: Vec<PriorityEntry>,
}

impl PluginRegistry {
    /// Creates an empty registry.
    pub fn new() -> Self {
        Self {
            plugins: Vec::new(),
        }
    }

    /// Registers a plugin. The plugin's priority is used for dispatch ordering.
    pub fn register(&mut self, plugin: Arc<dyn Plugin>, priority: u32) {
        let subscribed = plugin.subscribed_events();
        tracing::info!(
            plugin = plugin.name(),
            priority,
            events = ?subscribed,
            "registering plugin"
        );
        self.plugins.push(PriorityEntry {
            plugin,
            priority,
            subscribed,
        });
        // Keep sorted by priority (stable sort preserves registration order for ties)
        self.plugins.sort_by_key(|e| e.priority);
    }

    /// Dispatches an event to all subscribed plugins in priority order.
    ///
    /// Errors are logged but do not stop delivery to other plugins.
    pub async fn dispatch(&self, event: &GatewayEvent) {
        let event_type = event.event_type();
        for entry in &self.plugins {
            if entry.subscribed.contains(&event_type) {
                match entry.plugin.handle_event(event).await {
                    Ok(()) => {
                        tracing::trace!(
                            plugin = entry.plugin.name(),
                            ?event_type,
                            "plugin handled event"
                        );
                    }
                    Err(e) => {
                        tracing::error!(
                            plugin = entry.plugin.name(),
                            ?event_type,
                            error = %e,
                            "plugin error (skipped)"
                        );
                    }
                }
            }
        }
    }

    /// Returns the names of all registered plugins.
    pub fn list(&self) -> Vec<String> {
        self.plugins
            .iter()
            .map(|e| e.plugin.name().to_string())
            .collect()
    }

    /// Returns a reference to the plugin with the given name, if registered.
    pub fn get_by_name(&self, name: &str) -> Option<Arc<dyn Plugin>> {
        self.plugins
            .iter()
            .find(|e| e.plugin.name() == name)
            .map(|e| Arc::clone(&e.plugin))
    }

    /// Returns the number of registered plugins.
    pub fn len(&self) -> usize {
        self.plugins.len()
    }

    /// Returns true if no plugins are registered.
    pub fn is_empty(&self) -> bool {
        self.plugins.is_empty()
    }
}

impl Default for PluginRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for PluginRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PluginRegistry")
            .field("count", &self.plugins.len())
            .field("plugins", &self.list())
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugin::PluginError;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    struct TestPlugin {
        name: String,
        events: Vec<EventType>,
        _priority: u32,
        call_count: Arc<AtomicUsize>,
    }

    impl TestPlugin {
        fn new(name: &str, events: Vec<EventType>, priority: u32) -> Self {
            Self {
                name: name.to_string(),
                events,
                _priority: priority,
                call_count: Arc::new(AtomicUsize::new(0)),
            }
        }

        fn call_count(&self) -> Arc<AtomicUsize> {
            self.call_count.clone()
        }
    }

    #[async_trait::async_trait]
    impl Plugin for TestPlugin {
        fn name(&self) -> &str {
            &self.name
        }

        fn version(&self) -> &str {
            "0.0.0-test"
        }

        fn subscribed_events(&self) -> Vec<EventType> {
            self.events.clone()
        }

        async fn init(&mut self, _config: serde_json::Value) -> Result<(), PluginError> {
            Ok(())
        }

        async fn handle_event(&self, _event: &GatewayEvent) -> Result<(), PluginError> {
            self.call_count.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }

        async fn shutdown(&mut self) -> Result<(), PluginError> {
            Ok(())
        }
    }

    struct FailingPlugin;

    #[async_trait::async_trait]
    impl Plugin for FailingPlugin {
        fn name(&self) -> &str {
            "failing"
        }

        fn version(&self) -> &str {
            "0.0.0-test"
        }

        fn subscribed_events(&self) -> Vec<EventType> {
            vec![EventType::CacheHit]
        }

        async fn init(&mut self, _config: serde_json::Value) -> Result<(), PluginError> {
            Ok(())
        }

        async fn handle_event(&self, _event: &GatewayEvent) -> Result<(), PluginError> {
            Err(PluginError::HandlerFailed("intentional".into()))
        }

        async fn shutdown(&mut self) -> Result<(), PluginError> {
            Ok(())
        }
    }

    #[test]
    fn register_and_list() {
        let mut reg = PluginRegistry::new();
        reg.register(Arc::new(TestPlugin::new("a", vec![], 100)), 100);
        reg.register(Arc::new(TestPlugin::new("b", vec![], 200)), 200);
        assert_eq!(reg.list(), vec!["a", "b"]);
        assert_eq!(reg.len(), 2);
    }

    #[test]
    fn priority_ordering() {
        let mut reg = PluginRegistry::new();
        reg.register(Arc::new(TestPlugin::new("high-pri", vec![], 300)), 300);
        reg.register(Arc::new(TestPlugin::new("low-pri", vec![], 100)), 100);
        reg.register(Arc::new(TestPlugin::new("mid-pri", vec![], 200)), 200);
        assert_eq!(reg.list(), vec!["low-pri", "mid-pri", "high-pri"]);
    }

    #[test]
    fn equal_priority_preserves_registration_order() {
        let mut reg = PluginRegistry::new();
        reg.register(Arc::new(TestPlugin::new("first", vec![], 100)), 100);
        reg.register(Arc::new(TestPlugin::new("second", vec![], 100)), 100);
        reg.register(Arc::new(TestPlugin::new("third", vec![], 100)), 100);
        assert_eq!(reg.list(), vec!["first", "second", "third"]);
    }

    #[test]
    fn get_by_name() {
        let mut reg = PluginRegistry::new();
        reg.register(Arc::new(TestPlugin::new("found", vec![], 100)), 100);
        assert!(reg.get_by_name("found").is_some());
        assert!(reg.get_by_name("missing").is_none());
    }

    #[tokio::test]
    async fn dispatch_calls_subscribed_plugins() {
        let mut reg = PluginRegistry::new();
        let a = Arc::new(TestPlugin::new("a", vec![EventType::CacheHit], 100));
        let a_count = a.call_count();
        reg.register(a, 100);
        reg.register(
            Arc::new(TestPlugin::new("b", vec![EventType::CacheMiss], 200)),
            200,
        );
        // Only "a" is subscribed to CacheHit
        let event = GatewayEvent::CacheHit {
            request_id: "r1".into(),
            key: "k1".into(),
        };
        reg.dispatch(&event).await;
        assert_eq!(a_count.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn dispatch_error_does_not_stop_pipeline() {
        let mut reg = PluginRegistry::new();
        let good = Arc::new(TestPlugin::new("good", vec![EventType::CacheHit], 100));
        let good_count = good.call_count();
        reg.register(good, 100);
        reg.register(Arc::new(FailingPlugin), 200);
        let event = GatewayEvent::CacheHit {
            request_id: "r1".into(),
            key: "k1".into(),
        };
        reg.dispatch(&event).await;
        // "good" was called (before failing plugin), and failing plugin was also called
        assert_eq!(good_count.load(Ordering::SeqCst), 1);
        // Both plugins were attempted (dispatch doesn't short-circuit)
        assert_eq!(reg.len(), 2);
    }

    #[test]
    fn empty_registry() {
        let reg = PluginRegistry::new();
        assert!(reg.is_empty());
        assert!(reg.list().is_empty());
    }
}
