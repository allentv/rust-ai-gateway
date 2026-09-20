# Enterprise Gateway — Tasks

## Prerequisites

- [ ] `user-management` change should be implemented first (provides user store, SSO login, RBAC roles — enterprise-gateway extends with virtual keys, audit logging, provider management, web UI, MCP, A2A, kagent)
- [ ] `api-key-management` change should be implemented first (provides `KeyStore` — enterprise-gateway adds virtual key layer on top)

## Phase 1: Enterprise Features

### SSO/OIDC/SAML Integration
- [ ] Add OIDC configuration to gateway-config schema
- [ ] Implement OIDC token validation in gateway-core
- [ ] Add SAML assertion validation in gateway-core
- [ ] Add SSO middleware to gateway-api
- [ ] Test OIDC integration with Keycloak
- [ ] Test SAML integration with Azure AD

### Virtual Keys with Per-Team Budgets
- [ ] Add virtual key configuration to gateway-config schema
- [ ] Implement virtual key management in gateway-core
- [ ] Add virtual key API endpoints to gateway-api
- [ ] Implement budget enforcement in gateway-core
- [ ] Implement rate limiting per virtual key
- [ ] Test virtual key budget enforcement

### RBAC with Roles
- [ ] Add RBAC configuration to gateway-config schema
- [ ] Implement RBAC middleware in gateway-core
- [ ] Add RBAC API endpoints to gateway-api
- [ ] Test RBAC with admin, team-lead, member, viewer roles

### Audit Logging
- [ ] Add audit log configuration to gateway-config schema
- [ ] Implement audit logging in gateway-core
- [ ] Add audit log API endpoints to gateway-api
- [ ] Add audit log storage (PostgreSQL or ClickHouse)
- [ ] Test audit logging with request/response metadata

### Provider Management API
- [ ] Add provider management API endpoints to gateway-api
- [ ] Implement provider CRUD operations in gateway-core
- [ ] Test provider management API

## Phase 2: Web UI

### SSO-Protected Web UI
- [ ] Create React/Next.js web UI project
- [ ] Add SSO/OIDC authentication to web UI
- [ ] Add session management to web UI
- [ ] Test SSO integration with web UI

### Real-Time Usage Dashboards
- [ ] Create dashboard component with real-time data
- [ ] Add request count, token usage, cost, latency, error rate metrics
- [ ] Add auto-refresh to dashboard
- [ ] Test dashboard with real-time data

### Provider Management UI
- [ ] Create provider management UI component
- [ ] Add provider CRUD operations to UI
- [ ] Test provider management UI

### Virtual Key Management UI
- [ ] Create virtual key management UI component
- [ ] Add virtual key CRUD operations to UI
- [ ] Test virtual key management UI

### Team Management UI
- [ ] Create team management UI component
- [ ] Add team CRUD operations to UI
- [ ] Test team management UI

### Audit Log Viewer
- [ ] Create audit log viewer UI component
- [ ] Add filtering, search, pagination, and sorting
- [ ] Add export functionality (JSON, CSV)
- [ ] Test audit log viewer

### Dark Mode and Responsive Design
- [ ] Add dark mode to web UI
- [ ] Add responsive design to web UI
- [ ] Test dark mode and responsive design

### API Documentation
- [ ] Add OpenAPI/Swagger specification
- [ ] Add interactive API explorer (Swagger UI)
- [ ] Test API documentation

## Phase 3: MCP Gateway

### MCP Client Support
- [ ] Add MCP client configuration to gateway-config schema
- [ ] Implement MCP client in gateway-core
- [ ] Add MCP tool discovery and invocation
- [ ] Test MCP client with MCP servers

### MCP Server Support
- [ ] Add MCP server configuration to gateway-config schema
- [ ] Implement MCP server in gateway-core
- [ ] Add MCP server registration and authentication
- [ ] Test MCP server with MCP clients

### Tool Governance
- [ ] Add tool governance configuration to gateway-config schema
- [ ] Implement tool governance in gateway-core
- [ ] Add tool governance API endpoints to gateway-api
- [ ] Test tool governance per virtual key and team

### MCP Gateway API
- [ ] Add MCP gateway API endpoints to gateway-api
- [ ] Implement MCP gateway API handlers
- [ ] Test MCP gateway API

### MCP Integration with LLM Routing
- [ ] Add MCP tool definitions to LLM requests
- [ ] Route MCP tool calls through gateway
- [ ] Test MCP integration with LLM routing

### MCP Observability
- [ ] Add MCP logging to gateway-core
- [ ] Add MCP Prometheus metrics to gateway-core
- [ ] Add MCP OpenTelemetry tracing to gateway-core
- [ ] Test MCP observability

## Phase 4: A2A Gateway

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
- [ ] Run `mise run check` to verify lint, format, and tests
- [ ] Run `cargo test --workspace` to verify all tests pass
- [ ] Run `cargo clippy --workspace -- -D warnings` to verify no warnings
- [ ] Run `cargo fmt --check` to verify formatting

### Phase 2 Verification
- [ ] Run `mise run check` to verify lint, format, and tests
- [ ] Run `cargo test --workspace` to verify all tests pass
- [ ] Run `cargo clippy --workspace -- -D warnings` to verify no warnings
- [ ] Run `cargo fmt --check` to verify formatting
- [ ] Test web UI with SSO integration
- [ ] Test web UI with real-time usage dashboards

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