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
