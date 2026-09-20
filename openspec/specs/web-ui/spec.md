# Web UI

## Purpose

Provide a web-based interface for managing the AI gateway. The UI is built in incremental layers, each a standalone deliverable that works independently.

## Layered Architecture

| Layer | Capability | Status | Description |
|---|---|---|---|
| 1 | `playground-ui` | **In progress** | Chat playground, local user accounts, API key management |
| 2 | `provider-management-ui` | Planned | Add/edit/remove providers via UI |
| 3 | `usage-dashboard` | Planned | Real-time usage cards, time-series charts, filters |
| 4 | `value-dashboard` | Planned | Cost optimization, cache/failover/rate-limit metrics |
| 5 | `sso-and-teams` | Planned | SSO/OIDC, group-to-team mapping, RBAC (replaces Layer 1 auth) |
| 6 | `governance-ui` | Planned | PII detection, policy management, audit logs |

Each layer adds UI on top of existing APIs. Layers 2–4 are pure additions. Layer 5 replaces Layer 1's simple auth with SSO. Layer 6 is enterprise.

## Layer 1: Playground UI (In Progress)

See `openspec/changes/playground-ui/` for the active change.

### Requirements

#### Requirement: Embedded web playground
- The gateway MUST serve a chat playground as static files at `/ui`.
- The UI MUST be embedded in the gateway binary (no external file dependency).
- The `/ui` route MUST NOT require API key authentication.

#### Requirement: Chat interface
- The playground MUST provide a chat input, model selector (from `/v1/models`), and streaming response area.
- Requests MUST be sent to `POST /v1/chat/completions` with `stream: true`.
- Usage headers (`x-tributary-usage-*`, `x-tributary-cost-micros`) MUST be displayed after completion.

#### Requirement: Local user accounts
- The gateway MUST support simple local users (username, email, bcrypt password) stored in SQLite.
- A default admin user (`admin`/`changeme`) MUST be created on first startup.
- Login endpoint: `POST /v1/auth/login` returns a session token (JWT, 24h expiry).
- The playground MUST redirect to `/ui/login` if no valid session exists.

#### Requirement: API key management
- API keys MUST be stored in SQLite alongside config-file keys.
- CRUD endpoints: `POST /v1/keys`, `GET /v1/keys`, `DELETE /v1/keys/:id`.
- The full key is shown once at creation; only prefix stored thereafter.
- The playground MUST include a key management panel (list, create, revoke).

---

## Layer 2: Provider Management UI (Planned)

### Requirements

#### Requirement: Provider management interface
- The web UI MUST provide a provider management page for adding, editing, and removing providers.
- The UI MUST support: provider name, API key (sensitive), base URL, model list, rate limits.
- The UI MUST validate configurations before applying.
- Provider changes MUST be persisted to the gateway config and applied without restart (hot-reload).

#### Scenario: Add provider via UI
- **WHEN** a user adds a new provider with valid configuration
- **THEN** the provider is added and available for routing immediately

#### Scenario: Edit provider via UI
- **WHEN** a user edits a provider's configuration
- **THEN** the changes are applied and existing connections are not disrupted

#### Scenario: Remove provider via UI
- **WHEN** a user removes a provider
- **THEN** the provider is removed and routing falls back to the default provider

---

## Layer 3: Usage Dashboard (Planned)

### Requirements

#### Requirement: Real-time usage dashboard
- The web UI MUST display a usage dashboard as the default landing page after login.
- Summary cards: Active Users/API Keys, Total Requests, Total Tokens, Estimated Cost, Overall Budget (with progress bar).
- Time-series charts: requests per provider/model, token usage, estimated cost, latency (p50/p95/p99), error rate.
- Budget Risk section with risk levels: On Track (<70%), Approaching (70–90%), At Risk (>90%), Exceeded (100%).

#### Requirement: Time-range and filtering
- Preset ranges: Last Hour, Last 24 Hours, Last 7 Days, Last 30 Days, Last 90 Days, Last Year, Custom Range.
- Default: Last 24 Hours.
- Filters: provider, model, team, API key.
- Auto-refresh: configurable intervals (5s, 15s, 30s, 60s, Off; default 5s).

#### Requirement: Historical data and export
- Full-resolution data within 90 days; down-sampled hourly aggregates beyond 90 days (up to 1 year).
- Export current view as CSV or JSON.

---

## Layer 4: Value & Optimization Dashboard (Planned)

### Requirements

#### Requirement: Value dashboard
- Summary cards: Total Cost Avoided, Gateway ROI, Cache Hit Rate, Failover Events, Rate Limit Interventions.
- Charts: cache performance, routing optimization, failover activity, rate limit activity, provider reliability.

#### Requirement: Cost allocation
- Cost breakdown by team (pie/bar chart) and by API key (sortable table).
- Cost trend per team over time.

#### Requirement: Provider spend analysis
- Spend per provider as percentage of total, with model-level breakdown.
- Cost per request per provider for efficiency comparison.

#### Requirement: Governance summary
- Policy violations blocked, PII detections, content policy blocks, anomalous usage alerts, audit log coverage.
- Data sourced from the `governance` spec.

---

## Layer 5: SSO & Teams (Planned)

### Requirements

#### Requirement: SSO/OIDC integration
- The web UI MUST support SSO via OIDC and SAML 2.0.
- Supported providers: Okta, Azure AD, Keycloak, Google Workspace.
- Configurable via environment variables or configuration files.

#### Requirement: SSO user profile
- Display name, email, department, job title, user ID from OIDC claims.
- Profile accessible from top navigation, read-only.

#### Requirement: SSO group membership
- Display SSO groups, team assignments, and roles per team.
- Group-to-team mapping visible in the UI.

#### Requirement: User list with SSO attributes
- Admin view: user ID, name, email, department, groups, teams, roles.
- Filter by group, team, role; search by name or email.

#### Requirement: Team management with SSO groups
- Map SSO groups to gateway teams.
- Assign roles to SSO groups (team-lead, member, viewer).
- Sync users on next login after mapping changes.

#### Requirement: RBAC
- Roles: admin, team-lead, member, viewer.
- Admin: full access. Team-lead: manage team keys/members. Member: use keys. Viewer: read-only dashboards.

---

## Layer 6: Governance UI (Planned)

### Requirements

#### Requirement: PII detection configuration
- UI to enable/disable PII detection, select categories (email, phone, SSN, credit card, IP address), set default action (redact/log/block), configure scope and exclusions.

#### Requirement: Policy management
- Create, edit, delete governance policies with rules (type-specific fields), actions (allow/deny/log/transform), priorities.

#### Requirement: Audit log viewer
- Browse audit logs with filtering by user, team, key, action, time range.
- Export audit logs as CSV/JSON.

---

## Non-Goals

- Kubernetes operator integration (see kagent integration spec).
- Mobile-native UI.
- Real-time collaborative editing.
