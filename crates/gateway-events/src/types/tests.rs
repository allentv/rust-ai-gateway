use chrono::Utc;
use std::collections::HashMap;

use super::{EventContext, EventType, GatewayEvent};

fn test_context() -> EventContext {
    EventContext {
        event_type: EventType::RequestReceived,
        timestamp: Utc::now(),
        trace_id: "trace-abc".into(),
        metadata: HashMap::new(),
    }
}

// ---------- event_type() coverage ----------

#[test]
fn event_type_request_received() {
    let e = GatewayEvent::RequestReceived {
        request_id: "r1".into(),
        context: test_context(),
    };
    assert_eq!(e.event_type(), EventType::RequestReceived);
}

#[test]
fn event_type_request_forwarded() {
    let e = GatewayEvent::RequestForwarded {
        request_id: "r1".into(),
        provider: "openai".into(),
        model: "gpt-4".into(),
    };
    assert_eq!(e.event_type(), EventType::RequestForwarded);
}

#[test]
fn event_type_response_received() {
    let e = GatewayEvent::ResponseReceived {
        request_id: "r1".into(),
        provider: "openai".into(),
        latency_ms: 120,
        tokens_used: Some(100),
    };
    assert_eq!(e.event_type(), EventType::ResponseReceived);
}

#[test]
fn event_type_response_sent() {
    let e = GatewayEvent::ResponseSent {
        request_id: "r1".into(),
        status_code: 200,
    };
    assert_eq!(e.event_type(), EventType::ResponseSent);
}

#[test]
fn event_type_error_occurred() {
    let e = GatewayEvent::ErrorOccurred {
        request_id: Some("r1".into()),
        error: "boom".into(),
        retryable: true,
    };
    assert_eq!(e.event_type(), EventType::ErrorOccurred);
}

#[test]
fn event_type_provider_added() {
    let e = GatewayEvent::ProviderAdded {
        name: "anthropic".into(),
        models: vec!["claude-3".into()],
    };
    assert_eq!(e.event_type(), EventType::ProviderAdded);
}

#[test]
fn event_type_provider_removed() {
    let e = GatewayEvent::ProviderRemoved {
        name: "openai".into(),
    };
    assert_eq!(e.event_type(), EventType::ProviderRemoved);
}

#[test]
fn event_type_provider_health_changed() {
    let e = GatewayEvent::ProviderHealthChanged {
        name: "openai".into(),
        healthy: false,
    };
    assert_eq!(e.event_type(), EventType::ProviderHealthChanged);
}

#[test]
fn event_type_config_reloaded() {
    let e = GatewayEvent::ConfigReloaded {
        timestamp: Utc::now(),
    };
    assert_eq!(e.event_type(), EventType::ConfigReloaded);
}

#[test]
fn event_type_cache_hit() {
    let e = GatewayEvent::CacheHit {
        request_id: "r1".into(),
        key: "k1".into(),
    };
    assert_eq!(e.event_type(), EventType::CacheHit);
}

#[test]
fn event_type_cache_miss() {
    let e = GatewayEvent::CacheMiss {
        request_id: "r1".into(),
        key: "k1".into(),
    };
    assert_eq!(e.event_type(), EventType::CacheMiss);
}

#[test]
fn event_type_rate_limit_exceeded() {
    let e = GatewayEvent::RateLimitExceeded {
        request_id: "r1".into(),
        provider: "openai".into(),
        retry_after_secs: 30,
    };
    assert_eq!(e.event_type(), EventType::RateLimitExceeded);
}

// ---------- serialization roundtrip ----------

#[test]
fn serialization_roundtrip() {
    let events: Vec<GatewayEvent> = vec![
        GatewayEvent::RequestReceived {
            request_id: "r1".into(),
            context: test_context(),
        },
        GatewayEvent::RequestForwarded {
            request_id: "r2".into(),
            provider: "openai".into(),
            model: "gpt-4".into(),
        },
        GatewayEvent::ResponseReceived {
            request_id: "r3".into(),
            provider: "anthropic".into(),
            latency_ms: 250,
            tokens_used: None,
        },
        GatewayEvent::ResponseSent {
            request_id: "r4".into(),
            status_code: 201,
        },
        GatewayEvent::ErrorOccurred {
            request_id: None,
            error: "timeout".into(),
            retryable: false,
        },
        GatewayEvent::ProviderAdded {
            name: "groq".into(),
            models: vec!["llama-3".into(), "mixtral".into()],
        },
        GatewayEvent::ProviderRemoved {
            name: "old-provider".into(),
        },
        GatewayEvent::ProviderHealthChanged {
            name: "openai".into(),
            healthy: true,
        },
        GatewayEvent::ConfigReloaded {
            timestamp: Utc::now(),
        },
        GatewayEvent::CacheHit {
            request_id: "r5".into(),
            key: "cache-key-1".into(),
        },
        GatewayEvent::CacheMiss {
            request_id: "r6".into(),
            key: "cache-key-2".into(),
        },
        GatewayEvent::RateLimitExceeded {
            request_id: "r7".into(),
            provider: "openai".into(),
            retry_after_secs: 60,
        },
    ];

    for event in &events {
        let json = serde_json::to_string(event).expect("serialize");
        let deserialized: GatewayEvent = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(deserialized.event_type(), event.event_type());
    }
}

// ---------- EventType PascalCase serde ----------

#[test]
fn event_type_pascal_case_serialization() {
    let json = serde_json::to_string(&EventType::RequestReceived).unwrap();
    assert_eq!(json, "\"RequestReceived\"");

    let json = serde_json::to_string(&EventType::ProviderHealthChanged).unwrap();
    assert_eq!(json, "\"ProviderHealthChanged\"");

    let json = serde_json::to_string(&EventType::RateLimitExceeded).unwrap();
    assert_eq!(json, "\"RateLimitExceeded\"");
}

#[test]
fn event_type_pascal_case_deserialization() {
    let et: EventType = serde_json::from_str("\"CacheHit\"").unwrap();
    assert_eq!(et, EventType::CacheHit);

    let et: EventType = serde_json::from_str("\"ConfigReloaded\"").unwrap();
    assert_eq!(et, EventType::ConfigReloaded);

    let et: EventType = serde_json::from_str("\"ErrorOccurred\"").unwrap();
    assert_eq!(et, EventType::ErrorOccurred);
}
