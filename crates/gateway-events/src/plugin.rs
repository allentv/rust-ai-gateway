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

    /// Execution priority (lower = earlier). Plugins with equal priority
    /// execute in registration order.
    fn priority(&self) -> u32 {
        1000 // default priority
    }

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

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    // ── PluginError ────────────────────────────────────────────────

    #[test]
    fn error_display_init_failed() {
        let err = PluginError::InitFailed("bad config".into());
        assert_eq!(err.to_string(), "plugin initialization failed: bad config");
    }

    #[test]
    fn error_display_handler_failed() {
        let err = PluginError::HandlerFailed("timeout".into());
        assert_eq!(err.to_string(), "event handler failed: timeout");
    }

    #[test]
    fn error_display_shutdown_failed() {
        let err = PluginError::ShutdownFailed("lock poison".into());
        assert_eq!(err.to_string(), "plugin shutdown failed: lock poison");
    }

    #[test]
    fn error_is_send_sync() {
        fn assert_send_sync<T: Send + Sync>() {}
        assert_send_sync::<PluginError>();
    }

    // ── Mock Plugin ────────────────────────────────────────────────

    struct MockPlugin {
        name: String,
        events: Vec<EventType>,
        init_config: std::sync::Mutex<Option<serde_json::Value>>,
        handled_events: std::sync::Mutex<Vec<GatewayEvent>>,
        fail_init: bool,
        fail_handle: bool,
    }

    impl MockPlugin {
        fn new(name: &str, events: Vec<EventType>) -> Self {
            Self {
                name: name.to_string(),
                events,
                init_config: std::sync::Mutex::new(None),
                handled_events: std::sync::Mutex::new(Vec::new()),
                fail_init: false,
                fail_handle: false,
            }
        }

        fn failing_init() -> Self {
            let mut s = Self::new("failing", vec![]);
            s.fail_init = true;
            s
        }

        fn failing_handle() -> Self {
            let mut s = Self::new("failing-handler", vec![EventType::CacheHit]);
            s.fail_handle = true;
            s
        }

        fn handled_events(&self) -> Vec<GatewayEvent> {
            self.handled_events.lock().unwrap().clone()
        }

        fn init_config(&self) -> Option<serde_json::Value> {
            self.init_config.lock().unwrap().clone()
        }
    }

    #[async_trait]
    impl Plugin for MockPlugin {
        fn name(&self) -> &str {
            &self.name
        }

        fn version(&self) -> &str {
            "0.0.0-test"
        }

        fn subscribed_events(&self) -> Vec<EventType> {
            self.events.clone()
        }

        async fn init(&mut self, config: serde_json::Value) -> Result<(), PluginError> {
            if self.fail_init {
                return Err(PluginError::InitFailed("intentional".into()));
            }
            *self.init_config.lock().unwrap() = Some(config);
            Ok(())
        }

        async fn handle_event(&self, event: &GatewayEvent) -> Result<(), PluginError> {
            if self.fail_handle {
                return Err(PluginError::HandlerFailed("intentional".into()));
            }
            self.handled_events.lock().unwrap().push(event.clone());
            Ok(())
        }

        async fn shutdown(&mut self) -> Result<(), PluginError> {
            Ok(())
        }
    }

    #[tokio::test]
    async fn mock_plugin_trait_roundtrip() {
        let mut plugin = MockPlugin::new("test", vec![EventType::CacheHit, EventType::CacheMiss]);
        let config = serde_json::json!({"key": "value"});

        // init stores config
        plugin.init(config.clone()).await.unwrap();
        assert_eq!(plugin.init_config(), Some(config));

        // handle_event stores events
        let event = GatewayEvent::CacheHit {
            request_id: "r1".into(),
            key: "k1".into(),
        };
        plugin.handle_event(&event).await.unwrap();
        assert_eq!(plugin.handled_events().len(), 1);

        // metadata
        assert_eq!(plugin.name(), "test");
        assert_eq!(plugin.version(), "0.0.0-test");
        assert_eq!(
            plugin.subscribed_events(),
            vec![EventType::CacheHit, EventType::CacheMiss]
        );

        // shutdown succeeds
        plugin.shutdown().await.unwrap();
    }

    #[tokio::test]
    async fn mock_plugin_init_failure() {
        let mut plugin = MockPlugin::failing_init();
        let err = plugin.init(serde_json::json!(null)).await.unwrap_err();
        assert!(matches!(err, PluginError::InitFailed(_)));
    }

    #[tokio::test]
    async fn mock_plugin_handle_failure() {
        let plugin = MockPlugin::failing_handle();
        let event = GatewayEvent::CacheHit {
            request_id: "r1".into(),
            key: "k1".into(),
        };
        let err = plugin.handle_event(&event).await.unwrap_err();
        assert!(matches!(err, PluginError::HandlerFailed(_)));
    }

    #[tokio::test]
    async fn plugin_is_object_safe() {
        // Verify Plugin can be used as a trait object (Box<dyn Plugin>).
        let _boxed: Box<dyn Plugin> = Box::new(MockPlugin::new("boxed", vec![]));
    }

    #[test]
    fn plugin_subscribed_events_empty_is_valid() {
        let plugin = MockPlugin::new("empty", vec![]);
        assert!(plugin.subscribed_events().is_empty());
    }

    #[test]
    fn plugin_subscribed_events_deduplication_via_set() {
        let plugin = MockPlugin::new(
            "dupes",
            vec![
                EventType::CacheHit,
                EventType::CacheHit,
                EventType::CacheMiss,
            ],
        );
        let set: HashSet<_> = plugin.subscribed_events().into_iter().collect();
        assert_eq!(set.len(), 2);
    }
}
