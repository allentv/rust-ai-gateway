use std::collections::HashSet;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use async_trait::async_trait;

use super::PluginManager;
use crate::bus::EventBus;
use crate::plugin::{Plugin, PluginError};
use crate::types::{EventType, GatewayEvent};

/// A test plugin that counts events it receives.
struct CountingPlugin {
    name: &'static str,
    events: Vec<EventType>,
    count: Arc<AtomicUsize>,
}

impl CountingPlugin {
    fn new(name: &'static str, events: Vec<EventType>) -> (Self, Arc<AtomicUsize>) {
        let count = Arc::new(AtomicUsize::new(0));
        (
            Self {
                name,
                events,
                count: count.clone(),
            },
            count,
        )
    }
}

#[async_trait]
impl Plugin for CountingPlugin {
    fn name(&self) -> &str {
        self.name
    }

    fn version(&self) -> &str {
        "0.1.0"
    }

    fn subscribed_events(&self) -> Vec<EventType> {
        self.events.clone()
    }

    async fn init(&mut self, _config: serde_json::Value) -> Result<(), PluginError> {
        Ok(())
    }

    async fn handle_event(&self, _event: &GatewayEvent) -> Result<(), PluginError> {
        self.count.fetch_add(1, Ordering::SeqCst);
        Ok(())
    }

    async fn shutdown(&mut self) -> Result<(), PluginError> {
        Ok(())
    }
}

/// A plugin that fails on init.
struct FailingInitPlugin;

#[async_trait]
impl Plugin for FailingInitPlugin {
    fn name(&self) -> &str {
        "failing-init"
    }

    fn version(&self) -> &str {
        "0.1.0"
    }

    fn subscribed_events(&self) -> Vec<EventType> {
        vec![EventType::CacheHit]
    }

    async fn init(&mut self, _config: serde_json::Value) -> Result<(), PluginError> {
        Err(PluginError::InitFailed("intentional failure".into()))
    }

    async fn handle_event(&self, _event: &GatewayEvent) -> Result<(), PluginError> {
        Ok(())
    }

    async fn shutdown(&mut self) -> Result<(), PluginError> {
        Ok(())
    }
}

#[tokio::test]
async fn register_and_dispatch() {
    let bus = EventBus::new(16);
    let mgr = PluginManager::new(bus);

    let (plugin, count) = CountingPlugin::new("test", vec![EventType::CacheHit]);
    mgr.register(Box::new(plugin), serde_json::Value::Null)
        .await
        .unwrap();

    assert_eq!(mgr.plugin_count().await, 1);

    // Dispatch via the manager (not bus.publish).
    mgr.dispatch(&GatewayEvent::CacheHit {
        request_id: "r1".into(),
        key: "k".into(),
    })
    .await;

    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn plugin_receives_only_subscribed_events() {
    let bus = EventBus::new(16);
    let mgr = PluginManager::new(bus);

    // Plugin subscribes only to CacheMiss.
    let (plugin, count) = CountingPlugin::new("miss-only", vec![EventType::CacheMiss]);
    mgr.register(Box::new(plugin), serde_json::Value::Null)
        .await
        .unwrap();

    // Dispatch CacheHit — should NOT be received by this plugin.
    mgr.dispatch(&GatewayEvent::CacheHit {
        request_id: "r1".into(),
        key: "k".into(),
    })
    .await;
    assert_eq!(count.load(Ordering::SeqCst), 0);

    // Dispatch CacheMiss — should be received.
    mgr.dispatch(&GatewayEvent::CacheMiss {
        request_id: "r2".into(),
        key: "k".into(),
    })
    .await;
    assert_eq!(count.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn failing_init_returns_error() {
    let bus = EventBus::new(16);
    let mgr = PluginManager::new(bus);

    let result = mgr
        .register(Box::new(FailingInitPlugin), serde_json::Value::Null)
        .await;

    assert!(result.is_err());
    assert_eq!(mgr.plugin_count().await, 0);
}

#[tokio::test]
async fn shutdown_all_calls_plugin_shutdown() {
    let bus = EventBus::new(16);
    let mgr = PluginManager::new(bus);

    let (plugin, _) = CountingPlugin::new("shutdown-test", vec![EventType::CacheHit]);
    mgr.register(Box::new(plugin), serde_json::Value::Null)
        .await
        .unwrap();
    assert_eq!(mgr.plugin_count().await, 1);

    mgr.shutdown_all().await;
    assert_eq!(mgr.plugin_count().await, 0);
}
