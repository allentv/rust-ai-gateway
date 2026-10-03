use std::collections::{HashMap, VecDeque};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::plugin::{Plugin, PluginError};
use crate::types::{AuditRecord, EventType, GatewayEvent};

/// Default number of audit records retained in the in-memory buffer.
const DEFAULT_BUFFER_CAPACITY: usize = 10_000;
/// Lower bound for the configured buffer capacity.
const MIN_BUFFER_CAPACITY: usize = 1;
/// Upper bound for the configured buffer capacity.
const MAX_BUFFER_CAPACITY: usize = 100_000;

/// Configuration for the audit logger plugin.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditLoggerConfig {
    /// Minimum event type to log (default: log all).
    #[serde(default)]
    pub min_level: Option<String>,
    /// Maximum number of audit records retained in the in-memory buffer.
    /// Clamped to `1..=100_000` during `init`.
    #[serde(default = "default_buffer_capacity")]
    pub buffer_capacity: usize,
}

fn default_buffer_capacity() -> usize {
    DEFAULT_BUFFER_CAPACITY
}

/// Sink that receives terminal-state audit records.
///
/// Implement this trait to persist audit records to a durable store
/// (PostgreSQL, ClickHouse, S3, ...). A record is forwarded when its request
/// reaches a terminal state (`ResponseSent` or `ErrorOccurred`), at most once
/// across all sinks. Terminal records that occurred before a sink was
/// installed are backfilled when [`AuditLoggerPlugin::set_sink`] installs one.
pub trait AuditSink: Send + Sync {
    /// Called once per terminal-state audit record, outside the plugin lock.
    fn record(&self, record: &AuditRecord);
}

/// A buffered audit record plus forwarding bookkeeping.
struct BufferedRecord {
    record: AuditRecord,
    /// Whether the request reached a terminal state (`ResponseSent`/`ErrorOccurred`).
    terminal: bool,
    /// Whether this record has been handed to an [`AuditSink`] (exactly-once guard).
    forwarded: bool,
}

/// Plugin state guarded by a single `Mutex`. All operations are synchronous;
/// the lock is never held across an `.await`.
#[derive(Default)]
struct Inner {
    buffer: VecDeque<BufferedRecord>,
    sink: Option<Arc<dyn AuditSink>>,
}

/// Built-in plugin that logs all events for compliance auditing.
pub struct AuditLoggerPlugin {
    config: AuditLoggerConfig,
    inner: Mutex<Inner>,
}

impl AuditLoggerPlugin {
    pub fn new() -> Self {
        Self {
            config: AuditLoggerConfig {
                min_level: None,
                buffer_capacity: DEFAULT_BUFFER_CAPACITY,
            },
            inner: Mutex::new(Inner::default()),
        }
    }

    /// Installs `sink` to receive terminal-state audit records.
    ///
    /// Terminal records buffered before a sink was installed are backfilled to
    /// the new sink; each record is forwarded at most once across all sinks.
    /// `None` detaches the current sink.
    pub fn set_sink(&self, sink: Option<Arc<dyn AuditSink>>) {
        let mut backfill: Vec<AuditRecord> = Vec::new();
        {
            let mut inner = self.lock();
            if sink.is_some() {
                for entry in inner.buffer.iter_mut() {
                    if entry.terminal && !entry.forwarded {
                        entry.forwarded = true;
                        backfill.push(entry.record.clone());
                    }
                }
            }
            inner.sink = sink.clone();
        }
        if let Some(sink) = sink {
            for record in &backfill {
                sink.record(record);
            }
        }
    }

    /// Returns up to `limit` buffered audit records, newest first.
    pub fn recent(&self, limit: usize) -> Vec<AuditRecord> {
        let inner = self.lock();
        inner
            .buffer
            .iter()
            .rev()
            .take(limit)
            .map(|entry| entry.record.clone())
            .collect()
    }

    /// Locks the plugin state, recovering from poisoning (every mutation is a
    /// short infallible sequence, so recovered state stays consistent).
    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Marks the record for `request_id` terminal and forwards it to the sink
    /// exactly once. When no record exists for the request (e.g. the plugin
    /// subscribed mid-flight), a minimal record is created from the terminal
    /// event; identity fields are never invented.
    fn finish(&self, request_id: &str, update: impl FnOnce(&mut AuditRecord)) {
        let mut pending: Option<AuditRecord> = None;
        let sink: Option<Arc<dyn AuditSink>>;
        {
            let mut inner = self.lock();
            let sink_attached = inner.sink.is_some();
            let exists = inner
                .buffer
                .iter()
                .any(|e| e.record.request_id == request_id);
            if exists {
                let entry = inner
                    .buffer
                    .iter_mut()
                    .rev()
                    .find(|e| e.record.request_id == request_id)
                    .expect("record existence checked above");
                update(&mut entry.record);
                entry.terminal = true;
                if sink_attached && !entry.forwarded {
                    entry.forwarded = true;
                    pending = Some(entry.record.clone());
                }
            } else {
                let mut record = AuditRecord {
                    request_id: request_id.to_owned(),
                    timestamp: chrono::Utc::now(),
                    user_id: None,
                    api_key_id: None,
                    provider: None,
                    model: None,
                    input_tokens: None,
                    output_tokens: None,
                    total_tokens: None,
                    cost_micros: None,
                    latency_ms: None,
                    status_code: None,
                    error: None,
                };
                update(&mut record);
                buffer_push(
                    &mut inner,
                    self.config.buffer_capacity,
                    BufferedRecord {
                        record: record.clone(),
                        terminal: true,
                        forwarded: sink_attached,
                    },
                );
                if sink_attached {
                    pending = Some(record);
                }
            }
            sink = inner.sink.clone();
        }
        if let (Some(record), Some(sink)) = (pending, sink) {
            sink.record(&record);
        }
    }
}

impl Default for AuditLoggerPlugin {
    fn default() -> Self {
        Self::new()
    }
}

/// Appends `entry` to the buffer, evicting the oldest entry when full.
fn buffer_push(inner: &mut Inner, capacity: usize, entry: BufferedRecord) {
    if inner.buffer.len() >= capacity {
        inner.buffer.pop_front();
    }
    inner.buffer.push_back(entry);
}

/// Applies `update` to the newest buffered record for `request_id`, if any.
fn enrich(inner: &mut Inner, request_id: &str, update: impl FnOnce(&mut AuditRecord)) {
    if let Some(entry) = inner
        .buffer
        .iter_mut()
        .rev()
        .find(|e| e.record.request_id == request_id)
    {
        update(&mut entry.record);
    }
}

/// Copies a string value out of event metadata under one of `keys`, if present.
///
/// Missing or non-string values yield `None` — values are never invented.
fn metadata_str(metadata: &HashMap<String, serde_json::Value>, keys: &[&str]) -> Option<String> {
    keys.iter()
        .find_map(|key| metadata.get(*key).and_then(|v| v.as_str()))
        .map(str::to_owned)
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
        self.config.buffer_capacity = self
            .config
            .buffer_capacity
            .clamp(MIN_BUFFER_CAPACITY, MAX_BUFFER_CAPACITY);
        {
            let mut inner = self.lock();
            while inner.buffer.len() > self.config.buffer_capacity {
                inner.buffer.pop_front();
            }
        }
        tracing::info!("audit-logger plugin initialized");
        Ok(())
    }

    async fn handle_event(&self, event: &GatewayEvent) -> Result<(), PluginError> {
        match event {
            GatewayEvent::RequestReceived {
                request_id,
                context,
            } => {
                tracing::info!(request_id = %request_id, "audit: request received");
                let record = AuditRecord {
                    request_id: request_id.clone(),
                    timestamp: context.timestamp,
                    user_id: metadata_str(&context.metadata, &["user_id"]),
                    api_key_id: metadata_str(
                        &context.metadata,
                        &["api_key_id", "api_key", "key_id", "virtual_key"],
                    ),
                    provider: None,
                    model: None,
                    input_tokens: None,
                    output_tokens: None,
                    total_tokens: None,
                    cost_micros: None,
                    latency_ms: None,
                    status_code: None,
                    error: None,
                };
                let mut inner = self.lock();
                buffer_push(
                    &mut inner,
                    self.config.buffer_capacity,
                    BufferedRecord {
                        record,
                        terminal: false,
                        forwarded: false,
                    },
                );
            }
            GatewayEvent::RequestForwarded {
                request_id,
                provider,
                model,
            } => {
                tracing::info!(request_id = %request_id, provider = %provider, model = %model, "audit: request forwarded");
                let mut inner = self.lock();
                enrich(&mut inner, request_id, |record| {
                    record.provider = Some(provider.clone());
                    record.model = Some(model.clone());
                });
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
                let mut inner = self.lock();
                enrich(&mut inner, request_id, |record| {
                    record.provider = Some(provider.clone());
                    record.latency_ms = Some(*latency_ms);
                    if let Some(tokens) = tokens_used {
                        record.total_tokens = Some(*tokens);
                    }
                });
            }
            GatewayEvent::ResponseSent {
                request_id,
                status_code,
            } => {
                tracing::info!(request_id = %request_id, status_code = status_code, "audit: response sent");
                self.finish(request_id, |record| record.status_code = Some(*status_code));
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
                if let Some(request_id) = request_id {
                    self.finish(request_id, |record| record.error = Some(error.clone()));
                }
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
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    fn test_context(metadata: serde_json::Value) -> crate::types::EventContext {
        crate::types::EventContext {
            event_type: EventType::RequestReceived,
            timestamp: chrono::Utc::now(),
            trace_id: "trace-1".into(),
            metadata: serde_json::from_value(metadata).expect("metadata map"),
        }
    }

    async fn request_received(plugin: &AuditLoggerPlugin, request_id: &str, metadata: serde_json::Value) {
        plugin
            .handle_event(&GatewayEvent::RequestReceived {
                request_id: request_id.into(),
                context: test_context(metadata),
            })
            .await
            .unwrap();
    }

    async fn response_sent(plugin: &AuditLoggerPlugin, request_id: &str, status_code: u16) {
        plugin
            .handle_event(&GatewayEvent::ResponseSent {
                request_id: request_id.into(),
                status_code,
            })
            .await
            .unwrap();
    }

    #[derive(Default)]
    struct MockSink {
        records: Mutex<Vec<AuditRecord>>,
        calls: AtomicUsize,
    }

    impl AuditSink for MockSink {
        fn record(&self, record: &AuditRecord) {
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.records.lock().expect("sink lock").push(record.clone());
        }
    }

    impl MockSink {
        fn snapshot(&self) -> Vec<AuditRecord> {
            self.records.lock().expect("sink lock").clone()
        }
    }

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

    #[tokio::test]
    async fn lifecycle_maps_fields_into_audit_record() {
        let p = AuditLoggerPlugin::new();
        request_received(
            &p,
            "r1",
            serde_json::json!({ "user_id": "u1", "api_key_id": "vk-1" }),
        )
        .await;
        p.handle_event(&GatewayEvent::RequestForwarded {
            request_id: "r1".into(),
            provider: "openai".into(),
            model: "gpt-4".into(),
        })
        .await
        .unwrap();
        p.handle_event(&GatewayEvent::ResponseReceived {
            request_id: "r1".into(),
            provider: "openai".into(),
            latency_ms: 812,
            tokens_used: Some(165),
        })
        .await
        .unwrap();
        response_sent(&p, "r1", 200).await;

        let records = p.recent(10);
        assert_eq!(records.len(), 1);
        let r = &records[0];
        assert_eq!(r.request_id, "r1");
        assert!(r.timestamp.timestamp_millis() > 0);
        assert_eq!(r.user_id.as_deref(), Some("u1"));
        assert_eq!(r.api_key_id.as_deref(), Some("vk-1"));
        assert_eq!(r.provider.as_deref(), Some("openai"));
        assert_eq!(r.model.as_deref(), Some("gpt-4"));
        assert_eq!(r.latency_ms, Some(812));
        assert_eq!(r.total_tokens, Some(165));
        assert_eq!(r.status_code, Some(200));
        assert!(r.error.is_none());
    }

    #[tokio::test]
    async fn request_received_without_metadata_leaves_identity_none() {
        let p = AuditLoggerPlugin::new();
        request_received(&p, "r1", serde_json::json!({})).await;
        request_received(&p, "r2", serde_json::json!({ "key_id": "vk-9" })).await;

        let records = p.recent(10);
        assert_eq!(records.len(), 2);
        assert!(records[1].user_id.is_none());
        assert!(records[1].api_key_id.is_none());
        assert!(records[1].provider.is_none());
        // fallback metadata key still resolves without inventing anything
        assert_eq!(records[0].api_key_id.as_deref(), Some("vk-9"));
        assert!(records[0].user_id.is_none());
    }

    #[tokio::test]
    async fn buffer_evicts_oldest_on_overflow() {
        let mut p = AuditLoggerPlugin::new();
        p.init(serde_json::json!({ "buffer_capacity": 3 }))
            .await
            .unwrap();
        for i in 1..=5 {
            request_received(&p, &format!("r{i}"), serde_json::json!({})).await;
        }
        let records = p.recent(10);
        let ids: Vec<&str> = records.iter().map(|r| r.request_id.as_str()).collect();
        assert_eq!(ids, vec!["r5", "r4", "r3"]);
    }

    #[tokio::test]
    async fn recent_returns_newest_first_and_respects_limit() {
        let p = AuditLoggerPlugin::new();
        for i in 1..=4 {
            request_received(&p, &format!("r{i}"), serde_json::json!({})).await;
        }
        let records = p.recent(2);
        assert_eq!(records.len(), 2);
        assert_eq!(records[0].request_id, "r4");
        assert_eq!(records[1].request_id, "r3");
        assert!(p.recent(0).is_empty());
        assert_eq!(p.recent(100).len(), 4);
    }

    #[tokio::test]
    async fn sink_receives_terminal_record_exactly_once() {
        let p = AuditLoggerPlugin::new();
        let sink = Arc::new(MockSink::default());
        p.set_sink(Some(sink.clone()));
        request_received(&p, "r1", serde_json::json!({ "user_id": "u1" })).await;
        p.handle_event(&GatewayEvent::ResponseReceived {
            request_id: "r1".into(),
            provider: "openai".into(),
            latency_ms: 10,
            tokens_used: Some(5),
        })
        .await
        .unwrap();
        response_sent(&p, "r1", 200).await;
        // a second terminal event must NOT forward again
        p.handle_event(&GatewayEvent::ErrorOccurred {
            request_id: Some("r1".into()),
            error: "late error".into(),
            retryable: false,
        })
        .await
        .unwrap();

        assert_eq!(sink.calls.load(Ordering::SeqCst), 1);
        let got = sink.snapshot();
        assert_eq!(got[0].status_code, Some(200));
        assert_eq!(got[0].error, None); // forwarded at first terminal event
        // the buffered copy is still enriched by the later error event
        let buffered = p.recent(1);
        assert_eq!(buffered[0].error.as_deref(), Some("late error"));
    }

    #[tokio::test]
    async fn terminal_event_without_request_received_creates_record() {
        let p = AuditLoggerPlugin::new();
        let sink = Arc::new(MockSink::default());
        p.set_sink(Some(sink.clone()));
        response_sent(&p, "rx", 502).await;

        assert_eq!(sink.calls.load(Ordering::SeqCst), 1);
        let got = sink.snapshot();
        assert_eq!(got[0].request_id, "rx");
        assert_eq!(got[0].status_code, Some(502));
        assert!(got[0].user_id.is_none()); // never invented
        assert_eq!(p.recent(10).len(), 1);
    }

    #[tokio::test]
    async fn error_occurred_forwards_record_with_error() {
        let p = AuditLoggerPlugin::new();
        let sink = Arc::new(MockSink::default());
        p.set_sink(Some(sink.clone()));
        request_received(&p, "r1", serde_json::json!({})).await;
        p.handle_event(&GatewayEvent::ErrorOccurred {
            request_id: Some("r1".into()),
            error: "upstream timeout".into(),
            retryable: true,
        })
        .await
        .unwrap();

        assert_eq!(sink.calls.load(Ordering::SeqCst), 1);
        assert_eq!(
            sink.snapshot()[0].error.as_deref(),
            Some("upstream timeout")
        );
    }

    #[tokio::test]
    async fn error_occurred_without_request_id_is_not_recorded() {
        let p = AuditLoggerPlugin::new();
        p.handle_event(&GatewayEvent::ErrorOccurred {
            request_id: None,
            error: "unattributable".into(),
            retryable: false,
        })
        .await
        .unwrap();
        assert!(p.recent(10).is_empty());
    }

    #[tokio::test]
    async fn set_sink_backfills_terminal_records_once() {
        let p = AuditLoggerPlugin::new();
        // terminal before any sink is installed
        request_received(&p, "r1", serde_json::json!({})).await;
        response_sent(&p, "r1", 200).await;
        assert_eq!(p.recent(10)[0].status_code, Some(200));

        let sink_a = Arc::new(MockSink::default());
        p.set_sink(Some(sink_a.clone()));
        assert_eq!(sink_a.calls.load(Ordering::SeqCst), 1); // backfilled

        let sink_b = Arc::new(MockSink::default());
        p.set_sink(Some(sink_b.clone()));
        assert_eq!(sink_b.calls.load(Ordering::SeqCst), 0); // already forwarded
        assert_eq!(sink_a.calls.load(Ordering::SeqCst), 1);

        // new terminal events go only to the current sink
        request_received(&p, "r2", serde_json::json!({})).await;
        response_sent(&p, "r2", 201).await;
        assert_eq!(sink_b.calls.load(Ordering::SeqCst), 1);
        assert_eq!(sink_a.calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn set_sink_none_detaches_sink() {
        let p = AuditLoggerPlugin::new();
        let sink = Arc::new(MockSink::default());
        p.set_sink(Some(sink.clone()));
        request_received(&p, "r1", serde_json::json!({})).await;
        response_sent(&p, "r1", 200).await;
        assert_eq!(sink.calls.load(Ordering::SeqCst), 1);

        p.set_sink(None);
        request_received(&p, "r2", serde_json::json!({})).await;
        response_sent(&p, "r2", 201).await;
        assert_eq!(sink.calls.load(Ordering::SeqCst), 1);
        assert_eq!(p.recent(10).len(), 2); // records still buffered
    }

    #[tokio::test]
    async fn init_clamps_buffer_capacity() {
        let mut p = AuditLoggerPlugin::new();
        p.init(serde_json::json!({ "buffer_capacity": 0 }))
            .await
            .unwrap();
        assert_eq!(p.config.buffer_capacity, MIN_BUFFER_CAPACITY);

        p.init(serde_json::json!({ "buffer_capacity": 1_000_000 }))
            .await
            .unwrap();
        assert_eq!(p.config.buffer_capacity, MAX_BUFFER_CAPACITY);

        p.init(serde_json::json!({})).await.unwrap();
        assert_eq!(p.config.buffer_capacity, DEFAULT_BUFFER_CAPACITY);

        // null config keeps the previously applied settings
        p.init(serde_json::json!({ "buffer_capacity": 7 }))
            .await
            .unwrap();
        p.init(serde_json::Value::Null).await.unwrap();
        assert_eq!(p.config.buffer_capacity, 7);
    }

    #[tokio::test]
    async fn init_trims_buffer_to_new_capacity() {
        let mut p = AuditLoggerPlugin::new();
        for i in 1..=5 {
            request_received(&p, &format!("r{i}"), serde_json::json!({})).await;
        }
        p.init(serde_json::json!({ "buffer_capacity": 2 }))
            .await
            .unwrap();
        let records = p.recent(10);
        let ids: Vec<&str> = records.iter().map(|r| r.request_id.as_str()).collect();
        assert_eq!(ids, vec!["r5", "r4"]);
    }
}
