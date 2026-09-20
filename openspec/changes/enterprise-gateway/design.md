# Design — Enterprise Gateway

## Context

The Rust AI Gateway targets enterprise adoption. Enterprise teams need SSO/SAML/OIDC for authentication, virtual keys with per-team budgets, RBAC, audit logging, and a web UI for management. The gateway also needs MCP (Model Context Protocol) and A2A (Agent-to-Agent) support for AI agent workflows, and integration with kagent.dev for Kubernetes-native deployment. The existing gateway handles API key auth, rate limiting, routing, and caching — enterprise features layer on top. Motivation: see proposal.md — Why.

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

1. **New crates for each feature domain.**
   - `gateway-enterprise`: SSO, RBAC, audit logging, virtual keys, compliance.
   - `gateway-web-ui`: React/Next.js dashboard (served as static assets by gateway-api).
   - `gateway-mcp`: MCP client/server, tool governance, gateway API.
   - `gateway-a2a`: A2A client/server, agent cards, governance, gateway API.
   - `gateway-kagent`: kagent CRDs, runtime integration, MCP/A2A bridge.
   Each crate is feature-gated; enterprise features are opt-in.

2. **SSO/OIDC/SAML via `openidconnect` and `saml2` crates.**
   OIDC: use `openidconnect` crate for token introspection/validation. SAML: use `saml2` crate for assertion validation. Both integrate into the existing `AuthValidator` middleware as a new auth mode (configurable: `api_key` | `oidc` | `saml`).

3. **Virtual keys stored in `StorageBackend` (SQLite/Postgres/MySQL).**
   Virtual keys are database records with metadata (team, budget, rate limits, expiration). The `AuthValidator` middleware checks virtual keys against the storage backend on each request. Budget enforcement happens in the cost meter layer.

4. **RBAC via middleware claiming roles from validated tokens.**
   After SSO/API key validation, RBAC middleware extracts roles and checks permissions against an in-memory role table. Roles: admin (full access), team-lead (manage team keys/budgets), member (use keys), viewer (read-only dashboards).

5. **Audit logging to storage backend, not stdout.**
   Audit logs are structured records (who, what, when, result) stored in the same database backend as virtual keys. Queryable via API endpoints. Avoids log aggregation complexity; operators export via standard SQL or the telemetry export pipeline.

6. **Web UI served as static assets from `gateway-api`.**
   The Next.js app is built to `static/` and served by `gateway-api` via `tower-http::services::ServeDir`. No separate deployment. SSO-protected via the same OIDC/SAML middleware.

7. **MCP gateway is a proxy layer, not a full MCP server.**
   `gateway-mcp` discovers tools from upstream MCP servers, applies governance (per virtual key/team), and proxies tool invocations. It does not implement MCP tool execution itself.

8. **A2A gateway is a proxy layer, not a full A2A server.**
   `gateway-a2a` discovers agents, applies governance, and proxies agent invocations. Agent cards are served at `.well-known/agent.json` by `gateway-api`.

9. **kagent integration via CRD types and runtime bridge.**
   `gateway-kagent` defines CRD types (`Agent`, `AgentTool`, `AgentPolicy`) and integrates with kagent's Agent Substrate runtime. It bridges MCP/A2A through the gateway's existing proxy layers.

## Risks / Trade-offs

- [SSO adds latency to auth path] → OIDC token validation is ~50-100ms on first call, cached by the SDK. Acceptable for API auth; not in the hot path.
- [Database dependency for virtual keys/audit logs] → SQLite for development/small deployments; PostgreSQL/MySQL for production. The existing `StorageBackend` abstraction handles this.
- [Web UI as static assets increases binary size] → ~2-5MB compressed; acceptable for a single-binary deployment.
- [MCP/A2A governance complexity] → Start with simple per-key allow/deny lists; iterate based on real usage.
- [kagent CRDs add Kubernetes dependency] → Feature-gated; only compiled when `kagent` feature is enabled.

## Migration Plan

1. Add new crates with feature flags: `enterprise`, `web-ui`, `mcp`, `a2a`, `kagent`.
2. Implement enterprise features in `gateway-enterprise` (SSO, RBAC, audit, virtual keys).
3. Implement MCP/A2A proxy layers in their respective crates.
4. Build web UI and serve from `gateway-api`.
5. Add kagent CRD types and runtime integration.
6. Rollback: disable feature flags; gateway operates without enterprise features.

## Open Questions

- Should virtual keys support expiration and auto-rotation? (Deferred; additive without schema change.)
- Should the web UI be a separate binary or embedded? (Current decision: embedded; revisit if binary size becomes an issue.)
- kagent CRD schema versioning — how to handle breaking CRD changes? (Defer to kagent project conventions.)
