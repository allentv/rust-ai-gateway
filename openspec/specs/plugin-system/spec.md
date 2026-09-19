# Plugin System & Dependency Injection

## Purpose
Provide a configurable, extensible architecture using dependency injection and an event-driven plugin system that allows users to swap features in/out and perform actions based on gateway events (similar to Kubernetes CRDs and operators), without modifying gateway core code.

## Design Patterns

### Pattern: Event-Driven Architecture (Primary)
Plugins subscribe to events and perform actions when events occur. Similar to Kubernetes controllers that watch for resource changes and reconcile state.

```
Event Bus → [Plugin A] → [Plugin B] → [Plugin C]
                ↓            ↓            ↓
            Action A     Action B     Action C
```

### Pattern: Tower Layer/Service (Request Pipeline)
For request/response transformation, Tower's `Layer` and `Service` traits provide the middleware composition.

```
Request → [Plugin A] → [Plugin B] → [Core Service] → [Plugin B] → [Plugin A] → Response
```

### Pattern: Kubernetes CRDs & Operators (Inspiration)
- **CRD**: Defines a custom resource schema
- **Controller**: Watches for events on resources and performs actions
- **Reconciler**: Ensures desired state matches actual state

### Pattern: Envoy Filter Chain (Inspiration)
Envoy proxy uses a filter chain where each filter can:
- Read/modify headers
- Read/modify body
- Short-circuit the request
- Continue to next filter

### Pattern: Datadog Vector (Inspiration)
Vector uses a pipeline of sources → transforms → sinks with configurable ordering.

---

## Requirements

### Requirement: Event types
- The gateway MUST define the following event types:
  - `RequestReceived` - When a request enters the gateway
  - `RequestForwarded` - When a request is sent to a provider
  - `ResponseReceived` - When a response is received from a provider
  - `ResponseSent` - When a response is sent to the client
  - `ErrorOccurred` - When an error occurs
  - `ProviderAdded` - When a provider is added
  - `ProviderRemoved` - When a provider is removed
  - `ProviderHealthChanged` - When provider health status changes
  - `ConfigReloaded` - When configuration is reloaded
  - `CacheHit` - When a cache hit occurs
  - `CacheMiss` - When a cache miss occurs
  - `RateLimitExceeded` - When a rate limit is exceeded

```rust
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type")]
pub enum GatewayEvent {
    RequestReceived {
        request_id: String,
        context: RequestContext,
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
```

#### Scenario: Event emitted on request
- **WHEN** a request enters the gateway
- **THEN** a `RequestReceived` event is emitted with request context

#### Scenario: Event emitted on error
- **WHEN** a provider returns an error
- **THEN** an `ErrorOccurred` event is emitted with error details

### Requirement: Plugin trait
- The gateway MUST define a `Plugin` trait with event handler methods.
- The trait MUST be `Send + Sync` for concurrent access.
- Plugins MUST be able to subscribe to specific events and perform actions.

```rust
#[async_trait]
pub trait Plugin: Send + Sync {
    /// Plugin identifier
    fn name(&self) -> &str;
    
    /// Plugin version
    fn version(&self) -> &str;
    
    /// Events this plugin subscribes to
    fn subscribed_events(&self) -> Vec<EventType>;
    
    /// Initialize plugin with configuration
    async fn init(&mut self, config: serde_json::Value) -> Result<(), PluginError>;
    
    /// Handle an event
    async fn handle_event(&self, event: &GatewayEvent) -> Result<(), PluginError>;
    
    /// Called when plugin is unloaded
    async fn shutdown(&mut self) -> Result<(), PluginError>;
}
```

#### Scenario: Plugin subscribes to events
- **WHEN** a plugin specifies subscribed events
- **THEN** it only receives those events

#### Scenario: Plugin handles event
- **WHEN** a subscribed event occurs
- **THEN** the plugin's handle_event method is called

### Requirement: Event context
- Plugins MUST receive an `EventContext` with access to: event type, timestamp, trace ID, and event-specific data.

```rust
pub struct EventContext {
    pub event_type: EventType,
    pub timestamp: DateTime<Utc>,
    pub trace_id: String,
    pub metadata: HashMap<String, serde_json::Value>,
}
```

#### Scenario: Plugin reads event context
- **WHEN** a plugin handles an event
- **THEN** it can access event metadata and context

### Requirement: Plugin configuration
- Plugins MUST be configurable via YAML/TOML in the gateway config.
- Each plugin MUST have a `name`, `enabled`, `priority`, `subscribe_to`, and plugin-specific `config`.

```yaml
plugins:
  - name: "audit-logger"
    enabled: true
    priority: 100
    subscribe_to:
      - "RequestReceived"
      - "ResponseReceived"
      - "ErrorOccurred"
    config:
      log_level: "info"
      include_body: false
  
  - name: "metrics-exporter"
    enabled: true
    priority: 200
    subscribe_to:
      - "ResponseReceived"
      - "CacheHit"
      - "CacheMiss"
    config:
      export_interval: 60
  
  - name: "alerting"
    enabled: true
    priority: 300
    subscribe_to:
      - "ErrorOccurred"
      - "RateLimitExceeded"
      - "ProviderHealthChanged"
    config:
      webhook_url: "${ALERT_WEBHOOK_URL}"
      threshold:
        error_rate: 0.1
        latency_ms: 5000
  
  - name: "custom-header-injection"
    enabled: true
    priority: 100
    subscribe_to:
      - "RequestReceived"
    config:
      headers:
        - name: "X-Custom-Header"
          value: "${CUSTOM_VALUE}"
```

#### Scenario: Plugin enabled with subscription
- **WHEN** a plugin is configured with `enabled: true`, a priority, and `subscribe_to` events
- **THEN** the plugin is registered with the given priority and receives only the subscribed events

#### Scenario: Plugin disabled by config
- **WHEN** a plugin is configured with `enabled: false`
- **THEN** the plugin is registered but does not receive or handle events

### Requirement: Internal event bus
- The gateway MUST provide an internal `EventBus` for publishing and subscribing to events.
- The internal event bus MUST support multiple subscribers per event type.
- Events MUST be delivered asynchronously to internal subscribers (plugins, modules).
- The internal event bus MUST NOT be exposed to external consumers.

```rust
pub struct EventBus {
    subscribers: HashMap<EventType, Vec<Arc<dyn Plugin>>>,
    metrics: EventMetrics,
}

impl EventBus {
    pub fn subscribe(&mut self, event_type: EventType, plugin: Arc<dyn Plugin>);
    pub async fn publish(&self, event: GatewayEvent) -> Result<(), PluginError>;
    pub async fn publish_all(&self, events: Vec<GatewayEvent>) -> Result<(), PluginError>;
}
```

#### Scenario: Plugin subscribes to event
- **WHEN** a plugin registers for an event type
- **THEN** it receives all events of that type

#### Scenario: Event published
- **WHEN** an event is published
- **THEN** all internal subscribers receive the event asynchronously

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

### Requirement: Plugin pipeline
- The gateway MUST execute plugins in priority order for each event.
- Plugins MUST NOT block the event pipeline.
- Plugin errors MUST be logged but NOT prevent other plugins from executing.

```
Event Flow:
  [Event] → EventBus → Plugin A (priority 100) → Plugin B (priority 200) → Plugin C (priority 300)
                           ↓                        ↓                        ↓
                       Action A                  Action B                  Action C
```

#### Scenario: Plugins execute in priority order
- **WHEN** a request enters the gateway
- **THEN** plugins execute in priority order, then the provider, then response plugins

#### Scenario: Plugin short-circuit
- **WHEN** a plugin returns an error
- **THEN** the pipeline short-circuits and returns the error response

### Requirement: Custom header injection
- Users MUST be able to inject custom headers based on HTTP request properties.
- Header values CAN reference: static values, environment variables, request headers, or computed values.

```yaml
plugins:
  - name: "header-injection"
    enabled: true
    priority: 100
    config:
      headers:
        # Static header
        - name: "X-Gateway-Version"
          value: "1.0.0"
        
        # From environment variable
        - name: "X-Deployment-Env"
          value: "${DEPLOYMENT_ENV}"
        
        # From request header
        - name: "X-Forwarded-For"
          value: "{{request_header:X-Forwarded-For}}"
        
        # Computed value
        - name: "X-Request-ID"
          value: "{{trace_id}}"
        
        # Conditional header
        - name: "X-Priority"
          value: "high"
          conditions:
            - header: "X-Priority-Flag"
              equals: "true"
```

#### Scenario: Static header injection
- **WHEN** a plugin is configured with a static header value
- **THEN** the header is added to every request

#### Scenario: Environment variable header
- **WHEN** a header value references an environment variable
- **THEN** the variable is resolved at request time

#### Scenario: Request header forwarding
- **WHEN** a header value references a request header
- **THEN** the value is copied from the incoming request

#### Scenario: Conditional header
- **WHEN** a header has conditions
- **THEN** the header is only added when all conditions are met

### Requirement: Plugin registration
- Plugins MUST be registered via a `PluginRegistry`.
- The registry MUST support both built-in and external plugins.
- External plugins MUST be loaded from a configurable directory.

```rust
pub struct PluginRegistry {
    plugins: Vec<Arc<dyn Plugin>>,
}

impl PluginRegistry {
    pub fn register(&mut self, plugin: Arc<dyn Plugin>);
    pub async fn init_all(&mut self, config: &PluginConfig) -> Result<(), PluginError>;
    pub fn get_by_name(&self, name: &str) -> Option<Arc<dyn Plugin>>;
    pub fn list(&self) -> Vec<String>;
}
```

#### Scenario: Register built-in plugin
- **WHEN** a built-in plugin is registered
- **THEN** it is available in the plugin registry

#### Scenario: Load external plugin
- **WHEN** an external plugin is configured in the plugins directory
- **THEN** it is loaded and registered

### Requirement: Built-in plugins
- The gateway MUST ship with the following built-in plugins:
  - `header-injection` - Inject custom headers on RequestReceived
  - `audit-logger` - Log all events for compliance
  - `metrics-exporter` - Export metrics on ResponseReceived
  - `alerting` - Alert on ErrorOccurred and RateLimitExceeded
  - `provider-health-monitor` - Monitor provider health changes
  - `cache-warmer` - Pre-warm cache on ConfigReloaded

#### Scenario: Built-in plugins available
- **WHEN** the gateway starts
- **THEN** built-in plugins are registered and available

### Requirement: Event-driven use cases
- The gateway MUST support the following event-driven use cases:
  - **Audit logging**: Log all request/response events for compliance
  - **Metrics export**: Export metrics on response received
  - **Alerting**: Alert on errors, rate limits, or provider health changes
  - **Header injection**: Modify requests based on request properties
  - **Response transformation**: Transform responses based on provider/model
  - **Cache management**: Pre-warm or invalidate cache on events
  - **External API calls**: Call external APIs on specific events
  - **Custom workflows**: User-defined workflows triggered by events

#### Scenario: Audit logging
- **WHEN** RequestReceived or ResponseReceived events occur
- **THEN** the audit-logger plugin logs the event details

#### Scenario: Alerting on errors
- **WHEN** ErrorOccurred event with retryable: false occurs
- **THEN** the alerting plugin sends a webhook notification

#### Scenario: Provider health monitoring
- **WHEN** ProviderHealthChanged event occurs
- **THEN** the provider-health-monitor plugin updates health status and alerts if unhealthy

### Requirement: External plugin support (Future)
- The gateway SHOULD support loading external plugins via WebAssembly (Wasm).
- Wasm plugins MUST be sandboxed and unable to access host resources directly.
- Wasm plugins MUST communicate via a defined ABI (Application Binary Interface).

```yaml
plugins:
  - name: "custom-wasm-plugin"
    enabled: true
    type: "wasm"
    path: "/plugins/custom.wasm"
    config:
      api_key: "${PLUGIN_API_KEY}"
```

#### Scenario: Wasm plugin loaded
- **WHEN** a Wasm plugin is configured with a valid path
- **THEN** the plugin is loaded and executed in a sandbox

#### Scenario: Wasm plugin isolation
- **WHEN** a Wasm plugin crashes
- **THEN** the gateway continues operating with other plugins

### Requirement: Plugin error handling
- Plugin errors MUST NOT crash the gateway.
- Plugin errors MUST be logged with plugin name and error details.
- Failed plugins MUST be skipped for subsequent requests.

#### Scenario: Plugin error logged
- **WHEN** a plugin returns an error
- **THEN** the error is logged with plugin name and details

#### Scenario: Failed plugin skipped
- **WHEN** a plugin fails during init
- **THEN** it is marked as failed and skipped for subsequent requests

### Requirement: Plugin metrics
- The gateway MUST record metrics per plugin: execution count, error count, and latency.
- Metrics MUST be available via OpenTelemetry.

#### Scenario: Plugin metrics recorded
- **WHEN** plugins execute
- **THEN** execution count, error count, and latency are recorded

---

## Examples

### Example 1: Audit Logging Plugin

```yaml
plugins:
  - name: "audit-logger"
    enabled: true
    priority: 100
    subscribe_to:
      - "RequestReceived"
      - "ResponseReceived"
      - "ErrorOccurred"
    config:
      log_level: "info"
      include_headers: true
      include_body: false
      destination: "file"  # file | syslog | http
      file_path: "/var/log/gateway/audit.log"
```

```rust
pub struct AuditLoggerPlugin {
    logger: Arc<dyn Logger>,
}

#[async_trait]
impl Plugin for AuditLoggerPlugin {
    fn name(&self) -> &str { "audit-logger" }
    
    fn subscribed_events(&self) -> Vec<EventType> {
        vec![
            EventType::RequestReceived,
            EventType::ResponseReceived,
            EventType::ErrorOccurred,
        ]
    }
    
    async fn handle_event(&self, event: &GatewayEvent) -> Result<(), PluginError> {
        match event {
            GatewayEvent::RequestReceived { request_id, context } => {
                self.logger.log(format!(
                    "request_received: id={} provider={} model={} client_ip={}",
                    request_id,
                    context.provider.as_deref().unwrap_or("none"),
                    context.model.as_deref().unwrap_or("none"),
                    context.client_ip
                ));
            }
            GatewayEvent::ResponseReceived { request_id, provider, latency_ms, tokens_used } => {
                self.logger.log(format!(
                    "response_received: id={} provider={} latency_ms={} tokens={}",
                    request_id, provider, latency_ms, tokens_used.unwrap_or(0)
                ));
            }
            GatewayEvent::ErrorOccurred { request_id, error, retryable } => {
                self.logger.log(format!(
                    "error: id={} error={} retryable={}",
                    request_id.as_deref().unwrap_or("none"), error, retryable
                ));
            }
            _ => {}
        }
        Ok(())
    }
}
```

### Example 2: Alerting Plugin

```yaml
plugins:
  - name: "alerting"
    enabled: true
    priority: 300
    subscribe_to:
      - "ErrorOccurred"
      - "RateLimitExceeded"
      - "ProviderHealthChanged"
    config:
      webhook_url: "${ALERT_WEBHOOK_URL}"
      threshold:
        error_rate: 0.1
        latency_ms: 5000
      channels:
        - type: "slack"
          webhook: "${SLACK_WEBHOOK}"
        - type: "pagerduty"
          key: "${PAGERDUTY_KEY}"
```

```rust
pub struct AlertingPlugin {
    config: AlertingConfig,
    client: reqwest::Client,
}

#[async_trait]
impl Plugin for AlertingPlugin {
    fn name(&self) -> &str { "alerting" }
    
    fn subscribed_events(&self) -> Vec<EventType> {
        vec![
            EventType::ErrorOccurred,
            EventType::RateLimitExceeded,
            EventType::ProviderHealthChanged,
        ]
    }
    
    async fn handle_event(&self, event: &GatewayEvent) -> Result<(), PluginError> {
        match event {
            GatewayEvent::ErrorOccurred { error, retryable, .. } if !retryable => {
                self.send_alert(Alert {
                    severity: "critical".to_string(),
                    title: "Non-retryable error".to_string(),
                    message: error.clone(),
                }).await?;
            }
            GatewayEvent::ProviderHealthChanged { name, healthy: false } => {
                self.send_alert(Alert {
                    severity: "warning".to_string(),
                    title: "Provider unhealthy".to_string(),
                    message: format!("Provider {} is now unhealthy", name),
                }).await?;
            }
            GatewayEvent::RateLimitExceeded { provider, retry_after_secs, .. } => {
                self.send_alert(Alert {
                    severity: "info".to_string(),
                    title: "Rate limit exceeded".to_string(),
                    message: format!("Provider {} rate limited, retry after {}s", provider, retry_after_secs),
                }).await?;
            }
            _ => {}
        }
        Ok(())
    }
}
```

### Example 3: Custom Header Injection

```yaml
plugins:
  - name: "header-injection"
    enabled: true
    priority: 100
    subscribe_to:
      - "RequestReceived"
    config:
      headers:
        - name: "X-Deployment"
          value: "${DEPLOYMENT_ENV:-production}"
        - name: "X-API-Version"
          value: "{{request_header:X-API-Version}}"
          default: "v1"
        - name: "X-Trace-ID"
          value: "{{trace_id}}"
```

### Example 4: Metrics Exporter

```yaml
plugins:
  - name: "metrics-exporter"
    enabled: true
    priority: 200
    subscribe_to:
      - "ResponseReceived"
      - "CacheHit"
      - "CacheMiss"
    config:
      export_interval: 60
      metrics:
        - name: "gateway_requests_total"
          type: "counter"
          labels: ["provider", "model", "status"]
        - name: "gateway_latency_ms"
          type: "histogram"
          labels: ["provider", "model"]
```

---

## Existing Patterns at Scale

| Project | Pattern | Language | Notes |
|---------|---------|----------|-------|
| **Envoy Proxy** | Filter Chain | C++/Wasm | Industry standard for extensibility |
| **Istio** | WasmPlugin | Go/Wasm | Envoy-based, sandboxed plugins |
| **Kong** | Plugin System | Lua | Request/response transformation |
| **APISIX** | Plugin System | Lua/Wasm | High-performance, multi-language |
| **Vector** | Transform Pipeline | Rust | Source → Transform → Sink |
| **OpenTelemetry Collector** | Receiver/Processor/Exporter | Go | Pluggable pipeline |
| **Fluent Bit** | Plugin System | C | Input/Filter/Output plugins |
| **Cloudflare Workers** | JavaScript/Wasm | JS/Rust | User code execution at edge |
| **Traefik** | Middleware Chain | Go | Configurable middleware |
| **Caddy** | HTTP Handler Chain | Go | Modular handler system |

---

## Recommended Approach

For the Rust AI Gateway, use a **hybrid approach**:

1. **Tower Layer/Service** - For Rust-native plugins (built-in and external crates)
2. **Configuration-driven** - For simple header injection and transformations
3. **Wasm plugins** (Future) - For sandboxed user-provided code

This provides:
- **Type safety** for built-in plugins
- **Flexibility** for configuration-based plugins
- **Isolation** for untrusted user code (Wasm)
