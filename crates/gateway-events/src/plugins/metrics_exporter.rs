use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::plugin::{Plugin, PluginError};
use crate::types::{EventType, GatewayEvent};

/// Configuration for the metrics exporter plugin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MetricsExporterConfig {
    /// Export interval in seconds (default: 60).
    #[serde(default = "default_export_interval")]
    pub export_interval: u64,
}

fn default_export_interval() -> u64 {
    60
}

/// Built-in plugin that records event counts via atomic counters.
///
/// In production, these would be OpenTelemetry instruments. For now,
/// we use atomics for simplicity and testability.
pub struct MetricsExporterPlugin {
    config: MetricsExporterConfig,
    request_count: AtomicU64,
    error_count: AtomicU64,
    cache_hit_count: AtomicU64,
    cache_miss_count: AtomicU64,
}

impl MetricsExporterPlugin {
    pub fn new() -> Self {
        Self {
            config: MetricsExporterConfig {
                export_interval: default_export_interval(),
            },
            request_count: AtomicU64::new(0),
            error_count: AtomicU64::new(0),
            cache_hit_count: AtomicU64::new(0),
            cache_miss_count: AtomicU64::new(0),
        }
    }

    /// Get current metrics snapshot.
    pub fn snapshot(&self) -> MetricsSnapshot {
        MetricsSnapshot {
            request_count: self.request_count.load(Ordering::Relaxed),
            error_count: self.error_count.load(Ordering::Relaxed),
            cache_hit_count: self.cache_hit_count.load(Ordering::Relaxed),
            cache_miss_count: self.cache_miss_count.load(Ordering::Relaxed),
        }
    }
}

impl Default for MetricsExporterPlugin {
    fn default() -> Self {
        Self::new()
    }
}

/// Snapshot of current metrics values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MetricsSnapshot {
    pub request_count: u64,
    pub error_count: u64,
    pub cache_hit_count: u64,
    pub cache_miss_count: u64,
}

#[async_trait]
impl Plugin for MetricsExporterPlugin {
    fn name(&self) -> &str {
        "metrics-exporter"
    }

    fn version(&self) -> &str {
        env!("CARGO_PKG_VERSION")
    }

    fn priority(&self) -> u32 {
        200
    }

    fn subscribed_events(&self) -> Vec<EventType> {
        vec![
            EventType::RequestReceived,
            EventType::ResponseReceived,
            EventType::ErrorOccurred,
            EventType::CacheHit,
            EventType::CacheMiss,
        ]
    }

    async fn init(&mut self, config: serde_json::Value) -> Result<(), PluginError> {
        if !config.is_null() {
            self.config = serde_json::from_value(config).map_err(|e| PluginError::InitFailed(e.to_string()))?;
        }
        tracing::info!(
            export_interval = self.config.export_interval,
            "metrics-exporter plugin initialized"
        );
        Ok(())
    }

    async fn handle_event(&self, event: &GatewayEvent) -> Result<(), PluginError> {
        match event {
            GatewayEvent::RequestReceived { .. } => {
                self.request_count.fetch_add(1, Ordering::Relaxed);
            }
            GatewayEvent::ErrorOccurred { .. } => {
                self.error_count.fetch_add(1, Ordering::Relaxed);
            }
            GatewayEvent::CacheHit { .. } => {
                self.cache_hit_count.fetch_add(1, Ordering::Relaxed);
            }
            GatewayEvent::CacheMiss { .. } => {
                self.cache_miss_count.fetch_add(1, Ordering::Relaxed);
            }
            _ => {}
        }
        Ok(())
    }

    async fn shutdown(&mut self) -> Result<(), PluginError> {
        let snap = self.snapshot();
        tracing::info!(
            requests = snap.request_count,
            errors = snap.error_count,
            cache_hits = snap.cache_hit_count,
            cache_misses = snap.cache_miss_count,
            "metrics-exporter final snapshot"
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plugin_name_and_priority() {
        let p = MetricsExporterPlugin::new();
        assert_eq!(p.name(), "metrics-exporter");
        assert_eq!(p.priority(), 200);
    }

    #[test]
    fn initial_snapshot_is_zero() {
        let p = MetricsExporterPlugin::new();
        let snap = p.snapshot();
        assert_eq!(snap.request_count, 0);
        assert_eq!(snap.error_count, 0);
        assert_eq!(snap.cache_hit_count, 0);
        assert_eq!(snap.cache_miss_count, 0);
    }

    #[tokio::test]
    async fn counts_requests_and_errors() {
        let p = MetricsExporterPlugin::new();
        p.handle_event(&GatewayEvent::RequestReceived {
            request_id: "r1".into(),
            context: crate::types::EventContext {
                event_type: EventType::RequestReceived,
                timestamp: chrono::Utc::now(),
                trace_id: "t1".into(),
                metadata: Default::default(),
            },
        })
        .await
        .unwrap();
        p.handle_event(&GatewayEvent::RequestReceived {
            request_id: "r2".into(),
            context: crate::types::EventContext {
                event_type: EventType::RequestReceived,
                timestamp: chrono::Utc::now(),
                trace_id: "t2".into(),
                metadata: Default::default(),
            },
        })
        .await
        .unwrap();
        p.handle_event(&GatewayEvent::ErrorOccurred {
            request_id: Some("r1".into()),
            error: "timeout".into(),
            retryable: true,
        })
        .await
        .unwrap();

        let snap = p.snapshot();
        assert_eq!(snap.request_count, 2);
        assert_eq!(snap.error_count, 1);
    }

    #[tokio::test]
    async fn counts_cache_hits_and_misses() {
        let p = MetricsExporterPlugin::new();
        p.handle_event(&GatewayEvent::CacheHit {
            request_id: "r1".into(),
            key: "k1".into(),
        })
        .await
        .unwrap();
        p.handle_event(&GatewayEvent::CacheMiss {
            request_id: "r2".into(),
            key: "k2".into(),
        })
        .await
        .unwrap();
        p.handle_event(&GatewayEvent::CacheHit {
            request_id: "r3".into(),
            key: "k1".into(),
        })
        .await
        .unwrap();

        let snap = p.snapshot();
        assert_eq!(snap.cache_hit_count, 2);
        assert_eq!(snap.cache_miss_count, 1);
    }
}
