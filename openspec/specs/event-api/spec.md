# Event API

## Purpose
Provide an external event delivery surface — webhook, Server-Sent Events, and WebSocket subscriptions plus REST management endpoints — so external consumers can observe gateway events with authentication and rate limiting.

## Status

| Component | Status |
|---|---|
| Internal event bus (`gateway-events` crate) | Done |
| Event types + payloads (12 variants) | Done |
| Filtered subscriptions (per-EventType) | Done |
| Plugin trait + PluginManager lifecycle | Done |
| Webhook delivery (WebhookDeliverer) | Done |
| Subscription store (in-memory CRUD) | Done |
| SSE endpoint (`GET /events/stream`) | Done |
| WebSocket endpoint (`GET /events/ws`) | Done |
| `GET /events` — list event types | Done |
| `POST /events/subscribe` — create webhook | Done |
| `DELETE /events/subscribe/:id` — remove webhook | Done |
| `GET /events/subscriptions` — list webhooks | Done |
| Event config schema (`EventConfig`) | Done |
| Request ID sharing across middleware | Done |
| Middleware event publishing | Done |
| Auth on SSE/WS/management endpoints | Done (via `auth` middleware layer) |
| Rate limiting on SSE/WS/management endpoints | Done (via `rate_limit` middleware layer) |

## Requirements

### Requirement: External event API
- The gateway MUST provide an external event API for external consumers.
- The external event API MUST support: Webhooks, Server-Sent Events (SSE), and WebSockets.
- External consumers MUST authenticate via API key or OAuth2.
- External consumers MUST be able to subscribe to specific event types.
- Rate limiting MUST be applied to external event subscriptions.

```yaml
event_api:
  enabled: true

  # Webhook subscriptions
  webhooks:
    - name: "audit-logger"
      url: "https://audit.example.com/events"
      events: ["RequestReceived", "ResponseReceived", "ErrorOccurred"]
      auth:
        type: "bearer"
        token: "${AUDIT_WEBHOOK_TOKEN}"
      retry:
        max_attempts: 3
        backoff: "exponential"

  # SSE endpoints
  sse:
    enabled: true
    path: "/events/stream"
    rate_limit_per_minute: 100

  # WebSocket endpoints
  websocket:
    enabled: true
    path: "/events/ws"
    max_connections: 100

  # Plugin system
  plugins: []
```

#### Scenario: External webhook subscription
- **WHEN** an external system subscribes via webhook
- **THEN** it receives HTTP POST requests for subscribed events
- **Status:** Done (`WebhookDeliverer` delivers filtered events via HTTP POST with retry)

#### Scenario: External SSE subscription
- **WHEN** an external system connects to SSE endpoint
- **THEN** it receives a stream of events in real-time
- **Status:** Done (`GET /events/stream` with optional `?events=` filter)

#### Scenario: External WebSocket subscription
- **WHEN** an external system connects via WebSocket
- **THEN** it receives events in real-time with bidirectional communication
- **Status:** Done (`GET /events/ws` with optional `?events=` filter)

#### Scenario: External authentication
- **WHEN** an external consumer connects without valid credentials
- **THEN** the connection is rejected with 401 Unauthorized
- **Status:** Done (all event routes pass through `auth` middleware layer)

#### Scenario: External rate limiting
- **WHEN** an external consumer exceeds rate limit
- **THEN** the connection is throttled or rejected with 429 Too Many Requests
- **Status:** Done (all event routes pass through `rate_limit` middleware layer)

### Requirement: Event API endpoints
- The gateway MUST expose the following REST API endpoints for event management:
  - `GET /events` - List available event types
  - `POST /events/subscribe` - Subscribe to events (webhook)
  - `DELETE /events/subscribe/{id}` - Unsubscribe from events
  - `GET /events/subscriptions` - List active subscriptions
  - `GET /events/stream` - SSE endpoint for real-time events
  - `WebSocket /events/ws` - WebSocket endpoint for real-time events

#### Scenario: List event types
- **WHEN** a consumer calls `GET /events`
- **THEN** it returns list of available event types with descriptions
- **Status:** Done

#### Scenario: Subscribe to events
- **WHEN** a consumer calls `POST /events/subscribe` with webhook URL and events
- **THEN** a subscription is created and events are delivered to the URL
- **Status:** Done (in-memory `SubscriptionStore` with CRUD operations)

#### Scenario: Unsubscribe from events
- **WHEN** a consumer calls `DELETE /events/subscribe/{id}`
- **THEN** the subscription is removed and events stop being delivered
- **Status:** Done

### Requirement: Internal event bus
- The gateway MUST provide an in-process event bus for internal event delivery.
- The event bus MUST support fan-out to multiple subscribers.
- Subscribers MUST be able to filter by event type.
- The event bus MUST be non-blocking (slow subscribers lag, don't block publishers).

#### Scenario: Publish and subscribe
- **WHEN** a component publishes an event
- **THEN** all active subscribers receive it
- **Status:** Done (`EventBus` with tokio broadcast channel)

#### Scenario: Filtered subscription
- **WHEN** a subscriber registers for specific event types
- **THEN** it only receives matching events
- **Status:** Done (`FilteredSubscriber` with `HashSet<EventType>`)

#### Scenario: Slow subscriber handling
- **WHEN** a subscriber cannot keep up with event rate
- **THEN** it receives a lag warning and skips missed events
- **Status:** Done (broadcast `RecvError::Lagged` handled)
