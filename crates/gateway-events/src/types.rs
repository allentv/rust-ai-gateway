use std::collections::HashMap;

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[cfg(test)]
mod tests;

/// High-level event categories for routing and filtering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "PascalCase")]
pub enum EventType {
    RequestReceived,
    RequestForwarded,
    ResponseReceived,
    ResponseSent,
    ErrorOccurred,
    ProviderAdded,
    ProviderRemoved,
    ProviderHealthChanged,
    ConfigReloaded,
    CacheHit,
    CacheMiss,
    RateLimitExceeded,
}

/// A concrete gateway event carrying payload specific to each variant.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum GatewayEvent {
    RequestReceived {
        request_id: String,
        context: EventContext,
    },
    RequestForwarded {
        request_id: String,
        provider: String,
        model: String,
    },
    ResponseReceived {
        request_id: String,
        provider: String,
        latency_ms: u64,
        tokens_used: Option<u32>,
    },
    ResponseSent {
        request_id: String,
        status_code: u16,
    },
    ErrorOccurred {
        request_id: Option<String>,
        error: String,
        retryable: bool,
    },
    ProviderAdded {
        name: String,
        models: Vec<String>,
    },
    ProviderRemoved {
        name: String,
    },
    ProviderHealthChanged {
        name: String,
        healthy: bool,
    },
    ConfigReloaded {
        timestamp: DateTime<Utc>,
    },
    CacheHit {
        request_id: String,
        key: String,
    },
    CacheMiss {
        request_id: String,
        key: String,
    },
    RateLimitExceeded {
        request_id: String,
        provider: String,
        retry_after_secs: u64,
    },
}

impl GatewayEvent {
    /// Returns the [`EventType`] corresponding to this event variant.
    pub fn event_type(&self) -> EventType {
        match self {
            GatewayEvent::RequestReceived { .. } => EventType::RequestReceived,
            GatewayEvent::RequestForwarded { .. } => EventType::RequestForwarded,
            GatewayEvent::ResponseReceived { .. } => EventType::ResponseReceived,
            GatewayEvent::ResponseSent { .. } => EventType::ResponseSent,
            GatewayEvent::ErrorOccurred { .. } => EventType::ErrorOccurred,
            GatewayEvent::ProviderAdded { .. } => EventType::ProviderAdded,
            GatewayEvent::ProviderRemoved { .. } => EventType::ProviderRemoved,
            GatewayEvent::ProviderHealthChanged { .. } => EventType::ProviderHealthChanged,
            GatewayEvent::ConfigReloaded { .. } => EventType::ConfigReloaded,
            GatewayEvent::CacheHit { .. } => EventType::CacheHit,
            GatewayEvent::CacheMiss { .. } => EventType::CacheMiss,
            GatewayEvent::RateLimitExceeded { .. } => EventType::RateLimitExceeded,
        }
    }
}

/// Metadata envelope carried alongside every event.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EventContext {
    pub event_type: EventType,
    pub timestamp: DateTime<Utc>,
    pub trace_id: String,
    pub metadata: HashMap<String, serde_json::Value>,
}

/// A structured audit record capturing the metadata of a single gateway request.
///
/// Created by the `audit-logger` plugin as request lifecycle events arrive and
/// forwarded to an `AuditSink` once the request reaches a terminal state
/// (`ResponseSent` or `ErrorOccurred`). Optional fields stay `None` when the
/// corresponding data was never observed — values are never invented.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditRecord {
    /// Correlates the record with the originating request.
    pub request_id: String,
    /// When the request was received by the gateway.
    pub timestamp: DateTime<Utc>,
    /// Authenticated user, when known.
    pub user_id: Option<String>,
    /// Virtual key / API key used for the request, when known.
    pub api_key_id: Option<String>,
    /// Provider that served the request, when known.
    pub provider: Option<String>,
    /// Model that served the request, when known.
    pub model: Option<String>,
    /// Prompt/input tokens reported by the provider, when known.
    pub input_tokens: Option<u32>,
    /// Completion/output tokens reported by the provider, when known.
    pub output_tokens: Option<u32>,
    /// Total tokens reported by the provider, when known.
    pub total_tokens: Option<u32>,
    /// Total cost in micros (1/1_000_000 of a currency unit), when known.
    pub cost_micros: Option<u64>,
    /// End-to-end request latency in milliseconds, when known.
    pub latency_ms: Option<u64>,
    /// HTTP status code returned to the client, when known.
    pub status_code: Option<u16>,
    /// Error description when the request failed.
    pub error: Option<String>,
}

/// Plugin configuration for the event system.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PluginConfig {
    pub name: String,
    #[serde(default = "default_true")]
    pub enabled: bool,
    #[serde(default)]
    pub priority: u32,
    #[serde(default)]
    pub subscribe_to: Vec<String>,
    #[serde(default)]
    pub config: serde_json::Value,
}

fn default_true() -> bool {
    true
}

#[cfg(test)]
mod audit_record_tests {
    use super::*;
    use chrono::Utc;

    fn sample_record() -> AuditRecord {
        AuditRecord {
            request_id: "req-1".into(),
            timestamp: Utc::now(),
            user_id: Some("user-1".into()),
            api_key_id: Some("key-1".into()),
            provider: Some("openai".into()),
            model: Some("gpt-4".into()),
            input_tokens: Some(120),
            output_tokens: Some(45),
            total_tokens: Some(165),
            cost_micros: Some(3_300),
            latency_ms: Some(812),
            status_code: Some(200),
            error: None,
        }
    }

    #[test]
    fn audit_record_serde_roundtrip() {
        let record = sample_record();
        let json = serde_json::to_value(&record).expect("serialize");
        let back: AuditRecord = serde_json::from_value(json.clone()).expect("deserialize");
        assert_eq!(serde_json::to_value(&back).expect("re-serialize"), json);
        assert_eq!(back.request_id, "req-1");
        assert_eq!(back.user_id.as_deref(), Some("user-1"));
        assert_eq!(back.api_key_id.as_deref(), Some("key-1"));
        assert_eq!(back.provider.as_deref(), Some("openai"));
        assert_eq!(back.model.as_deref(), Some("gpt-4"));
        assert_eq!(back.input_tokens, Some(120));
        assert_eq!(back.output_tokens, Some(45));
        assert_eq!(back.total_tokens, Some(165));
        assert_eq!(back.cost_micros, Some(3_300));
        assert_eq!(back.latency_ms, Some(812));
        assert_eq!(back.status_code, Some(200));
        assert_eq!(back.error, None);
    }

    #[test]
    fn audit_record_partial_json_defaults_options_to_none() {
        let json = serde_json::json!({
            "request_id": "req-2",
            "timestamp": "2026-10-03T12:00:00Z"
        });
        let record: AuditRecord = serde_json::from_value(json).expect("partial deserialize");
        assert_eq!(record.request_id, "req-2");
        assert!(record.user_id.is_none());
        assert!(record.api_key_id.is_none());
        assert!(record.provider.is_none());
        assert!(record.model.is_none());
        assert!(record.input_tokens.is_none());
        assert!(record.output_tokens.is_none());
        assert!(record.total_tokens.is_none());
        assert!(record.cost_micros.is_none());
        assert!(record.latency_ms.is_none());
        assert!(record.status_code.is_none());
        assert!(record.error.is_none());
    }

    #[test]
    fn audit_record_serializes_snake_case_field_names() {
        let record = sample_record();
        let json = serde_json::to_value(&record).expect("serialize");
        for key in [
            "request_id",
            "timestamp",
            "user_id",
            "api_key_id",
            "provider",
            "model",
            "input_tokens",
            "output_tokens",
            "total_tokens",
            "cost_micros",
            "latency_ms",
            "status_code",
            "error",
        ] {
            assert!(json.get(key).is_some(), "missing serialized field: {key}");
        }
    }
}
