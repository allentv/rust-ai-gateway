# Plugin System

## Purpose
Provide a configurable, extensible architecture using dependency injection and an event-driven plugin system that allows users to swap features in/out and perform actions based on gateway events, without modifying gateway core code.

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