# Plugin System Design Notes

Reference material for the plugin system. Behavioral requirements live in the [plugin-system spec](../openspec/specs/plugin-system/spec.md) and [event-api spec](../openspec/specs/event-api/spec.md).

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

For the Tributary Gateway, use a **hybrid approach**:

1. **Tower Layer/Service** - For Rust-native plugins (built-in and external crates)
2. **Configuration-driven** - For simple header injection and transformations
3. **Wasm plugins** (Future) - For sandboxed user-provided code

This provides:
- **Type safety** for built-in plugins
- **Flexibility** for configuration-based plugins
- **Isolation** for untrusted user code (Wasm)
