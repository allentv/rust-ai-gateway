# OpenSpec Comprehensive Summary

**Total specs: 34 | Archived (implemented) changes: 16**

---

## 1. A2A Gateway
- **Description**: Native Agent-to-Agent (A2A) protocol support enabling agents to discover and communicate with each other via the A2A protocol, with governance and observability.
- **Key Features**:
  - A2A client support (agent discovery, invocation)
  - A2A server support (agent registration, authentication)
  - Agent cards (well-known/agent.json)
  - Governance per virtual key and team (allow/deny agents)
  - A2A gateway API endpoints (list, invoke, register, remove agents)
  - A2A-MCP integration (A2A agents using MCP tools, A2A agents as MCP servers)
  - Observability (logging, Prometheus metrics, OpenTelemetry tracing)
- **Status**: Unimplemented
- **Archived Changes**: None

---

## 2. API Key Management
- **Description**: Manage API key lifecycle — secure storage, creation, listing, revocation, and migration from config-based keys.
- **Key Features**:
  - Secure storage (SHA-256 hashes with per-instance salt)
  - Key creation API (POST /v1/keys) — full secret shown once
  - Key listing API (GET /v1/keys) — never exposes secret/hash
  - Key revocation API (DELETE /v1/keys/:id) — soft delete
  - Config-based key migration (auto-import on first startup)
  - Key identification for rate limiting (per key ID)
- **Status**: Implemented
- **Archived Changes**: `2026-09-23-api-key-management`

---

## 3. Authentication
- **Description**: Gate the gateway API with API key validation so only authorized clients can make requests.
- **Key Features**:
  - API key validation (hash-based, with instance salt)
  - Authorization header support (Bearer token)
  - Revoked key rejection
  - Open mode (empty key list accepts any key)
  - Session token support (alternative to API keys)
  - SSO/OIDC/SAML integration (planned)
  - Dynamic API key storage (persistence layer)
  - API key CRUD API (create, list, revoke)
- **Status**: Implemented
- **Archived Changes**: None (part of api-key-management)

---

## 4. Benchmarking
- **Description**: Reproducible performance benchmarks covering streaming latency, throughput, memory efficiency, provider failover, and competitive comparisons.
- **Key Features**:
  - Streaming latency benchmark (p50/p95/p99/p99.9 at 1/10/50/100 concurrency)
  - Throughput benchmark (req/s at 100/500/1000/5000 connections via oha)
  - Memory footprint benchmark (RSS at idle and under load)
  - Failover latency benchmark (detection to successful fallback)
  - Competitive comparison benchmark (vs LiteLLM — deferred to post-launch)
  - Cold start benchmark (time to first request served)
  - Benchmark CI pipeline (GitHub Actions, PR comments)
  - Reproducible benchmark environment (Docker Compose)
  - Mock provider for controlled testing
- **Status**: Unimplemented
- **Archived Changes**: None

---

## 5. Cache Instances Wiring
- **Description**: Wire separate CacheBackend instances to distinct subsystems (response cache, rate-limit state, session cache) so each operates independently.
- **Key Features**:
  - Named cache instances (response, rate_limit, session)
  - Per-instance backend selection (memory, redis, valkey)
  - Response cache instance (replaces moka-only ChatCache)
  - Rate-limit state cache (optional, supports distributed rate limiting)
  - Session cache (get/set/delete/clear, no-op when unconfigured)
  - Fallback behavior (sensible defaults when instances not configured)
  - Config structure with instances map
- **Status**: Implemented
- **Archived Changes**: `2026-09-26-cache-instances-wiring`

---

## 6. CLI
- **Description**: Command-line tool for validating and inspecting gateway configuration and managing the gateway.
- **Key Features**:
  - Config validation command (config validate)
  - Config show command (config show — displays as JSON)
  - Status command (shows providers, models, server info)
  - Cache commands (cache clear, cache stats)
- **Status**: Implemented
- **Archived Changes**: None

---

## 7. Configuration
- **Description**: Declarative gateway configuration (YAML/TOML/JSON) covering server, providers, routing, cache, telemetry, and metering, with environment variable substitution and startup validation.
- **Key Features**:
  - Multi-format config loading (YAML, TOML, JSON with auto-detection)
  - Environment variable substitution (${ENV_VAR} syntax)
  - Config validation at startup (port, providers, API keys, TTL)
  - Comprehensive config schema (GatewayConfig, ServerConfig, ProviderConfig, etc.)
  - Default configuration files (default.yaml, example.yaml)
  - Config hot-reload (file watching, validation, runtime state rebuild)
- **Status**: Implemented
- **Archived Changes**: `2026-09-26-config-hot-reload`

---

## 8. Cost Metering
- **Description**: Track token usage and estimated cost per request, key, and provider so usage can be reported and billed.
- **Key Features**:
  - Usage recording and aggregation (lock-free counters)
  - Cost estimation (per-token pricing models)
  - Per-virtual-key cost tracking and budget enforcement
  - Per-team cost tracking and budget enforcement
  - Cost API endpoints (usage, usage per key, usage per team, pricing)
  - Usage and cost response headers (x-tributary-usage-*, x-tributary-cost-micros)
  - Streaming usage passthrough
- **Status**: Implemented
- **Archived Changes**: `2026-09-23-usage-cost-headers`

---

## 9. Enterprise Features
- **Description**: Enterprise-grade features including SSO/SAML/OIDC, virtual keys with per-team budgets, RBAC, audit logging, and compliance support.
- **Key Features**:
  - SSO/OIDC/SAML integration (Okta, Azure AD, Keycloak, Google Workspace)
  - SSO group mapping to teams
  - SSO user attribute extraction
  - Group-based access control (GBAC)
  - Virtual keys with per-team budgets and rate limits
  - Role-based access control (admin, team-lead, member, viewer)
  - Audit logging (all API requests/responses with metadata)
  - Compliance support (SOC 2, HIPAA, data residency, air-gapped)
  - Provider management (CRUD API)
  - Team management
  - Monitoring and alerting (Prometheus metrics)
- **Status**: Unimplemented
- **Archived Changes**: None

---

## 10. Event API
- **Description**: External event delivery surface — webhooks, SSE, and WebSocket subscriptions plus REST management endpoints.
- **Key Features**:
  - Internal event bus (gateway-events crate, tokio broadcast channel)
  - Event types (12 variants: RequestReceived, ResponseReceived, ErrorOccurred, etc.)
  - Filtered subscriptions (per-EventType)
  - Plugin trait + PluginManager lifecycle
  - Webhook delivery (WebhookDeliverer with retry)
  - Subscription store (in-memory CRUD)
  - SSE endpoint (GET /events/stream)
  - WebSocket endpoint (GET /events/ws)
  - REST management endpoints (GET /events, POST/DELETE /events/subscribe, GET /events/subscriptions)
  - Auth and rate limiting on event endpoints
- **Status**: Implemented
- **Archived Changes**: `2026-09-23-event-api`

---

## 11. Feature Flags
- **Description**: Configuration-driven feature flag management for on-premise enterprise deployments.
- **Key Features**:
  - Feature flags defined in config files (YAML/TOML/Terraform)
  - Per-team and per-user targeting
  - O(1) per-request evaluation
  - In-memory caching with configurable TTL
  - Feature flag API (REST endpoints for management)
  - Feature flag events (emitted to event bus)
  - Feature flag UI (planned)
  - No external service dependency (no LaunchDarkly, Unleash, etc.)
- **Status**: Unimplemented
- **Archived Changes**: None

---

## 12. Governance
- **Description**: Centralized policy engine and data governance framework — controlling what requests are allowed, how data is classified and protected, and how compliance is demonstrated.
- **Key Features**:
  - Policy engine (priority-ordered, allow/deny/log/transform decisions)
  - Request content policies (model allowlist/denylist, provider allowlist/denylist, key_has_team, estimated_cost_gt, token_count_gt, content_pattern, rate_limit)
  - Content pattern matching (contains, regex, exact, word_list)
  - Request routing policies (decision tree with match conditions)
  - Routing action types (allocate, cost_aware, compliance_route)
  - Match conditions (team, key_metadata, request_body_contains, system_prompt_contains, provider, model, time_of_day, cost_budget_remaining, pii_detected, request_size_tokens, latency_sla, region)
  - PII detection and redaction
  - Prompt injection blocking
  - Audit logging for all policy decisions
  - Dry-run mode for routing rules
- **Status**: Unimplemented
- **Archived Changes**: None

---

## 13. HTTP API
- **Description**: Serve the gateway's HTTP surface: chat completions with SSE streaming, health, and model listing — OpenAI-compatible request/response formats.
- **Key Features**:
  - Chat completions endpoint (POST /v1/chat/completions)
  - SSE streaming responses (stream: true)
  - Health endpoint (GET /health)
  - Readiness endpoint (GET /ready)
  - Models endpoint (GET /v1/models)
  - Server startup and shutdown (graceful, CORS, tracing)
  - User management endpoints (POST /v1/users, GET /v1/users, POST /v1/auth/login)
  - API key management endpoints (POST /v1/keys, GET /v1/keys, DELETE /v1/keys/:id)
  - Static file serving (embedded UI at /ui)
  - OpenAPI specification endpoint (GET /openapi.json)
  - OpenAPI spec accuracy (auto-generated from source annotations)
- **Status**: Implemented
- **Archived Changes**: `2026-09-23-openapi-spec`

---

## 14. kagent Integration
- **Description**: Integration with kagent.dev for deploying and managing AI agents on Kubernetes with declarative CRDs, GitOps, and RBAC.
- **Key Features**:
  - kagent CRD support (Agent, AgentTool, AgentPolicy)
  - kagent runtime integration (Agent Substrate runtime, BYO framework support)
  - kagent MCP integration (MCP tool servers, MCP gateway)
  - kagent A2A integration (agent discovery, invocation)
  - kagent observability (OpenTelemetry, Prometheus, structured logging)
  - kagent GitOps integration (declarative CRDs, kubectl, Helm)
  - kagent security (RBAC, sandbox, security isolation)
- **Status**: Unimplemented
- **Archived Changes**: None

---

## 15. Local Observability Stack
- **Description**: Full local observability pipeline with load generation, customer scenario replay, and E2E test harness.
- **Key Features**:
  - Observability stack deployment (OTel Collector, Prometheus, Grafana, Loki, Tempo)
  - Local K8s cluster (k3d with gateway Helm chart, mock-provider)
  - Load generation (k6 with constant rate, ramp-up, spike patterns)
  - Scenario replay (ingest customer trace/log dumps)
  - E2E test harness (assert on metrics, traces, logs via APIs)
- **Status**: Implemented
- **Archived Changes**: `2026-09-25-local-observability-stack`

---

## 16. MCP API
- **Description**: HTTP endpoints for MCP tool listing, invocation, and server management, with per-key and per-team governance.
- **Key Features**:
  - Tool listing endpoint (POST /v1/mcp/tools/list)
  - Tool invocation endpoint (POST /v1/mcp/tools/call)
  - Server management endpoints (POST/GET/DELETE /v1/mcp/servers)
  - Tool governance (allowed_tools, denied_tools per virtual key and team)
  - LLM integration (tool definition injection, tool call routing)
- **Status**: Implemented
- **Archived Changes**: `2026-09-27-mcp-api-client-specs`

---

## 17. MCP Client
- **Description**: Connect to external MCP servers to discover and invoke tools, enabling AI agents to use tools via third-party MCP servers.
- **Key Features**:
  - MCP server connection (HTTP/SSE transport, lifecycle management)
  - Tool discovery (tools/list, cached with configurable TTL, merged from multiple servers)
  - Tool invocation (tools/call, routing to correct server)
  - Server registry (status tracking: connected/disconnected/error)
- **Status**: Implemented
- **Archived Changes**: `2026-09-27-mcp-api-client-specs`

---

## 18. MCP Gateway
- **Description**: Native Model Context Protocol support for the AI gateway, enabling AI agents to discover and use tools via the MCP protocol.
- **Key Features**:
  - MCP client support (tool discovery, invocation, server registration)
  - MCP server support (exposing tools, authentication)
  - Tool governance (per virtual key and team)
  - MCP gateway API endpoints (tools/list, tools/call, servers)
  - MCP integration with LLM routing (tool definition injection, tool call routing)
  - MCP observability (logging, Prometheus metrics, OpenTelemetry tracing)
- **Status**: Implemented
- **Archived Changes**: `2026-09-27-mcp-gateway`

---

## 19. Observability
- **Description**: Structured logging, distributed tracing, and metrics via OpenTelemetry for request behavior, latency, token usage, and error rates.
- **Key Features**:
  - Structured logging (tracing with env-filtered subscriber)
  - Automatic tracing (TraceLayer, telemetry middleware)
  - OpenTelemetry telemetry setup (tracer, meter from TelemetryConfig)
  - Metrics (request count, token usage, latency, error rate per provider)
  - Dashboards (Grafana dashboard with OpenTelemetry data)
- **Status**: Implemented
- **Archived Changes**: None

---

## 20. Persistence Layer
- **Description**: Shared database abstraction — pluggable backend (SQLite, PostgreSQL, MySQL), connection pooling, and migration framework.
- **Key Features**:
  - Pluggable storage backend (StorageBackend trait)
  - Three built-in backends: SQLite (embedded default), PostgreSQL, MySQL
  - Configuration via storage.backend, storage.database_url, storage.database_path
  - Connection pool (initialized at startup, shared via AppState)
  - Migration framework (auto-apply on startup, idempotent)
  - SQLite embedded mode (WAL mode, zero external services)
  - PostgreSQL support (opt-in via cargo feature)
  - MySQL support (opt-in via cargo feature)
- **Status**: Implemented
- **Archived Changes**: `2026-09-20-persistence-layer`

---

## 21. Playground UI
- **Description**: Embedded web playground for interacting with the gateway via chat and managing API keys, served as static files from the gateway binary.
- **Key Features**:
  - Static file serving at /ui (embedded in binary)
  - Build pipeline (TypeScript, Vite, pnpm, rust_embed)
  - Chat playground (text input, model selector, streaming response, usage display)
  - API key management panel (list, create, revoke keys)
- **Status**: Implemented
- **Archived Changes**: `2026-09-20-playground-ui`

---

## 22. Pluggable Cache
- **Description**: Trait-based cache layer allowing users to configure preferred backend (Redis, Valkey, in-memory, or custom) through a common interface.
- **Key Features**:
  - CacheBackend trait (get, set, delete, exists, increment, clear, stats)
  - In-memory backend (moka::future::Cache with TTL and max size)
  - Redis/Valkey backend (fred client, connection pooling, default in builds)
  - Cache factory (creates backends from config: memory/redis/valkey)
  - Separate cache instances (response, rate-limit, session)
  - Custom backend support (implement CacheBackend trait)
- **Status**: Implemented
- **Archived Changes**: None

---

## 23. Plugin System
- **Description**: Configurable, extensible architecture using dependency injection and an event-driven plugin system for swapping features in/out.
- **Key Features**:
  - Event types (12 variants: RequestReceived, ResponseReceived, ErrorOccurred, etc.)
  - Plugin trait (async, Send+Sync, event handler methods)
  - Event context (event type, timestamp, trace ID, metadata)
  - Plugin configuration (YAML/TOML, enabled, priority, subscribe_to)
  - Internal event bus (fan-out, async delivery, multiple subscribers)
  - Plugin pipeline (priority order, non-blocking, error isolation)
  - Custom header injection (static, env vars, request headers, conditional)
  - Plugin registration (PluginRegistry, built-in and external plugins)
  - Plugin metrics (execution count, error count, latency)
- **Status**: Implemented
- **Archived Changes**: `2026-09-25-plugin-system`

---

## 24. Provider Abstraction
- **Description**: Unified interface for AI providers with a common request/response model and streaming support, making the gateway provider-agnostic.
- **Key Features**:
  - Provider trait (complete_chat, stream_chat, name, supports_streaming, etc.)
  - Supported providers:
    - Tier 1: OpenAI, Alibaba Qwen, Google, Anthropic, Mistral AI (50+ models each)
    - Tier 2: Zhipu AI, DeepSeek, NVIDIA, MiniMax, Meta-Llama, Moonshot, Tencent, X-AI, ByteDance, Amazon, Cohere, Perplexity, etc.
    - Tier 3: Specialized/smaller providers
  - OpenRouter virtual aliases (~openai/gpt-latest, etc.)
  - OpenAI provider with streaming (SSE)
  - Anthropic provider with streaming (SSE)
  - Google provider (stub)
  - Custom OpenAI-compatible provider (Tier 2/3 support)
  - Provider configuration via YAML
  - Provider isolation (self-contained implementations)
  - Provider management API (CRUD endpoints)
  - Provider management with virtual keys
- **Status**: Implemented
- **Archived Changes**: None

---

## 25. Rate Limiting
- **Description**: Enforce configurable rate limits per provider and per API key using token bucket semantics, rejecting excess traffic with 429 responses.
- **Key Features**:
  - Per-provider rate limiting (governor token bucket)
  - Per-key rate limiting
  - HTTP 429 responses with Retry-After header
  - Tower middleware integration (RateLimitMiddleware, RateLimitLayer)
- **Status**: Implemented
- **Archived Changes**: `2026-09-20-rate-limit-per-key`

---

## 26. Request Routing
- **Description**: Select the provider that handles each chat request — by explicit provider, by model support with fallback, or by configured default.
- **Key Features**:
  - Router with provider registry
  - Model-based provider selection (default → fallback → ModelNotSupported)
  - Explicit provider selection
  - Streaming routing (route_stream)
- **Status**: Implemented
- **Archived Changes**: None

---

## 27. Response Caching
- **Description**: Deduplicate identical chat requests with configurable TTL and maximum size using a high-performance concurrent cache.
- **Key Features**:
  - Cache with TTL and size bounds (moka::future::Cache)
  - Hash-based cache keys (model, messages, temperature, max_tokens)
  - Cache operations (get, put, clear, stats)
  - Tower middleware integration (CacheLayer, CacheMiddleware)
  - API endpoints (GET /v1/cache/stats, DELETE /v1/cache)
  - CLI commands (gateway-cli cache stats, gateway-cli cache clear)
  - Streaming responses not cached
- **Status**: Implemented
- **Archived Changes**: None

---

## 28. Terraform Provider
- **Description**: Go-based Terraform provider for infrastructure-as-code management of gateway configuration.
- **Key Features**:
  - Provider schema (config_path field, YAML-based)
  - Gateway config resource (tributary_config)
  - Provider resource (tributary_provider)
  - Routing resource (tributary_routing)
  - Cache resource (tributary_cache)
  - Rate limit resource (tributary_rate_limit)
  - Telemetry resource (tributary_telemetry)
  - Data sources (tributary_config)
  - Deferred: governance policy, routing rule, PII detection, data retention resources
  - Deferred: Cloud deployment modules (AWS, Azure, GCP)
  - Deferred: CLI integration (terraform export/import)
- **Status**: Partially Implemented
- **Archived Changes**: None

---

## 29. Telemetry Storage
- **Description**: Pluggable storage backend for observability data using RustFS for S3-compatible interoperability across cloud providers.
- **Key Features**:
  - Telemetry storage configuration (enabled, endpoint, service_name, protocol, headers)
  - OTLP exporter integration (traces, metrics, logs to single endpoint)
  - Data lifecycle is platform-owned (retention, downsampling in destination platform)
  - Single-hop export to collector (gateway exports to one endpoint, collector fans out)
- **Status**: Partially Implemented (OTLP exporter done, RustFS object storage deferred)
- **Archived Changes**: `2026-09-23-telemetry-export`

---

## 30. Transport Layer
- **Description**: Secure, high-performance transport with TLS termination, certificate management, and HTTP/3 (QUIC) support.
- **Key Features**:
  - HTTPS/TLS termination (TLS 1.2/1.3, SNI)
  - Automatic certificate management (Let's Encrypt ACME, HTTP-01/TLS-ALPN-01)
  - mTLS for provider connections (per-provider client certificates)
  - HTTP/3 (QUIC) support (0-RTT, configurable)
  - HTTP/2 support
  - Provider connection pooling (HTTP/2 multiplexing, configurable)
  - TLS for outbound webhook connections
  - Protocol negotiation (ALPN)
  - Connection limits (global and per-IP)
- **Status**: Unimplemented
- **Archived Changes**: None

---

## 31. Usage Telemetry
- **Description**: Opt-in anonymized usage reporting and per-feature usage tracking for on-premise enterprise deployments.
- **Key Features**:
  - Anonymized usage telemetry (enabled by default, PII-free)
  - Vendor endpoint sending (product intelligence)
  - Feature usage tracking (request/error counts, adoption rate)
  - Storage options (vendor endpoint, local file, PostgreSQL, ClickHouse, RustFS/S3, OTLP)
  - Weekly/monthly aggregation
  - Model usage tracking
  - Retention configuration
- **Status**: Partially Implemented (anonymized telemetry done, local file storage and advanced backends not implemented)
- **Archived Changes**: None

---

## 32. User Management
- **Description**: Manage the full user lifecycle — creation, invitation, authentication, role assignment, and SSO migration.
- **Key Features**:
  - First admin bootstrap (CLI command: tributary bootstrap)
  - User CRUD API (POST/GET/PATCH/DELETE /v1/users)
  - User invitation flow (POST /v1/invitations, accept with token)
  - Password-based login (POST /v1/auth/login)
  - Session token validation (JWT or opaque token)
  - SSO migration merge (email-match, preserve role/team, disable password auth)
- **Status**: Implemented
- **Archived Changes**: `2026-09-23-user-management`

---

## 33. Web UI
- **Description**: Web-based interface for managing the AI gateway, built in incremental layers.
- **Key Features**:
  - Layered architecture (6 layers):
    1. Playground UI (chat, local users, API key management) — In progress
    2. Provider Management UI (add/edit/remove providers) — Planned
    3. Usage Dashboard (real-time usage cards, time-series charts) — Planned
    4. Value & Optimization Dashboard (cost optimization, cache/failover metrics) — Planned
    5. SSO & Teams (SSO/OIDC, group-to-team mapping, RBAC) — Planned
    6. Governance UI (PII detection, policy management, audit logs) — Planned
- **Status**: Partially Implemented (Layer 1 in progress)
- **Archived Changes**: None

---

## 34. Plugin System (Duplicate check)
Already covered as #23 above.

---

# Summary by Implementation Status

## Implemented (with archived changes)
1. **API Key Management** — `2026-09-23-api-key-management`
2. **Cache Instances Wiring** — `2026-09-26-cache-instances-wiring`
3. **Configuration** — `2026-09-26-config-hot-reload`
4. **Cost Metering** — `2026-09-23-usage-cost-headers`
5. **Event API** — `2026-09-23-event-api`
6. **HTTP API** — `2026-09-23-openapi-spec`
7. **Local Observability Stack** — `2026-09-25-local-observability-stack`
8. **MCP API** — `2026-09-27-mcp-api-client-specs`
9. **MCP Client** — `2026-09-27-mcp-api-client-specs`
10. **MCP Gateway** — `2026-09-27-mcp-gateway`
11. **Persistence Layer** — `2026-09-20-persistence-layer`
12. **Playground UI** — `2026-09-20-playground-ui`
13. **Plugin System** — `2026-09-25-plugin-system`
14. **Rate Limiting** — `2026-09-20-rate-limit-per-key`
15. **User Management** — `2026-09-23-user-management`

## Implemented (without archived changes — core specs)
16. **Authentication** — Core auth middleware
17. **CLI** — Config validation and management
18. **Observability** — Structured logging, tracing, metrics
19. **Pluggable Cache** — CacheBackend trait and implementations
20. **Provider Abstraction** — Unified provider interface
21. **Request Routing** — Provider selection logic
22. **Response Caching** — Deduplication of chat requests

## Partially Implemented
23. **Terraform Provider** — 6 resources + 1 data source; governance/routing/PII/retention and cloud modules deferred
24. **Telemetry Storage** — OTLP exporter done; RustFS object storage and advanced backends deferred
25. **Usage Telemetry** — Core telemetry done; local file storage and advanced backends not implemented
26. **Web UI** — Layer 1 (Playground) in progress; Layers 2-6 planned

## Unimplemented (future work)
27. **A2A Gateway** — Agent-to-Agent protocol support
28. **Benchmarking** — Performance benchmarks (scripts and mock provider infrastructure)
29. **Enterprise Features** — SSO, virtual keys, RBAC, audit logging, compliance
30. **Feature Flags** — Configuration-driven feature flag management
31. **Governance** — Policy engine, PII detection, content filtering, routing policies
32. **kagent Integration** — Kubernetes agent runtime integration
33. **Transport Layer** — HTTPS/TLS, HTTP/3, mTLS, connection pooling
34. **Benchmarking** — Competitive comparison with LiteLLM (deferred to post-launch)
