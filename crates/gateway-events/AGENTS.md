# gateway-events — Crate Context

Internal event bus system for the Rust AI Gateway. Provides pub/sub event delivery, plugin lifecycle management, webhook delivery, and subscription storage.

## Crate Structure

```
gateway-events/
├── Cargo.toml
└── src/
    ├── lib.rs                  # Module declarations and re-exports
    ├── bus.rs                  # EventBus (tokio broadcast), FilteredSubscriber
    ├── bus/tests.rs            # Bus tests: roundtrip, fan-out, filtered, lagging
    ├── types.rs                # EventType enum (12 variants), GatewayEvent enum, EventContext, PluginConfig
    ├── types/tests.rs          # Event type coverage, serialization roundtrip, PascalCase serde
    ├── plugin.rs               # Plugin trait (async), PluginError enum
    ├── plugin_manager.rs       # PluginManager: register, dispatch, shutdown_all
    ├── plugin_manager/tests.rs # Plugin registration, filtering, init failure, shutdown
    ├── webhook.rs              # WebhookDeliverer: HTTP POST with retry, filtered delivery
    ├── webhook/tests.rs        # Webhook delivery tests with mock HTTP server
    ├── subscription.rs         # SubscriptionStore: in-memory CRUD for webhook subscriptions
    └── subscription/tests.rs   # Subscription create, list, delete, get tests
```

## Dependencies

Key dependencies: `tokio` (broadcast channels), `serde`, `serde_json`, `async-trait`, `chrono`, `uuid`, `tracing`, `futures`, `thiserror`, `reqwest` (webhook HTTP delivery).

## Key Types

### EventBus (`bus.rs`)
- `EventBus` — wraps `tokio::sync::broadcast::Sender<GatewayEvent>`
- `EventBus::new(capacity)` — creates channel with given buffer size
- `EventBus::publish(event)` — sends to all subscribers (warns if none)
- `EventBus::subscribe()` — returns `broadcast::Receiver<GatewayEvent>`
- `EventBus::subscribe_filtered(HashSet<EventType>)` — returns `FilteredSubscriber`
- `EventBus::subscriber_count()` — number of active receivers

### FilteredSubscriber (`bus.rs`)
- Wraps `broadcast::Receiver` with a `HashSet<EventType>` filter
- `FilteredSubscriber::recv()` — returns next matching event, skips non-matching
- Handles `RecvError::Lagged` (logs warning, continues) and `RecvError::Closed` (returns None)

### EventType (`types.rs`)
- 12 variants: `RequestReceived`, `RequestForwarded`, `ResponseReceived`, `ResponseSent`, `ErrorOccurred`, `ProviderAdded`, `ProviderRemoved`, `ProviderHealthChanged`, `ConfigReloaded`, `CacheHit`, `CacheMiss`, `RateLimitExceeded`
- Serde: `rename_all = "PascalCase"`

### GatewayEvent (`types.rs`)
- Tagged enum (`#[serde(tag = "type")]`) with 12 variants, each carrying typed payload fields
- `GatewayEvent::event_type()` — returns the `EventType` for any variant
- All variants derive `Debug, Clone, Serialize, Deserialize`

### EventContext (`types.rs`)
- Metadata envelope: `event_type`, `timestamp` (DateTime<Utc>), `trace_id`, `metadata` (HashMap<String, Value>)

### Plugin (`plugin.rs`)
- Async trait: `name()`, `version()`, `subscribed_events()`, `init(config)`, `handle_event(event)`, `shutdown()`
- `PluginError` enum: `InitFailed`, `HandlerFailed`, `ShutdownFailed`

### PluginManager (`plugin_manager.rs`)
- `PluginManager::new(bus)` — creates manager with event bus reference
- `PluginManager::register(plugin, config)` — initializes plugin, stores with filter set
- `PluginManager::dispatch(event)` — calls handle_event on subscribed plugins
- `PluginManager::shutdown_all()` — calls shutdown on all plugins
- Dispatches via direct call (not bus subscriber) with per-event-type filtering

### WebhookDeliverer (`webhook.rs`)
- `WebhookDeliverer::new()` — creates with reqwest client (10s timeout)
- `WebhookDeliverer::start_delivery(bus, target)` — spawns background task with filtered subscription
- `WebhookTarget`: name, url, events (HashSet), auth_token, max_retries
- Exponential backoff: 100ms * 2^attempt

### SubscriptionStore (`subscription.rs`)
- In-memory `RwLock<HashMap<String, Subscription>>`
- `Subscription`: id, name, url, events (Vec<EventType>), auth_token, max_retries
- CRUD: `create(req)`, `get(id)`, `list()`, `delete(id)`, `count()`
- `CreateSubscriptionRequest`: deserialization target for POST /events/subscribe

## Exports (`lib.rs`)

```rust
pub use bus::EventBus;
pub use bus::FilteredSubscriber;
pub use plugin_manager::PluginManager;
pub use subscription::SubscriptionStore;
pub use webhook::WebhookDeliverer;
```

## Tests

301 workspace tests total. This crate contributes ~32 tests across 5 test files:
- `bus/tests.rs` — 7 tests (roundtrip, fan-out, subscriber count, no-subscriber safety, filtered subscriber)
- `types/tests.rs` — 15 tests (event_type coverage for all 12 variants, serialization roundtrip, PascalCase serde)
- `plugin_manager/tests.rs` — 4 tests (register+dispatch, filtered dispatch, init failure, shutdown)
- `webhook/tests.rs` — 2 tests (matching event delivery, non-matching filter)
- `subscription/tests.rs` — 4 tests (create+get, list, delete, nonexistent)

## Implementation Notes

- The event bus is **in-process only** (tokio broadcast). No network transport — use SSE/WebSocket handlers in `gateway-api` for external consumers.
- `PluginManager::dispatch()` calls plugins directly rather than subscribing to the bus. This avoids background task complexity while still filtering per plugin.
- `WebhookDeliverer` subscribes directly to the bus (not through PluginManager). Each webhook target runs as an independent background task.
- `SubscriptionStore` is in-memory. Sufficient for single-instance; multi-instance would need database-backed storage.
- `FilteredSubscriber::recv()` uses `try_recv()` internally with `cx.waker().wake_by_ref()` for the SSE Stream implementation. This is a polling approach — events are only delivered when the stream is polled.

## OpenSpec

Requirements tracked in [`openspec/specs/event-api/`](../../openspec/specs/event-api/). Completed change archived at [`openspec/changes/archive/2026-09-23-event-api/`](../../openspec/changes/archive/2026-09-23-event-api/).
