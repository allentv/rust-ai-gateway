## Why

The gateway has no internal event system. Components cannot observe request lifecycle events, cache hits/misses, rate limit breaches, or provider health changes. External consumers have no way to subscribe to gateway events in real-time. The existing middleware publishes no structured events — observability is limited to OTel metrics and logs, which lack the fine-grained, per-request event stream needed for auditing, alerting, and integration with external systems.

## What Changes

- **New crate `gateway-events`**: in-process event bus (tokio broadcast), 12 typed event variants, filtered subscriptions, plugin trait with lifecycle management, webhook delivery with retry.
- **SSE endpoint** (`GET /events/stream`): real-time event streaming with optional event type filtering.
- **WebSocket endpoint** (`GET /events/ws`): bidirectional event streaming with optional filtering.
- **REST management API**:
  - `GET /events` — list available event types
  - `POST /events/subscribe` — create webhook subscription
  - `DELETE /events/subscribe/:id` — remove webhook subscription
  - `GET /events/subscriptions` — list active subscriptions
- **Middleware integration**: `RequestReceived`, `RateLimitExceeded`, `ResponseSent`, `CacheHit`, `CacheMiss` events published at appropriate points. Request ID generated once in auth middleware, shared via extensions.
- **Config schema**: `EventConfig` with capacity, webhooks, SSE, WebSocket, and plugin sections.

## Capabilities

### New Capabilities

- `event-api`: internal event bus, typed events, SSE/WS streaming, webhook delivery, plugin system, REST management endpoints.

## Impact

- New crate: `crates/gateway-events/` — EventBus, FilteredSubscriber, Plugin trait, PluginManager, WebhookDeliverer, SubscriptionStore.
- `gateway-api/src/middleware.rs` — event publishing, request ID sharing via extensions.
- `gateway-api/src/handlers/events.rs` — SSE, WebSocket, and REST management handlers.
- `gateway-api/src/router.rs` — new routes for `/events/*`.
- `gateway-api/src/startup.rs` — EventBus, PluginManager, SubscriptionStore initialization.
- `gateway-api/src/lib.rs` — new fields in `AppState`.
- `gateway-config/src/schema.rs` — `EventConfig`, `WebhookConfig`, `SseConfig`, `WebSocketConfig`, `PluginConfig`.
- Tests: 301 workspace tests passing (4 subscription store tests, bus/types/plugin_manager/webhook tests).
