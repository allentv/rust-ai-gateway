# Web UI

## Purpose
Provide a web-based admin dashboard for managing the AI gateway, including provider management, virtual key management, team management, audit logs, and real-time usage dashboards, protected by SSO/OIDC.

## Requirements

### Requirement: SSO-Protected Web UI
- The web UI MUST be protected by SSO/OIDC authentication.
- The web UI MUST redirect unauthenticated users to the SSO login page.
- The web UI MUST support session management with configurable session timeouts.

#### Scenario: Unauthenticated access
- **WHEN** a user accesses the web UI without authentication
- **THEN** the web UI redirects to the SSO login page

#### Scenario: Authenticated access
- **WHEN** a user is authenticated via SSO
- **THEN** the web UI displays the dashboard

### Requirement: SSO User Profile Display
- The web UI MUST display the user's SSO profile information including:
  - Display name (from OIDC `name` claim)
  - Email (from OIDC `email` claim)
  - Department (if available)
  - Job title (if available)
  - User ID (from OIDC `sub` claim)
- The user profile MUST be accessible from a profile menu in the top navigation.
- The user profile MUST be read-only (no editing in UI).

#### Scenario: Display user profile
- **WHEN** a user accesses their profile
- **THEN** the web UI shows their name, email, department, job title, and user ID

#### Scenario: Profile menu accessible
- **WHEN** a user is authenticated
- **THEN** a profile menu is visible in the top navigation bar

### Requirement: SSO Group Membership Display
- The web UI MUST display the user's SSO group memberships.
- The user MUST see which groups they belong to (e.g., "Engineering", "Data-Science").
- The user MUST see which teams they are assigned to (based on group mapping).
- The user MUST see their role in each team.
- Group membership MUST be displayed in the user profile and/or team pages.

#### Scenario: Display group memberships
- **WHEN** a user accesses their profile or team page
- **THEN** the web UI shows their SSO group memberships and team assignments

#### Scenario: Group-to-team mapping visible
- **WHEN** a user belongs to SSO groups that map to gateway teams
- **THEN** the web UI shows both the SSO group and the corresponding gateway team

#### Scenario: Role in each team visible
- **WHEN** a user is in multiple teams
- **THEN** the web UI shows their role in each team (e.g., "Engineering (team-lead)", "Data-Science (member)")

### Requirement: User List with SSO Attributes
- The web UI MUST provide a user list view for admins.
- The user list MUST show: user ID, name, email, department, groups, teams, and roles.
- The user list MUST support filtering by group, team, and role.
- The user list MUST support searching by name or email.

#### Scenario: Admin views user list
- **WHEN** an admin accesses the user list
- **THEN** the web UI shows all users with their SSO attributes, groups, teams, and roles

#### Scenario: Filter users by group
- **WHEN** an admin filters users by group "Engineering"
- **THEN** the web UI shows only users in the "Engineering" group

#### Scenario: Search users by name
- **WHEN** an admin searches for "John"
- **THEN** the web UI shows users whose name contains "John"

### Requirement: Team Management with SSO Groups
- The web UI MUST show SSO groups alongside gateway teams.
- The web UI MUST allow admins to map SSO groups to gateway teams.
- The web UI MUST show which SSO groups are mapped to each team.
- The web UI MUST allow admins to assign roles to SSO groups.

#### Scenario: Map SSO group to team via UI
- **WHEN** an admin maps SSO group "Engineering" to gateway team "engineering"
- **THEN** the web UI stores the mapping and syncs users on next login

#### Scenario: View group-to-team mapping
- **WHEN** an admin views the team management page
- **THEN** the web UI shows which SSO groups are mapped to each team

#### Scenario: Assign role to SSO group via UI
- **WHEN** an admin assigns "team-lead" role to SSO group "Engineering"
- **THEN** all users in "Engineering" get "team-lead" role in the mapped team

### Requirement: Dashboard with Real-Time Usage
- The web UI MUST display a real-time usage dashboard as the default landing page after login.
- The dashboard MUST present the following top-level summary cards:
  - **Active Users / API Keys** — total distinct users and API keys that made at least one request in the selected time range.
  - **Total Requests** — count of all requests in the selected time range.
  - **Total Tokens** — sum of input and output tokens consumed in the selected time range.
  - **Estimated Cost** — total estimated cost across all providers in the selected time range.
  - **Overall Budget** — configured budget ceiling for the gateway (or per-team/per-key when filtered), with a progress bar showing current spend as a percentage of budget.
- The dashboard MUST display the following detailed metric charts (time-series, stacked or grouped):
  - Requests per provider and model over time.
  - Token usage (input vs output) per provider and model over time.
  - Estimated cost per provider and model over time.
  - Latency (p50, p95, p99) per provider and model over time.
  - Error rate per provider and model over time.
- The dashboard MUST display a **Budget Risk** section:
  - For each API key and team with a configured budget limit, the dashboard MUST show current spend, budget limit, and projected spend by end of budget period.
  - The dashboard MUST highlight any API key or team where projected spend exceeds the budget limit.
  - Risk levels: **On Track** (< 70%), **Approaching** (70–90%), **At Risk** (> 90%), **Exceeded** (100%).
- The dashboard MUST support time-range selection:
  - Preset ranges: Last Hour, Last 24 Hours, Last 7 Days, Last 30 Days, Last 90 Days, Last Year, Custom Range.
  - Default time range is Last 24 Hours.
- The dashboard MUST support filtering by provider, model, team, and API key.
- The dashboard MUST support auto-refresh at configurable intervals (default: 5 seconds, options: 5s, 15s, 30s, 60s, Off).
- The dashboard MUST retain and display historical data for up to one year.
- Historical data older than 90 days MAY be down-sampled (hourly aggregates) to preserve performance.
- The dashboard MUST support exporting the current view (filtered data, date range) as CSV or JSON.

#### Scenario: Dashboard display
- **WHEN** a user accesses the dashboard
- **THEN** the web UI displays summary cards, metric charts, and budget risk indicators for the default time range (Last 24 Hours)

#### Scenario: Time range selection
- **WHEN** a user selects "Last 7 Days" from the time range picker
- **THEN** all summary cards and charts update to reflect the last 7 days of data

#### Scenario: Custom date range
- **WHEN** a user sets a custom date range (e.g., 2026-03-01 to 2026-03-15)
- **THEN** all summary cards and charts update to reflect data within that range

#### Scenario: Filter by provider
- **WHEN** a user filters the dashboard by provider "OpenAI"
- **THEN** all summary cards and charts show only data for the OpenAI provider

#### Scenario: Filter by team
- **WHEN** a user filters the dashboard by team "engineering"
- **THEN** all summary cards and charts show only data for API keys assigned to the "engineering" team

#### Scenario: Filter by API key
- **WHEN** a user filters the dashboard by a specific API key
- **THEN** all summary cards and charts show only data for that API key

#### Scenario: Budget risk — on track
- **WHEN** a team's current spend is 50% of its budget limit
- **THEN** the budget risk indicator shows "On Track" with a green status

#### Scenario: Budget risk — approaching
- **WHEN** a team's current spend is 80% of its budget limit
- **THEN** the budget risk indicator shows "Approaching" with a yellow status

#### Scenario: Budget risk — at risk
- **WHEN** a team's current spend is 95% of its budget limit
- **THEN** the budget risk indicator shows "At Risk" with an orange status

#### Scenario: Budget risk — exceeded
- **WHEN** an API key's current spend exceeds its budget limit
- **THEN** the budget risk indicator shows "Exceeded" with a red status and the key is flagged

#### Scenario: Dashboard auto-refresh
- **WHEN** the dashboard is displayed with auto-refresh enabled
- **THEN** the web UI refreshes all metrics at the configured interval (default: 5 seconds)

#### Scenario: Disable auto-refresh
- **WHEN** a user sets auto-refresh to "Off"
- **THEN** the dashboard stops refreshing until manually re-enabled

#### Scenario: Historical data — within 90 days
- **WHEN** a user selects a time range within the last 90 days
- **THEN** the dashboard displays full-resolution data (per-minute granularity)

#### Scenario: Historical data — beyond 90 days
- **WHEN** a user selects a time range beyond 90 days (up to 1 year)
- **THEN** the dashboard displays down-sampled hourly aggregates

#### Scenario: Export dashboard data
- **WHEN** a user clicks "Export" on the dashboard
- **THEN** the web UI downloads the currently filtered data as CSV or JSON, including summary cards and chart data

### Requirement: Value and Optimization Dashboard
- The web UI MUST provide a **Value & Optimization** dashboard section, accessible from the main dashboard via a tab or section toggle.
- The Value & Optimization dashboard MUST share the same time-range picker and filters as the Real-Time Usage dashboard.
- The Value & Optimization dashboard MUST present the following top-level summary cards:
  - **Total Cost Avoided** — estimated dollar savings from caching, routing optimizations, and rate limiting combined.
  - **Gateway ROI** — computed as `(total cost avoided - gateway operating cost) / gateway operating cost × 100`. Displayed as a percentage and a dollar figure.
  - **Cache Hit Rate** — percentage of requests served from cache, with cost avoided shown alongside.
  - **Failover Events** — number of times the gateway automatically failed over to an alternate provider.
  - **Rate Limit Interventions** — number of requests blocked or throttled by rate limiting, with estimated overage cost avoided.
- The Value & Optimization dashboard MUST display the following detailed metric charts (time-series):
  - **Cache Performance** — cache hit rate over time, with cost avoided per period.
  - **Routing Optimization** — requests routed to cheaper models, with cost savings per period.
  - **Failover Activity** — failover events over time, grouped by source provider and failover target provider.
  - **Rate Limit Activity** — blocked/throttled requests over time, grouped by team and API key.
  - **Provider Reliability** — uptime and error rate per provider, side-by-side comparison.
- The Value & Optimization dashboard MUST display a **Cost Allocation** section:
  - Cost breakdown by team (pie or bar chart).
  - Cost breakdown by API key (table with sort by spend).
  - Cost trend per team over time (line chart).
- The Value & Optimization dashboard MUST display a **Provider Spend Analysis** section:
  - Spend per provider as a percentage of total spend.
  - Spend per model within each provider.
  - Cost per request per provider (enables comparison of provider efficiency).
- The Value & Optimization dashboard MUST display a **Governance Summary** section (data sourced from the `governance` spec):
  - **Policy Violations Blocked** — number of requests denied by governance policies.
  - **PII Detections** — number of PII instances detected and redacted/logged by governance policies.
  - **Content Policy Blocks** — number of requests blocked by content pattern rules (e.g., prompt injection).
  - **Anomalous Usage Alerts** — number of usage spikes detected and flagged.
  - **Audit Log Coverage** — percentage of requests with a complete audit trail.
- The Value & Optimization dashboard MUST support exporting the current view as CSV or JSON.

#### Scenario: Value dashboard display
- **WHEN** a user navigates to the Value & Optimization section
- **THEN** the web UI displays summary cards for cost avoided, ROI, cache hit rate, failover events, and rate limit interventions

#### Scenario: Cache performance chart
- **WHEN** a user views the cache performance chart for the last 30 days
- **THEN** the web UI shows cache hit rate as a time-series with cost avoided overlaid

#### Scenario: Routing optimization chart
- **WHEN** a user views the routing optimization chart
- **THEN** the web UI shows requests routed to cheaper models and the dollar savings per period

#### Scenario: Failover activity chart
- **WHEN** a user views the failover activity chart
- **THEN** the web UI shows failover events over time, indicating which provider failed over to which alternate

#### Scenario: Rate limit activity chart
- **WHEN** a user views the rate limit activity chart
- **THEN** the web UI shows blocked and throttled requests over time, grouped by team or API key

#### Scenario: Provider reliability comparison
- **WHEN** a user views the provider reliability chart
- **THEN** the web UI shows uptime percentage and error rate for each configured provider, side by side

#### Scenario: Cost allocation by team
- **WHEN** a user views the cost allocation section
- **THEN** the web UI shows a breakdown of spend by team with a pie or bar chart

#### Scenario: Cost allocation by API key
- **WHEN** a user views the cost allocation by API key
- **THEN** the web UI shows a table of API keys sorted by spend, with team, request count, token count, and cost columns

#### Scenario: Provider spend analysis
- **WHEN** a user views the provider spend analysis
- **THEN** the web UI shows spend per provider as a percentage of total, with model-level breakdown

#### Scenario: Cost per request comparison
- **WHEN** a user views cost per request per provider
- **THEN** the web UI shows average cost per request for each provider, enabling efficiency comparison

#### Scenario: Governance summary
- **WHEN** a user views the governance summary section
- **THEN** the web UI shows policy violations blocked, anomalous usage alerts, and audit log coverage percentage

#### Scenario: Value dashboard export
- **WHEN** a user clicks "Export" on the Value & Optimization dashboard
- **THEN** the web UI downloads the currently filtered value metrics as CSV or JSON

### Requirement: Provider Management UI
- The web UI MUST provide a provider management interface for:
  - Adding new providers (with API key, base URL, model list, rate limits)
  - Editing existing providers
  - Removing providers
- The web UI MUST validate provider configurations before applying them.

#### Scenario: Add provider via UI
- **WHEN** a user adds a new provider via the web UI
- **THEN** the web UI validates the configuration and adds the provider

#### Scenario: Edit provider via UI
- **WHEN** a user edits a provider configuration via the web UI
- **THEN** the web UI validates the new configuration and updates the provider

#### Scenario: Remove provider via UI
- **WHEN** a user removes a provider via the web UI
- **THEN** the web UI removes the provider and updates routing rules

### Requirement: Virtual Key Management UI
- The web UI MUST provide a virtual key management interface for:
  - Creating new virtual keys (with budget limits, rate limits, team assignment)
  - Editing existing virtual keys
  - Revoking virtual keys
- The web UI MUST display usage statistics per virtual key.

#### Scenario: Create virtual key via UI
- **WHEN** a user creates a new virtual key via the web UI
- **THEN** the web UI creates the virtual key with the specified budget and rate limits

#### Scenario: Edit virtual key via UI
- **WHEN** a user edits a virtual key via the web UI
- **THEN** the web UI updates the virtual key with the new settings

#### Scenario: Revoke virtual key via UI
- **WHEN** a user revokes a virtual key via the web UI
- **THEN** the web UI revokes the virtual key

### Requirement: Team Management UI
- The web UI MUST provide a team management interface for:
  - Creating new teams
  - Editing existing teams
  - Deleting teams
  - Assigning members to teams
  - Assigning virtual keys to teams

#### Scenario: Create team via UI
- **WHEN** a user creates a new team via the web UI
- **THEN** the web UI creates the team with default roles

#### Scenario: Assign virtual key to team via UI
- **WHEN** a user assigns a virtual key to a team via the web UI
- **THEN** the web UI updates the team's budget and rate limits

### Requirement: Governance Management UI
- The web UI MUST provide a governance management interface (accessible to admin role only).
- The governance management UI MUST include the following sections:

#### Request Routing Decision Tree
- The web UI MUST display the routing decision tree as a visual, reorderable list of rules.
- The web UI MUST support adding, editing, and deleting routing rules via form fields (no YAML knowledge required).
- The web UI MUST support drag-and-drop rule reordering (position determines priority).
- The web UI MUST provide a form-based action type selector (allocate, cost_aware, compliance_route, pii_route, latency_route, canary, ab_split, enrich, enforce_budget, output_guard, deprecate) with type-specific fields.
- The web UI MUST provide a rule testing panel where admins enter a sample request (team, key metadata, body snippet, PII content) and see which rule matches, what action would be taken, and the projected cost/latency impact.
- The web UI MUST display a coverage report showing all teams and API keys, which rule matches each, and any unmatched entities.
- The web UI MUST display a traffic distribution chart showing the breakdown of routing actions across all rules.
- The web UI MUST display a cost impact estimate (projected savings from routing rules vs default model).
- The web UI MUST display routing decision logs with filtering by rule, action type, team, and time range.
- The web UI MUST support importing and exporting decision trees as YAML.

#### Policy Management
- The web UI MUST display all governance policies (deny, log, transform) with their status and priority.
- The web UI MUST support enabling/disabling individual policies via toggle.
- The web UI MUST support creating, editing, and deleting policies via form fields.
- The web UI MUST support dry-run mode toggle (global and per-policy).

#### Data Retention Configuration
- The web UI MUST display current data retention settings for all data categories.
- The web UI MUST allow admins to update retention periods and deletion strategies.

#### Compliance Reports
- The web UI MUST provide a compliance reporting page where admins can:
  - Select a framework (SOC 2, HIPAA, GDPR).
  - Select a date range.
  - Generate and download a report as PDF or JSON.

#### Scenario: Open governance management
- **WHEN** an admin navigates to the Governance section
- **THEN** the web UI displays the routing decision tree, policy list, data retention settings, and compliance reporting tabs

#### Scenario: Edit routing rule via UI
- **WHEN** an admin edits a routing rule in the decision tree builder
- **THEN** the web UI updates the rule and applies it immediately (no restart)

#### Scenario: Test routing rule
- **WHEN** an admin enters a sample request in the rule testing panel
- **THEN** the web UI shows which rule matches, what action would be taken, and the projected cost/latency impact

#### Scenario: View coverage report
- **WHEN** an admin views the coverage report
- **THEN** the web UI shows all teams and keys with their matching rule or "unmatched" status, plus traffic distribution across action types

#### Scenario: Generate compliance report
- **WHEN** an admin selects SOC 2 and a date range, then clicks "Generate"
- **THEN** the web UI generates and downloads a PDF compliance report

### Requirement: Audit Log Viewer
- The web UI MUST provide an audit log viewer for:
  - Viewing audit logs with filtering and search
  - Exporting audit logs in JSON and CSV formats
- The audit log viewer MUST support pagination and sorting.

#### Scenario: View audit logs
- **WHEN** a user accesses the audit log viewer
- **THEN** the web UI displays audit logs with filtering and search

#### Scenario: Export audit logs
- **WHEN** a user exports audit logs
- **THEN** the web UI downloads audit logs in JSON or CSV format

### Requirement: Dark Mode and Responsive Design
- The web UI MUST support dark mode and light mode.
- The web UI MUST be responsive and work on desktop, tablet, and mobile devices.
- The web UI MUST use a consistent design system (e.g., Tailwind CSS, shadcn/ui).

#### Scenario: Dark mode
- **WHEN** a user enables dark mode
- **THEN** the web UI displays in dark mode

#### Scenario: Responsive design
- **WHEN** a user accesses the web UI on a mobile device
- **THEN** the web UI displays in a responsive layout

### Requirement: API Documentation
- The web UI MUST provide an API documentation page with:
  - OpenAPI/Swagger specification
  - Interactive API explorer (e.g., Swagger UI)
  - API key management

#### Scenario: API documentation
- **WHEN** a user accesses the API documentation page
- **THEN** the web UI displays the OpenAPI specification and interactive API explorer

## Non-Goals
- This spec does not cover AI model training or fine-tuning.
- This spec does not cover AI agent orchestration (see MCP and A2A specs).
- This spec does not cover Kubernetes operator (see kagent integration spec).