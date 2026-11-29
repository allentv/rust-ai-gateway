# Design — Enterprise Gateway

## Context

The Tributary Gateway targets enterprise adoption. Enterprise teams need SSO/SAML/OIDC for authentication, virtual keys with per-team budgets, RBAC, audit logging, and a web UI for management. The gateway also needs MCP (Model Context Protocol) and A2A (Agent-to-Agent) support for AI agent workflows, and integration with kagent.dev for Kubernetes-native deployment. The existing gateway handles API key auth, rate limiting, routing, and caching — enterprise features layer on top. Motivation: see proposal.md — Why.

## Goals / Non-Goals

**Goals**
- SSO/OIDC/SAML authentication for API requests (Okta, Azure AD, Keycloak, Google Workspace).
- Virtual keys with per-team budgets and rate limits.
- RBAC with roles: admin, team-lead, member, viewer.
- Audit logging with request/response metadata.
- Provider and team management API endpoints.
- SSO-protected web UI with real-time dashboards, key/team/audit management.
- MCP client/server support with tool governance per virtual key and team.
- A2A client/server support with agent cards and governance.
- kagent integration for Kubernetes-native agent deployment.

**Non-Goals**
- SOC 2 / HIPAA compliance tooling (infrastructure concern, not gateway code).
- Multi-region or geo-distributed gateway routing.
- Custom UI theming beyond dark/light mode.
- Self-hosted MCP/A2A server implementations (gateway is a proxy/governance layer).

## Decisions

1. **Modules in existing crates by default; one new crate only where dependency weight justifies the boundary.**
   - SSO, RBAC, audit logging, virtual keys → feature-gated modules in `gateway-core` + handlers in `gateway-api` (the pattern the shipped MCP work followed: `gateway-core/src/mcp/` + `gateway-api/src/handlers/mcp.rs`, no `gateway-mcp` crate).
   - Web UI → extend the embedded Preact+Vite app in `gateway-api/src/ui` (replaces the original Next.js plan; see decision 6).
   - A2A → `gateway-core/src/a2a/` (governance module already exists) + handlers in `gateway-api`.
   - `gateway-kagent` → the one separate crate: heavy k8s CRD/runtime dependencies stay quarantined from the proxy build; feature-gated and opt-in.
   Splitting the other domains into crates would add public-API-boundary tax and feature-flag combinatorics for no release benefit (distribution is binary-only), while pushing hot-path checks (budgets) across codegen boundaries.

2. **SSO/OIDC/SAML via `openidconnect` and `saml2` crates.**
   OIDC: use `openidconnect` crate for token introspection/validation. SAML: use `saml2` crate for assertion validation. Both integrate into the existing `AuthValidator` middleware as a new auth mode (configurable: `api_key` | `oidc` | `saml`).

3. **Virtual keys extend the shipped `KeyStore` (`gateway-core/src/key_store/`).**
   `api-key-management` already delivered hashed storage, CRUD, `/v1/keys` endpoints, and revocation. Virtual keys are `KeyStore` records extended with team, budget (cost/token/request), and expiration metadata; auth keeps hash-then-lookup, and budget enforcement happens in the cost meter layer. Per-key request rate limiting already ships (`AuthConfig.rate_limit`, archived `2026-09-20-rate-limit-per-key`); virtual keys add token-per-minute limits on top.

4. **RBAC builds on the roles shipped with `user-management`.**
   Roles (`admin`, `team-lead`, `member`, `viewer`) already live in `users.role` with JWT claims carrying them, and `require_admin` (`gateway-api/src/handlers/users.rs`) is the only enforcement today. The work is extending that pattern to a full route → role permission map covering `team-lead`/`member`/`viewer`, enforced as middleware after auth validation: admin (full access), team-lead (manage team keys/budgets), member (use keys), viewer (read-only dashboards).

5. **Audit logging extends `AuditLoggerPlugin` (`gateway-events`) from tracing-only to durable storage.**
   The plugin already captures request/response lifecycle events as structured logs. The work is persisting the same records — structured rows (who, what, when, result) — in the shared storage backend (SQLite dev / PostgreSQL prod via the persistence-layer abstraction; ClickHouse stays a spec-listed option for high-volume deployments), queryable via API endpoints with JSON/CSV export per the enterprise-features spec. Avoids log aggregation complexity; operators also export via standard SQL or the telemetry export pipeline.

6. **Web UI = the existing embedded Preact+Vite app in `gateway-api/src/ui`.**
   Built to `dist/` via pnpm and embedded with rust-embed; no separate deployment, no new UI framework. The original Next.js/`tower-http ServeDir` plan is dropped — the shipped playground UI (chat, keys, users) is the base this change extends: team/audit screens, virtual-key budget fields, SSO login. Generic UI (dashboard stubs, provider screens, dark mode, API explorer, UI tests) is tracked separately in the `playground-ui-enhancements` change. SSO-protected via the same OIDC/SAML middleware.

7. **MCP gateway — DELIVERED, kept for context.** Archived as `2026-09-27-mcp-gateway`: `gateway-core/src/mcp/` (client, registry, governance), `/v1/mcp/*` handlers, tool injection into LLM requests (`handlers/chat.rs`), `gateway.mcp.tool_calls` metric. Proxy layer as originally designed — implemented as modules, not the `gateway-mcp` crate. No remaining work in this change.

8. **A2A gateway is a proxy layer, not a full A2A server.**
   The A2A layer (`gateway-core/src/a2a/`) discovers agents, applies governance, and proxies agent invocations. Agent cards are served at `.well-known/agent.json` by `gateway-api`.

9. **kagent integration via CRD types and runtime bridge.**
   `gateway-kagent` defines CRD types (`Agent`, `AgentTool`, `AgentPolicy`) and integrates with kagent's Agent Substrate runtime. It bridges MCP/A2A through the gateway's existing proxy layers.

## Risks / Trade-offs

- [SSO adds latency to auth path] → OIDC token validation is ~50-100ms on first call, cached by the SDK. Acceptable for API auth; not in the hot path.
- [Database dependency for virtual keys/audit logs] → SQLite for development/small deployments; PostgreSQL/MySQL for production. The existing `StorageBackend` abstraction handles this.
- [Web UI as static assets increases binary size] → ~2-5MB compressed; acceptable for a single-binary deployment.
- [MCP/A2A governance complexity] → Start with simple per-key allow/deny lists; iterate based on real usage.
- [kagent CRDs add Kubernetes dependency] → Feature-gated; only compiled when `kagent` feature is enabled.

## Migration Plan

1. Add cargo feature flags: `enterprise` (SSO, RBAC, audit, virtual keys) and `a2a` on existing crates; `kagent` lives in the new `gateway-kagent` crate behind its own feature.
2. Implement enterprise features as `gateway-core` modules + `gateway-api` handlers on top of the shipped `KeyStore`, `AuditLoggerPlugin`, and roles.
3. ~~MCP proxy layer~~ — already delivered (`2026-09-27-mcp-gateway`); implement the A2A proxy layer in `gateway-core/src/a2a/`.
4. Extend the embedded Preact+Vite UI in `gateway-api/src/ui`.
5. Add kagent CRD types and runtime bridge in `gateway-kagent`.
6. Rollback: disable feature flags; gateway operates without enterprise features.

## Open Questions

- Should virtual keys support expiration and auto-rotation? (Deferred; additive without schema change.)
- kagent CRD schema versioning — how to handle breaking CRD changes? (Defer to kagent project conventions.)
