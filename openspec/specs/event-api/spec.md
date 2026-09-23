# Event API

## Purpose
Provide an external event delivery surface — webhook, Server-Sent Events, and WebSocket subscriptions plus REST management endpoints — so external consumers can observe gateway events with authentication and rate limiting.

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
  port: 8081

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

    - name: "metrics-exporter"
      url: "https://metrics.example.com/ingest"
      events: ["ResponseReceived", "CacheHit", "CacheMiss"]
      auth:
        type: "hmac"
        secret: "${METRICS_WEBHOOK_SECRET}"

  # SSE endpoints
  sse:
    enabled: true
    path: "/events/stream"
    auth:
      type: "api_key"
      header: "X-API-Key"
    rate_limit:
      requests_per_minute: 100

  # WebSocket endpoints
  websocket:
    enabled: true
    path: "/events/ws"
    auth:
      type: "api_key"
      header: "X-API-Key"
    max_connections: 100
```

#### Scenario: External webhook subscription
- **WHEN** an external system subscribes via webhook
- **THEN** it receives HTTP POST requests for subscribed events

#### Scenario: External SSE subscription
- **WHEN** an external system connects to SSE endpoint
- **THEN** it receives a stream of events in real-time

#### Scenario: External WebSocket subscription
- **WHEN** an external system connects via WebSocket
- **THEN** it receives events in real-time with bidirectional communication

#### Scenario: External authentication
- **WHEN** an external consumer connects without valid credentials
- **THEN** the connection is rejected with 401 Unauthorized

#### Scenario: External rate limiting
- **WHEN** an external consumer exceeds rate limit
- **THEN** the connection is throttled or rejected with 429 Too Many Requests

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

#### Scenario: Subscribe to events
- **WHEN** a consumer calls `POST /events/subscribe` with webhook URL and events
- **THEN** a subscription is created and events are delivered to the URL

#### Scenario: Unsubscribe from events
- **WHEN** a consumer calls `DELETE /events/subscribe/{id}`
- **THEN** the subscription is removed and events stop being delivered