# Tributary Gateway - Implementation Plan

## Overview

This document provides a high-level roadmap for building the Tributary Gateway. For detailed behavioral specifications, see `openspec/specs/`.

---

## Architecture Principles

- **Zero-cost abstractions** - Leverage Rust's type system and compile-time guarantees
- **Async-first** - Use tokio for the async runtime with streaming support
- **Modular design** - Each feature is isolated in its own crate or module
- **Configuration-driven** - YAML/TOML for all configuration with hot-reload support
- **Observable** - OpenTelemetry integration for tracing, metrics, and logging

---

## Technology Stack

| Component | Technology | Rationale |
|-----------|------------|-----------|
| HTTP Server | `axum` + `axum-server` | Ergonomic, Tower-based, TLS support |
| Async Runtime | `tokio` | De facto standard for Rust async |
| Serialization | `serde` + `serde_yaml`/`serde_toml` | De facto standard for Rust configuration and data |
| HTTP Client | `reqwest` with streaming | Mature, supports streaming and connection pooling |
| TLS | `rustls` | Memory-safe TLS implementation |
| HTTP/3 (QUIC) | `quinn` | QUIC/HTTP3 implementation |
| Rate Limiting | `governor` | Token bucket rate limiter with backpressure |
| Caching | Pluggable trait (`CacheBackend`) | Redis, Valkey, in-memory, or custom backends |
| OpenTelemetry | `opentelemetry` + `tracing` | Standard observability |
| Object Storage | `rustfs` | S3-compatible storage for telemetry data |
| CLI Parsing | `clap` | Industry standard for Rust CLI tools |
| Error Handling | `thiserror` + `anyhow` | Structured errors with context |
| Logging | `tracing-subscriber` | Structured, async-aware logging |
| IaC | Terraform | Infrastructure-as-code for gateway configuration |

---

## Project Structure

```
tributary-gateway/
├── Cargo.toml                    # Workspace root
├── crates/
│   ├── gateway-core/             # Core library: providers, routing, middleware
│   ├── gateway-api/              # HTTP API layer (axum handlers)
│   ├── gateway-cli/              # CLI tool for configuration and management
│   ├── gateway-config/           # Configuration schemas and validation
│   ├── gateway-cache/            # Pluggable cache backends
│   └── gateway-telemetry/        # OpenTelemetry + RustFS integration
├── terraform/                    # Terraform provider (Go)
│   ├── provider/
│   └── modules/
├── config/
│   ├── default.yaml
│   └── example.yaml
├── docs/
│   ├── specs/                    # Detailed specifications
│   └── implementation-plan.md    # This document
├── k8s/                          # Kubernetes manifests
├── monitoring/                   # Grafana dashboards
└── .github/workflows/            # CI/CD
```

---

## Specifications

OpenSpec is the single source of truth for behavioral requirements. Specs live in `openspec/specs/`.

| Spec | Name | OpenSpec Path | Dependencies | Effort |
|------|------|---------------|--------------|--------|
| Configuration | Config loading & validation | [configuration](../openspec/specs/configuration/spec.md) | None | 1 week |
| Provider Abstraction | Provider trait & implementations | [provider-abstraction](../openspec/specs/provider-abstraction/spec.md) | Configuration | 2 weeks |
| Request Routing | Provider selection & fallback | [request-routing](../openspec/specs/request-routing/spec.md) | Provider Abstraction | 1 week |
| HTTP API | Chat completions, SSE streaming | [http-api](../openspec/specs/http-api/spec.md) | Configuration | 1 week |
| Transport Layer | HTTPS, HTTP/3 (QUIC), mTLS | [transport-layer](../openspec/specs/transport-layer/spec.md) | Configuration | 3 weeks |
| Plugin System | DI & extensibility | [plugin-system](../openspec/specs/plugin-system/spec.md) | Configuration | 3 weeks |
| Response Caching | moka-based cache | [response-caching](../openspec/specs/response-caching/spec.md) | Plugin System | 1 week |
| Pluggable Cache | Redis/Valkey/memory backends | [pluggable-cache](../openspec/specs/pluggable-cache/spec.md) | Response Caching | 2 weeks |
| Observability | OpenTelemetry tracing & metrics | [observability](../openspec/specs/observability/spec.md) | Plugin System | 2 weeks |
| Telemetry Storage | RustFS cloud storage | [telemetry-storage](../openspec/specs/telemetry-storage/spec.md) | Observability | 2 weeks |
| Enterprise Features | SSO, RBAC, audit, compliance | [enterprise-features](../openspec/specs/enterprise-features/spec.md) | Configuration | 4 weeks |
| Feature Flags | Config-driven feature flags + usage telemetry | [feature-flags](../openspec/specs/feature-flags/spec.md) | Configuration | 2 weeks |
| Web UI | Admin dashboard, user management | [web-ui](../openspec/specs/web-ui/spec.md) | Enterprise Features | 4 weeks |
| CLI | Command-line interface | [cli](../openspec/specs/cli/spec.md) | Configuration | 1 week |
| Production Readiness | K8s, Docker, CI/CD | [production-readiness](../openspec/specs/production-readiness/spec.md) | All core specs | 2 weeks |
| Terraform Provider | IaC for gateway config | [terraform-provider](../openspec/specs/terraform-provider/spec.md) | Configuration | 3 weeks |

---

## Dependency Graph

```
                         ┌─────────────┐
                         │ Foundation  │
                         └──────┬──────┘
                                │
              ┌─────────────────┼─────────────────┐
              │                 │                 │
              ▼                 ▼                 ▼
       ┌─────────────┐  ┌─────────────┐  ┌─────────────┐
       │   Core      │  │   Config    │  │  Terraform  │
       │  Gateway    │  │   System    │  │   Provider  │
       └──────┬──────┘  └──────┬──────┘  └─────────────┘
              │                 │
              ▼                 ▼
       ┌─────────���───────────────────────┐
       │         Plugin System           │
       │   (DI & Extensibility Layer)    │
       └───────────────┬─────────────────┘
                       │
       ┌───────────────┼───────────────┬───────────────┐
       │               │               │               │
       ▼               ▼               ▼               ▼
┌─────────────┐ ┌─────────────┐ ┌─────────────┐ ┌─────────────┐
│  Transport  │ │  Middleware  │ │ Observability│ │   Other     │
│  Layer      │ │  (Auth, RL) │ │   (OTEL)    │ │  Plugins    │
│ (TLS, QUIC) │ │             │ │             │ │             │
└──────┬──────┘ └──────┬──────┘ └──────┬──────┘ └─────────────┘
       │               │               │
       └───────────────┼───────────────┘
                       │
                       ▼
                ┌─────────────┐
                │ Production  │
                │  Readiness  │
                └─────────────┘
```

---

## Recommended Implementation Order

1. **Foundation** - Start here, everything depends on it
2. **Core Gateway** - Get a working gateway ASAP
3. **Config System** - Configuration loading & validation
4. **Plugin System** - DI layer enables all extensibility
5. **Transport Layer** - HTTPS, HTTP/3 (QUIC), mTLS (critical for production)
6. **HTTP API** - Chat completions, SSE streaming
7. **Middleware** - Auth, rate limiting (uses plugin system)
8. **Pluggable Cache** - Redis/Valkey/memory backends
9. **Observability** - OpenTelemetry (uses plugin system)
10. **Telemetry Storage** - RustFS cloud storage
11. **Production Readiness** - K8s, Docker, CI/CD
12. **Terraform Provider** - Can parallel with everything

---

## Plugin System Architecture

The gateway uses an **event-driven Dependency Injection** approach with a **hybrid event bus** supporting both internal plugins and external consumers.

### Design Principles

1. **Event-driven** - Plugins subscribe to events and perform actions
2. **Trait-based DI** - All extensible components implement traits
3. **Configuration-driven** - Plugins configured via YAML/TOML
4. **Priority ordering** - Plugins execute in configured order
5. **Error isolation** - Plugin failures don't crash the gateway
6. **Metrics** - Per-plugin execution metrics via OpenTelemetry

### SSO Group Mapping

The gateway supports SSO group → team mapping for enterprise adoption:

```yaml
sso:
  group_mapping:
    # OIDC groups → gateway teams
    - sso_group: "Engineering"
      gateway_team: "engineering"
      role: "team-lead"
    
    - sso_group: "Engineering-Backend"
      gateway_team: "backend-team"
      role: "member"
    
    - sso_group: "Platform-Admins"
      gateway_team: "platform-admins"
      role: "admin"
    
    # Default role for users without group mapping
    default_role: "viewer"
  
  attribute_mapping:
    user_id: "sub"
    email: "email"
    name: "name"
    groups: "groups"
    department: "department"
    job_title: "job_title"
```

**Web UI shows**:
- User profile (name, email, department, job title)
- SSO group memberships
- Team assignments (based on group mapping)
- Role in each team
- User list with filtering by group/team/role

### Feature Flags (Config-driven)

The gateway supports feature flags for controlled rollouts, configured via YAML/TOML or Terraform (no remote toggling):

```yaml
feature_flags:
  # Global flags
  new_streaming_protocol:
    enabled: true
    description: "Use new streaming protocol"
    owner: "platform-team"
  
  # Per-team flags
  advanced_rate_limiting:
    enabled: true
    teams:
      - "engineering"
      - "platform-admins"
    description: "Enable advanced rate limiting per team"
  
  # Per-user flags
  beta_provider_support:
    enabled: false
    users:
      - "user@example.com"
```

**Usage telemetry** (opt-in, no phone home):

| Storage | Use Case | Dependencies | Internal/External |
|---------|----------|--------------|-------------------|
| **Vendor endpoint** | Default telemetry for product intelligence | None | External (vendor) |
| **Local file** | On-prem backup, no dependencies | None | Internal only |
| **PostgreSQL** | Enterprise with existing DB | PostgreSQL | Internal or external |
| **ClickHouse** | Fast analytics, high volume | ClickHouse | Internal or external |
| **RustFS/S3** | Object storage, long-term | RustFS/S3 | Internal or external |
| **OpenTelemetry** | OTLP export to existing backend | OTLP collector | Internal or external |

**Note**: Usage telemetry is enabled by default and sends anonymized data to the vendor endpoint. Enterprises can disable telemetry or configure their own endpoint. No PII is ever sent.

```yaml
usage_telemetry:
  enabled: true  # Enabled by default (anonymized)
  anonymize: true  # Anonymize all user data
  
  # Vendor endpoint (default, for product intelligence)
  vendor_endpoint:
    enabled: true
    url: "https://telemetry.example.com/v1/usage"
    api_key: "${USAGE_TELEMETRY_API_KEY}"  # Enterprise provides API key
  
  # Optional: local storage backup
  local:
    enabled: false
    path: "/var/lib/gateway/telemetry"
    retention_days: 90
  
  # Optional: enterprise-controlled endpoints
  storage:
    postgresql:
      enabled: false
      url: "${DATABASE_URL}"
      table: "gateway_usage"
    clickhouse:
      enabled: false
      url: "http://clickhouse:8123"
      database: "gateway"
    rustfs:
      enabled: false
      bucket: "gateway-telemetry"
      prefix: "usage/"
    otlp:
      enabled: false
      endpoint: "http://localhost:4317"
```

### Event Architecture

```
┌─────────────────────────────────────────────────────────────────┐
│                        AI Gateway                               │
├─────────────────────────────────────────────────────────────────┤
│  ┌─────────────────────────────────────────────────────────┐   │
│  │                    Internal Event Bus                    │   │
│  │  ┌──────────┐  ┌──────────┐  ┌──────────┐             │   │
│  │  │ Plugin A │  │ Plugin B │  │ Plugin C │  ...         │   │
│  │  └──────────┘  └──────────┘  └──────────┘             │   │
│  └─────────────────────────────────────────────────────────┘   │
│                              │                                  │
│                              ▼                                  │
│  ┌─────────────────────────────────────────────────────────┐   │
│  │                   External Event API                     │   │
│  │  ┌──────────┐  ┌──────────┐  ┌──────────┐             │   │
│  │  │ Webhooks │  │   SSE    │  │WebSocket │             │   │
│  │  └──────────┘  └──────────┘  └──────────┘             │   │
│  └─────────────────────────────────────────────────────────┘   │
└─────────────────────────────────────────────────────────────────┘
                              │
                              ▼
┌─────────────────────────────────────────────────────────────────┐
│                     External Consumers                          │
│  ┌──────────┐  ┌──────────┐  ┌──────────┐  ┌──────────┐      │
│  │  Audit   │  │ Metrics  │  │ Alerting │  │ Custom   │      │
│  │  System  │  │ Backend  │  │ Service  │  │ App      │      │
│  └──────────┘  └──────────┘  └──────────┘  └──────────┘      │
└─────────────────────────────────────────────────────────────────┘
```

### Event Types

| Event | Description | Example Use Case |
|-------|-------------|------------------|
| `RequestReceived` | Request enters gateway | Header injection, audit logging |
| `RequestForwarded` | Request sent to provider | Metrics, logging |
| `ResponseReceived` | Response from provider | Metrics, alerting |
| `ResponseSent` | Response sent to client | Audit logging |
| `ErrorOccurred` | Error occurred | Alerting, retry logic |
| `Provider健康Changed` | Provider health changed | Alerting, failover |
| `ConfigReloaded` | Config reloaded | Cache invalidation |
| `CacheHit` | Cache hit | Metrics |
| `CacheMiss` | Cache miss | Metrics, cache warming |
| `RateLimitExceeded` | Rate limit exceeded | Alerting, logging |

### Internal vs External

| Aspect | Internal Event Bus | External Event API |
|--------|-------------------|-------------------|
| **Consumers** | Plugins, modules | External systems |
| **Protocol** | In-process | HTTP/WebSocket |
| **Latency** | Microseconds | Milliseconds |
| **Security** | Trusted | Auth required |
| **Rate Limiting** | None | Configurable |
| **Use Case** | Plugin coordination | External integration |

### Example: Internal Plugin

```yaml
plugins:
  - name: "audit-logger"
    enabled: true
    priority: 100
    subscribe_to:
      - "RequestReceived"
      - "ResponseReceived"
    config:
      log_level: "info"
```

### Example: External Webhook

```yaml
event_api:
  enabled: true
  webhooks:
    - name: "external-audit"
      url: "https://audit.example.com/events"
      events: ["RequestReceived", "ResponseReceived"]
      auth:
        type: "bearer"
        token: "${AUDIT_TOKEN}"
      retry:
        max_attempts: 3
        backoff: "exponential"
```

### Example: External SSE

```yaml
event_api:
  sse:
    enabled: true
    path: "/events/stream"
    auth:
      type: "api_key"
    rate_limit:
      requests_per_minute: 100
```

### Reference Implementations

| Project | Pattern | Language | Notes |
|---------|---------|----------|-------|
| **Kubernetes** | CRDs/Operators + Watch API | Go | Internal controllers + external watch |
| **Envoy Proxy** | Filter Chain + Access Logs | C++/Wasm | Internal filters + external logging |
| **Kong** | Plugin System + Webhooks | Lua | Internal plugins + external delivery |
| **Datadog Agent** | Checks + Forwarder | Go | Internal collection + external shipping |
| **Prometheus** | Scraper + Remote Write | Go | Internal metrics + external export |

For detailed specifications, see `openspec/specs/plugin-system/spec.md`.

---

## Configuration Example

```yaml
server:
  host: "0.0.0.0"
  port: 8080
  workers: 4
  
  tls:
    enabled: true
    cert_file: "/etc/gateway/tls/cert.pem"
    key_file: "/etc/gateway/tls/key.pem"
  
  http2:
    enabled: true
    max_concurrent_streams: 100
  
  http3:
    enabled: true
    port: 8443
    max_idle_timeout: 30s
  
  limits:
    max_connections: 10000
    max_connections_per_ip: 100

providers:
  openai:
    api_key: "${OPENAI_API_KEY}"
    base_url: "https://api.openai.com/v1"
    models:
      - gpt-4
      - gpt-3.5-turbo
    rate_limit:
      requests_per_minute: 60
      tokens_per_minute: 100000

routing:
  default_provider: "openai"
  fallback_providers:
    - anthropic
    - google

cache:
  response:
    enabled: true
    backend: "memory"
  rate_limit:
    enabled: true
    backend: "memory"

telemetry:
  enabled: true
  exporters:
    otlp:
      endpoint: "http://localhost:4317"
    storage:
      enabled: true
      provider: "s3"
      bucket: "ai-gateway-telemetry"
```

---

## Next Steps

1. Review and finalize specs
2. Start implementation with Spec 01
3. Set up CI/CD pipeline
4. Begin core gateway development
