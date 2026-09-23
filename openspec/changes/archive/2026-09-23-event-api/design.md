# Design Decisions

## Event Bus: tokio broadcast

Chose `tokio::sync::broadcast` over `tokio::sync::mpsc` for fan-out. Broadcast naturally delivers every event to all subscribers; mpsc would require manual fan-out or per-subscriber channels. Tradeoff: slow subscribers lag and receive `RecvError::Lagged` instead of backpressuring publishers — acceptable for an observability bus.

## Filtered Subscriptions

`FilteredSubscriber` wraps a broadcast receiver with a `HashSet<EventType>` filter. Unmatched events are silently consumed and dropped. This avoids per-event-type channels (complex) or broadcast-all-then-filter (wasteful for subscribers interested in 1-2 events).

## Plugin System

Simple trait-based: `Plugin` defines `init`, `handle_event`, `shutdown`, `subscribed_events`. `PluginManager` stores plugins with their filter sets and dispatches events via direct call (not via bus subscriber). This avoids background task complexity while still filtering events per plugin.

## Webhook Delivery

`WebhookDeliverer` spawns a background task per webhook target with a filtered subscription. Each task POSTs events as JSON with exponential backoff retry. Independent of PluginManager — webhooks subscribe directly to the bus.

## Request ID Sharing

Generated once in `auth` middleware, stored as `RequestId` extension, read by all downstream middlewares. Avoids generating new UUIDs per event, ensuring all events for a request share the same ID.

## Event Publishing Middleware

`event_publish` runs innermost (closest to handler) to publish `ResponseSent` after the handler returns. Other events (`RequestReceived`, `CacheHit`, etc.) are published in their respective middlewares where the event occurs.

## Subscription Store

In-memory `RwLock<HashMap>` for webhook subscriptions. Sufficient for single-instance deployment. Multi-instance would need database-backed storage (future work).
