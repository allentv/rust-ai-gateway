# Enterprise Gateway — Tasks

> **Working doc**: `implementation-notes.md` (same dir) — codebase research, wave plan, file-ownership map, and status log for Phase 1. Read it before implementing; update its Status Log as waves complete.

## Prerequisites

- [x] `user-management` change — DONE, archived as `2026-09-23-user-management` (user store, password auth, invitations, roles `admin`/`team-lead`/`member`/`viewer`, SSO merge hooks)
- [x] `api-key-management` change — DONE, archived as `2026-09-23-api-key-management` (`KeyStore` with hashed keys, `/v1/keys` CRUD, rate limits keyed by key ID)

## Phase 1: Enterprise Features

### SSO/OIDC/SAML Integration
- [x] Extend `SsoConfig` in gateway-config (`auth.rs` — exists with `enabled`/`issuer_url`/`client_id`) with scopes, client secret, IdP endpoints, and SAML metadata — landed with `group_mapping`/`attribute_mapping`/`group_permissions` config types + validation (see implementation-notes)
- [x] Implement OIDC token validation in gateway-core (no validation code exists today; no `openidconnect` dependency yet) — `SsoService::validate_bearer` (openidconnect discovery or explicit jwks_uri, JWKS cache, RS256 via jsonwebtoken, distinct SsoError variants); 14 offline tests with fixture-signed tokens
- [x] Add SAML assertion validation in gateway-core — saml-rs 0.5.0 raw ServiceProvider path: XML-DSig vs IdP certs required, Destination/Recipient/audience/conditions checks, ±60s drift; 11 offline tests (replay cache documented gap on raw path)
- [x] Add SSO middleware to gateway-api (login callback + bearer validation; `password_auth_disabled` flag already wired in `startup.rs`) — wave 3: `middleware/sso.rs::sso_bearer` + `handlers/sso.rs` (login/callback/SAML ACS) + auth.rs delegation; 17 tests
- [x] Add SSO group mapping: OIDC `groups` claim / SAML groups → teams + role, with default role, per enterprise-features spec — `apply_group_mapping` (highest-rank group wins, ties first-in-config, unmatched → default_role)
- [x] Add SSO attribute extraction and custom claim mapping (sub, email, name, groups, department, job_title) per spec — `build_identity`/`ClaimSource` per attribute_mapping (custom sso_claim → gateway_attribute into extra/attributes; absent claims never invented)
- [x] Add group-based access control (GBAC): group → provider/model permissions per spec — `gbac_check` (config-order scan, `*` wildcards, non-covering matched group denies, empty permissions deny-all for that group); 13 matrix tests
- [ ] Test OIDC integration with Keycloak — **DEFERRED 2026-10-03** at archive time (user decision): offline fixture-token coverage shipped; live Keycloak via docker is a follow-up outside this change
- [ ] Test SAML integration with Azure AD — **DEFERRED 2026-10-03** at archive time (user decision): requires an Azure AD tenant; manual/live follow-up outside this change
- [x] Test group mapping, attribute extraction, and GBAC scenarios from the enterprise-features spec — 57 sso:: tests (mapping 12 incl. multi-group/default/precedence, attributes incl. custom claims, GBAC matrix, OIDC valid/invalid, SAML parse/conditions/signature with fixture key)

### Virtual Keys with Per-Team Budgets
- [x] Add virtual key configuration to gateway-config schema (budgets, limits, team assignment) — `VirtualKeyConfig`/`BudgetLimits`; per-key team/budget metadata lands with the KeyStore extension below
- [x] Extend `KeyStore` (`gateway-core/src/key_store/`) with team, budget (cost/token/request), and expiration metadata — `KeyMetadata`/`ValidatedKeyInfo` + `create_key_with_options`/`update_key_metadata`/`validate_key_info` (fail-closed on revoked/expired/corrupt); budget+TPM tracking in `key_store/budget.rs` (`KeyUsageTracker`, `BudgetError`)
- [x] Add virtual key API endpoints to gateway-api (build on the existing `/v1/keys` handlers) — wave 3: create/list/get + PUT /v1/keys/:id with team/budget/expires_at/tokens_per_minute; defaults from `config.virtual_keys`
- [x] Implement budget enforcement in the cost meter layer (exceed → 429) — wave 3: enforced in `middleware/rate_limit.rs` (pre-handler `key_usage.check` → 429 + Retry-After; `budget_exceeded`/`rate_limit_exceeded` body types); usage recorded post-response from cost-meter data
- [x] Add token-per-minute limits per virtual key (request-per-minute per key already ships — `AuthConfig.rate_limit`, archived `2026-09-20-rate-limit-per-key`) — `KeyUsageTracker` 60s token windows + `KeyRateLimiter::check_key_limits` (RPM→TPM→budget order); HTTP 429 wiring in wave 3
- [x] Test virtual key budget enforcement — wave 3: 7 keys.rs tests + 4 rate_limit.rs tests (TPM 429, budget 429, defaults, tracker seed/clear, stream passthrough)

### RBAC with Roles
- [x] Define a route → role permission map (admin, team-lead, member, viewer) covering all management endpoints — `gateway-core/src/rbac/` (`required_role`/`authorize`/`can_manage_key`, fail-closed for unknown routes; ranks admin=3/team-lead=2/member=1/viewer=0)
- [x] Implement role enforcement middleware in gateway-api extending the existing `require_admin` pattern (`handlers/users.rs`) to cover `team-lead`/`member`/`viewer` — wave 3: `middleware/rbac.rs` (Claims→authorize; 403 forbidden; pass-through without Claims), wired between auth and rate_limit; 8 tests
- [x] Add role assignment API endpoints to gateway-api (roles on users/teams) — wave 3: PATCH /v1/users/:id/role (admin, validates via `rbac::Role`); 4 tests
- [x] Test RBAC with admin, team-lead, member, viewer roles (positive paths + 403s) — wave 3: 12 tests across rbac middleware + role endpoint

### Audit Logging
- [x] Add audit log configuration to gateway-config schema (retention, sink) — `AuditLogConfig` + `AuditSink` enum
- [x] Extend `AuditLoggerPlugin` (`gateway-events` — currently tracing-only) to emit structured audit records — `AuditRecord` + `AuditSink` trait + bounded buffer + `set_sink`/`recent` (92 tests in gateway-events)
- [x] Persist audit records to the storage backend (SQLite/PostgreSQL via persistence-layer; ClickHouse remains a spec-listed option) — `AuditStore`/`AuditLog`/`AuditFilter` + `logs_to_json`/`logs_to_csv`; audit_logs DDL on all 3 backends (PG/MySQL stub gap closed for this table); SSO user columns migration; storage:: 25 tests
- [x] Add audit log API endpoints to gateway-api (query, filter, JSON/CSV export per spec) — wave 3: GET /v1/audit + GET /v1/audit/export; `StorageAuditSink` wired to `AuditLoggerPlugin::set_sink` at startup; 10 tests
- [x] Test audit logging with request/response metadata (request ID, user, key, provider, model, tokens, cost, latency, status) — wave 3: sink roundtrip + filter/export tests; end-to-end event→sink covered by gateway-events plugin tests + dispatch pump

### Monitoring and Alerting
- [x] Add anomaly alerting (cost spikes, high error rates) via a configured channel per the enterprise-features spec (Prometheus metrics already ship) — `AlertingEngine` + webhook/log channels (wave 2); wave 3 wiring: cost_meter `observe` samples + periodic `dispatch` task in startup
- [x] Test alerting on configured anomaly thresholds — wave-2 engine tests (error-rate boundary, cost-spike halving, min_requests gate, live TcpListener webhook 200/500)

### Provider Management API
- [x] Add provider management API endpoints to gateway-api — wave 3: GET/POST /v1/providers, GET/PUT/DELETE /v1/providers/:name (registry CRUD → router swap → readiness targets sync; ProviderAdded/Removed events; secrets redacted); 13 tests
- [x] Implement provider CRUD operations in gateway-core — `ProviderRegistry` (validate/add/update/remove + tombstones, secret-redacted summaries) + `Router::rebuild_with_dynamic` (dynamic overrides static, removals applied); `router::` 35 tests
- [x] Test provider management API — wave 3: 11 handler tests (CRUD matrix, 409/400/404, event assertions)

## Phase 2: Web UI

> Generic UI work — dashboards, provider management screens, dark mode, API explorer, and UI tests —
> is tracked in the `playground-ui-enhancements` change. This phase covers only UI that depends on
> Phase 1 enterprise backends (SSO, virtual keys, teams, audit logs).

### SSO-Protected Web UI (extend embedded Preact+Vite app)
- [ ] Wire web UI login to SSO/OIDC once Phase 1 SSO middleware ships (current login is password-only: `ui/src/auth.ts` + `POST /v1/auth/login`)
- [ ] Harden session handling in web UI (localStorage token today; revisit per security review)
- [ ] Test SSO login flow in web UI

### Virtual Key Management UI
- [ ] Extend `ui/src/keys.tsx` (create/revoke/list already work) with budget and team fields
- [ ] Test virtual key budget editing

### Team Management UI
- [ ] Create team management UI component (depends on Phase 1 team API)
- [ ] Test team management UI

### Audit Log Viewer
- [ ] Create audit log viewer UI component (depends on Phase 1 audit API)
- [ ] Add filtering, search, pagination, and sorting
- [ ] Add export functionality (JSON, CSV)
- [ ] Test audit log viewer

## Phase 3: MCP Gateway — DELIVERED

> Implemented by archived change `2026-09-27-mcp-gateway`; tasks ticked to reflect shipped work.
> Evidence: `gateway-core/src/mcp/` (client, registry, governance, types), `gateway-api/src/handlers/mcp.rs`,
> `/v1/mcp/*` routes in `router.rs`, tool injection in `handlers/chat.rs`, `gateway.mcp.tool_calls` metric,
> `openspec/specs/mcp-gateway/spec.md` marked `Status: Implemented`.

### MCP Client Support
- [x] Add MCP client configuration to gateway-config schema
- [x] Implement MCP client in gateway-core
- [x] Add MCP tool discovery and invocation
- [x] Test MCP client with MCP servers

### MCP Server Support
- [x] Add MCP server configuration to gateway-config schema
- [x] Implement MCP server in gateway-core
- [x] Add MCP server registration and authentication
- [x] Test MCP server with MCP clients

### Tool Governance
- [x] Add tool governance configuration to gateway-config schema
- [x] Implement tool governance in gateway-core
- [x] Add tool governance API endpoints to gateway-api
- [x] Test tool governance per virtual key and team

### MCP Gateway API
- [x] Add MCP gateway API endpoints to gateway-api
- [x] Implement MCP gateway API handlers
- [x] Test MCP gateway API

### MCP Integration with LLM Routing
- [x] Add MCP tool definitions to LLM requests
- [x] Route MCP tool calls through gateway
- [x] Test MCP integration with LLM routing

### MCP Observability
- [x] Add MCP logging to gateway-core
- [x] Add MCP Prometheus metrics to gateway-core
- [x] Add MCP OpenTelemetry tracing to gateway-core
- [x] Test MCP observability

## Phase 4: A2A Gateway

> Starting point already exists: `gateway-core/src/a2a/governance.rs` (governance context carrying
> virtual key/team) and `A2aGovernanceOpaConfig` in `gateway-config/src/schema/governance.rs`.
> No client/server/agent-card code exists yet.

### A2A Client Support
- [ ] Add A2A client configuration to gateway-config schema
- [ ] Implement A2A client in gateway-core
- [ ] Add A2A agent discovery and invocation
- [ ] Test A2A client with A2A agents

### A2A Server Support
- [ ] Add A2A server configuration to gateway-config schema
- [ ] Implement A2A server in gateway-core
- [ ] Add A2A agent registration and authentication
- [ ] Test A2A server with A2A clients

### A2A Agent Cards
- [ ] Add A2A agent card support to gateway-core
- [ ] Expose agent cards at `.well-known/agent.json`
- [ ] Test A2A agent cards

### A2A Governance
- [ ] Add A2A governance configuration to gateway-config schema
- [ ] Implement A2A governance in gateway-core
- [ ] Add A2A governance API endpoints to gateway-api
- [ ] Test A2A governance per virtual key and team

### A2A Gateway API
- [ ] Add A2A gateway API endpoints to gateway-api
- [ ] Implement A2A gateway API handlers
- [ ] Test A2A gateway API

### A2A Integration with MCP
- [ ] Add A2A agent MCP tool support
- [ ] Route A2A agent tool calls through MCP gateway
- [ ] Test A2A integration with MCP

### A2A Observability
- [ ] Add A2A logging to gateway-core
- [ ] Add A2A Prometheus metrics to gateway-core
- [ ] Add A2A OpenTelemetry tracing to gateway-core
- [ ] Test A2A observability

## Phase 5: kagent Integration

### kagent CRD Support
- [ ] Add kagent CRD types (Agent, AgentTool, AgentPolicy)
- [ ] Implement kagent CRD validation
- [ ] Test kagent CRD support

### kagent Runtime Integration
- [ ] Integrate with kagent runtime
- [ ] Support kagent Agent Substrate runtime
- [ ] Support BYO framework integration
- [ ] Test kagent runtime integration

### kagent MCP Integration
- [ ] Integrate with kagent MCP tool servers
- [ ] Support kagent MCP gateway
- [ ] Test kagent MCP integration

### kagent A2A Integration
- [ ] Integrate with kagent A2A support
- [ ] Support kagent A2A agent discovery and invocation
- [ ] Test kagent A2A integration

### kagent Observability Integration
- [ ] Integrate with kagent OpenTelemetry and Prometheus
- [ ] Support kagent structured logging
- [ ] Test kagent observability integration

### kagent GitOps Integration
- [ ] Support kagent GitOps workflow
- [ ] Support kagent kubectl and Helm integration
- [ ] Test kagent GitOps integration

### kagent Security Integration
- [ ] Integrate with kagent RBAC and security hardening
- [ ] Support kagent sandbox and security isolation
- [ ] Test kagent security integration

## Verification

### Phase 1 Verification
- [x] Run `mise run check` to verify lint, format, and tests — green after wave 3 (898 nextest + doctests)
- [x] Run `cargo test --workspace` to verify all tests pass — 900 passed / 0 failed / 3 ignored (gateway-api 111, gateway-config 191, gateway-core 504, gateway-events 92, +2 doctests)
- [x] Run `cargo clippy --workspace -- -D warnings` to verify no warnings — clean (--all-targets)
- [x] Run `cargo fmt --check` to verify formatting — clean

### Phase 2 Verification
- [ ] Run `mise run check` to verify lint, format, and tests
- [ ] Run `cargo test --workspace` to verify all tests pass
- [ ] Run `cargo clippy --workspace -- -D warnings` to verify no warnings
- [ ] Run `cargo fmt --check` to verify formatting
- [ ] Test web UI with SSO integration

### Phase 3 Verification
- [ ] Run `mise run check` to verify lint, format, and tests
- [ ] Run `cargo test --workspace` to verify all tests pass
- [ ] Run `cargo clippy --workspace -- -D warnings` to verify no warnings
- [ ] Run `cargo fmt --check` to verify formatting
- [ ] Test MCP gateway with MCP clients
- [ ] Test MCP tool governance per virtual key and team

### Phase 4 Verification
- [ ] Run `mise run check` to verify lint, format, and tests
- [ ] Run `cargo test --workspace` to verify all tests pass
- [ ] Run `cargo clippy --workspace -- -D warnings` to verify no warnings
- [ ] Run `cargo fmt --check` to verify formatting
- [ ] Test A2A gateway with A2A agents
- [ ] Test A2A governance per virtual key and team

### Phase 5 Verification
- [ ] Run `mise run check` to verify lint, format, and tests
- [ ] Run `cargo test --workspace` to verify all tests pass
- [ ] Run `cargo clippy --workspace -- -D warnings` to verify no warnings
- [ ] Run `cargo fmt --check` to verify formatting
- [ ] Test kagent integration with kagent CRDs
- [ ] Test kagent runtime integration
- [ ] Test kagent MCP and A2A integration
- [ ] Test kagent GitOps and security integration