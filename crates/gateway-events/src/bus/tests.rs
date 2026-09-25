use std::collections::HashSet;

use super::EventBus;
use crate::types::{EventType, GatewayEvent};

fn sample_event() -> GatewayEvent {
    GatewayEvent::CacheHit {
        request_id: "r1".into(),
        key: "key-abc".into(),
    }
}

#[tokio::test]
async fn publish_subscribe_roundtrip() {
    let bus = EventBus::new(16);
    let mut rx = bus.subscribe();

    bus.publish(sample_event());

    let received = rx.recv().await.expect("should receive event");
    assert_eq!(received.event_type(), crate::types::EventType::CacheHit);
}

#[tokio::test]
async fn multiple_subscribers_receive_same_event() {
    let bus = EventBus::new(16);
    let mut rx1 = bus.subscribe();
    let mut rx2 = bus.subscribe();
    let mut rx3 = bus.subscribe();

    bus.publish(sample_event());

    let e1 = rx1.recv().await.expect("rx1");
    let e2 = rx2.recv().await.expect("rx2");
    let e3 = rx3.recv().await.expect("rx3");

    assert_eq!(e1.event_type(), e2.event_type());
    assert_eq!(e2.event_type(), e3.event_type());
}

#[test]
fn subscriber_count() {
    let bus = EventBus::new(16);
    assert_eq!(bus.subscriber_count(), 0);

    let _rx1 = bus.subscribe();
    assert_eq!(bus.subscriber_count(), 1);

    let _rx2 = bus.subscribe();
    assert_eq!(bus.subscriber_count(), 2);

    drop(_rx1);
    assert_eq!(bus.subscriber_count(), 1);
}

#[test]
fn publish_with_no_subscribers_does_not_panic() {
    let bus = EventBus::new(16);
    // Should not panic — just log a warning.
    bus.publish(sample_event());
}

// ---------- FilteredSubscriber ----------

#[tokio::test]
async fn filtered_subscriber_receives_matching_event() {
    let bus = EventBus::new(16);
    let mut sub = bus.subscribe_filtered(HashSet::from([EventType::CacheHit]));

    bus.publish(sample_event());

    let received = sub.recv().await.expect("should receive CacheHit");
    assert_eq!(received.event_type(), EventType::CacheHit);
}

#[tokio::test]
async fn filtered_subscriber_skips_unmatched_event() {
    let bus = EventBus::new(16);
    let mut sub = bus.subscribe_filtered(HashSet::from([EventType::CacheMiss]));

    // Publish a CacheHit — should be skipped by the filter.
    bus.publish(sample_event());
    // Now publish the matching event.
    bus.publish(GatewayEvent::CacheMiss {
        request_id: "r2".into(),
        key: "key-123".into(),
    });

    let received = sub.recv().await.expect("should receive CacheMiss");
    assert_eq!(received.event_type(), EventType::CacheMiss);
}

#[tokio::test]
async fn filtered_subscriber_multiple_types() {
    let bus = EventBus::new(16);
    let mut sub = bus.subscribe_filtered(HashSet::from([
        EventType::CacheHit,
        EventType::RateLimitExceeded,
    ]));

    bus.publish(GatewayEvent::CacheMiss {
        request_id: "r1".into(),
        key: "k".into(),
    });
    bus.publish(GatewayEvent::CacheHit {
        request_id: "r2".into(),
        key: "k".into(),
    });
    bus.publish(GatewayEvent::RateLimitExceeded {
        request_id: "r3".into(),
        provider: "openai".into(),
        retry_after_secs: 30,
    });

    let e1 = sub.recv().await.expect("first match");
    let e2 = sub.recv().await.expect("second match");
    assert_eq!(e1.event_type(), EventType::CacheHit);
    assert_eq!(e2.event_type(), EventType::RateLimitExceeded);
}
