## 1. Event Bus Core

- [x] 1.1 Create `gateway-events` crate with Cargo.toml and basic dependencies
- [x] 1.2 Implement `EventBus` with tokio broadcast channel (new, publish, subscribe, subscriber_count)
- [x] 1.3 Implement `FilteredSubscriber` with `HashSet<EventType>` filter
- [x] 1.4 Add `subscribe_filtered()` method to `EventBus`
- [x] 1.5 Define `EventType` enum (12 variants) and `GatewayEvent` enum with typed payloads
- [x] 1.6 Implement `event_type()` method on `GatewayEvent`
- [x] 1.7 Define `EventContext` metadata struct
- [x] 1.8 Add 19 tests for bus and types

## 2. Plugin System

- [x] 2.1 Define `Plugin` trait (async: init, handle_event, shutdown, subscribed_events)
- [x] 2.2 Define `PluginError` enum
- [x] 2.3 Implement `PluginManager` with register, dispatch, shutdown_all
- [x] 2.4 Add `PluginConfig` to event types
- [x] 2.5 Add 4 tests for plugin manager

## 3. Webhook Delivery

- [x] 3.1 Define `WebhookTarget` struct (name, url, events, auth_token, max_retries)
- [x] 3.2 Implement `WebhookDeliverer` with `start_delivery()` (filtered subscription, HTTP POST, retry)
- [x] 3.3 Add 2 tests for webhook delivery

## 4. Config Schema

- [x] 4.1 Add `EventConfig` to `gateway-config/src/schema.rs` (enabled, capacity, webhooks, sse, websocket, plugins)
- [x] 4.2 Add `WebhookConfig`, `WebhookAuthConfig`, `WebhookRetryConfig`
- [x] 4.3 Add `SseConfig`, `WebSocketConfig`, `PluginConfig`

## 5. API Integration

- [x] 5.1 Add `EventBus` to `AppState` and initialize in `startup.rs`
- [x] 5.2 Add `PluginManager` to `AppState` and initialize
- [x] 5.3 Generate `request_id` once in auth middleware, store in extensions
- [x] 5.4 Read `request_id` from extensions in rate_limit, cache, event_publish middlewares
- [x] 5.5 Publish `RequestReceived` in auth middleware
- [x] 5.6 Publish `RateLimitExceeded` in rate_limit middleware
- [x] 5.7 Publish `CacheHit`/`CacheMiss` in cache middleware
- [x] 5.8 Add `event_publish` middleware (innermost) for `ResponseSent`
- [x] 5.9 Wire `event_publish` into router layer stack

## 6. Streaming Endpoints

- [x] 6.1 Implement `EventStream` (broadcast::Receiver → SSE Stream adapter)
- [x] 6.2 Implement `GET /events/stream` SSE handler with optional `?events=` filter
- [x] 6.3 Implement `GET /events/ws` WebSocket handler with optional filter
- [x] 6.4 Add `axum ws` feature to workspace Cargo.toml
- [x] 6.5 Wire routes into router.rs

## 7. REST Management Endpoints

- [x] 7.1 Implement `SubscriptionStore` (in-memory CRUD for webhook subscriptions)
- [x] 7.2 Add `SubscriptionStore` to `AppState` and initialize
- [x] 7.3 Implement `GET /events` — list event types
- [x] 7.4 Implement `POST /events/subscribe` — create webhook subscription
- [x] 7.5 Implement `DELETE /events/subscribe/:id` — remove subscription
- [x] 7.6 Implement `GET /events/subscriptions` — list subscriptions
- [x] 7.7 Wire all event routes into router.rs

## 8. Verification

- [x] 8.1 All 301 workspace tests passing
- [x] 8.2 cargo check + clippy clean
- [x] 8.3 Update event-api spec with implementation status
