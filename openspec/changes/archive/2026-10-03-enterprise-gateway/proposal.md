## Why

The Tributary Gateway needs enterprise-grade features to compete with LiteLLM and other AI gateways in the enterprise market. Enterprise teams need SSO/SAML/OIDC integration, virtual keys with per-team budgets, RBAC, audit logging, and compliance support. The gateway also needs a web UI for managing providers, virtual keys, teams, and audit logs. Additionally, the gateway needs MCP (Model Context Protocol) and A2A (Agent-to-Agent) support for AI agents, and integration with kagent.dev for Kubernetes-native agent deployment.

## What Changes

### Enterprise Features (Spec: enterprise-features)
- Add SSO/OIDC/SAML integration for API authentication
- Add virtual keys with per-team budgets and rate limits
- Add RBAC with roles: admin, team-lead, member, viewer
- Add audit logging with request/response metadata (audit trails for compliance; SOC 2/HIPAA certification tooling is out of scope — see design.md Non-Goals)
- Add provider management (add, edit, remove providers via API)
- Add team management (create, edit, delete teams)
- Add monitoring and alerting (Prometheus, alerting)

### Web UI (Spec: web-ui)
- Add SSO-protected web UI dashboard
- Add real-time usage dashboards
- Add provider management UI
- Add virtual key management UI
- Add team management UI
- Add audit log viewer
- Add dark mode and responsive design
- Add API documentation with OpenAPI/Swagger

> Delivery split: dashboards, provider management screens, dark mode, and the API explorer are
> tracked in the `playground-ui-enhancements` change; this change owns the enterprise-dependent
> screens (SSO login, virtual key budgets, team management, audit viewer).

### A2A Gateway (Spec: a2a-gateway)
- Add A2A client support (agent discovery, agent invocation)
- Add A2A server support (agent registration, authentication)
- Add A2A agent cards (`.well-known/agent.json`)
- Add A2A governance per virtual key and team
- Add A2A gateway API endpoints
- Add A2A integration with MCP
- Add A2A observability (logging, metrics, tracing)

### kagent Integration (Spec: kagent-integration)
- Add kagent CRD support (Agent, AgentTool, AgentPolicy)
- Add kagent runtime integration
- Add kagent MCP integration
- Add kagent A2A integration
- Add kagent observability integration
- Add kagent GitOps integration
- Add kagent security integration

## Capabilities

The capabilities this change implements are already specified in main (`openspec/specs/`); this change tracks their implementation, not new spec deltas:

- `enterprise-features` (main spec exists): SSO/SAML/OIDC, virtual keys, RBAC, audit logging, compliance
- `web-ui` (main spec exists): SSO-protected web UI dashboard with real-time usage
- `mcp-gateway`: ALREADY IMPLEMENTED via archived change `2026-09-27-mcp-gateway` — no work remains in this change
- `a2a-gateway` (main spec exists): Native A2A support for agent discovery and communication
- `kagent-integration` (main spec exists): Integration with kagent.dev for Kubernetes-native agent deployment

### Modified Capabilities

- `authentication`: Add SSO/OIDC/SAML integration
- `provider-abstraction`: Add provider management API
- `cost-metering`: Add cost tracking per virtual key and team
- `rate-limiting`: Add rate limiting per virtual key

## Impact

### Crate Layout
No new crates except `gateway-kagent`. Feature-gated modules inside existing crates follow the established pattern (the MCP work shipped this way):

- Enterprise features (SSO, RBAC, audit logging, virtual keys) → modules in `gateway-core`, handlers in `gateway-api`
- Web UI → extend the embedded Preact+Vite app in `gateway-api/src/ui`
- A2A gateway → modules in `gateway-core` (`src/a2a/` exists), handlers in `gateway-api`
- `gateway-kagent` (new): the one case where a separate crate earns its keep — heavy k8s dependency isolation, pure integration glue, far from the hot path

### Modified Crates
- `gateway-core`: Add enterprise features (SSO, virtual keys, RBAC, audit logging)
- `gateway-api`: Add enterprise API endpoints (providers, teams, virtual keys, audit logs)
- `gateway-config`: Add enterprise configuration (SSO, RBAC, audit logging)

### Infrastructure
- PostgreSQL or ClickHouse for audit logs
- Redis for session management and caching
- Kubernetes packaging: Helm chart + kind smoke test owned by the separate `k8s-helm-chart` change, not this one

## Risks and Mitigations

### Risk: Complexity
- Mitigation: Start with minimal viable features, iterate based on user feedback.

### Risk: Performance
- Mitigation: Use Rust's async capabilities and optimize for high throughput.

### Risk: Security
- Mitigation: Follow security best practices, use proven libraries, and conduct security audits.

### Risk: Compatibility
- Mitigation: Ensure compatibility with existing providers and configurations.

## Timeline

### Phase 1: Enterprise Features (4 weeks)
- SSO/OIDC/SAML integration
- Virtual keys with per-team budgets
- RBAC with roles
- Audit logging
- Provider management API

### Phase 2: Web UI (4 weeks)
- SSO-protected web UI
- Real-time usage dashboards
- Provider management UI
- Virtual key management UI
- Team management UI
- Audit log viewer

### Phase 3: MCP Gateway — DELIVERED
Already implemented and archived as `2026-09-27-mcp-gateway`; no remaining work.

### Phase 4: A2A Gateway (4 weeks)
- A2A client and server support
- A2A agent cards
- A2A governance per virtual key and team
- A2A gateway API endpoints
- A2A integration with MCP

### Phase 5: kagent Integration (4 weeks)
- kagent CRD support
- kagent runtime integration
- kagent MCP and A2A integration
- kagent GitOps and security integration

Total: 16 weeks (4 months) — Phase 3 (MCP) already delivered