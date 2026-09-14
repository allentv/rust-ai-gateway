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

### Requirement: Dashboard with Real-Time Usage
- The web UI MUST display real-time usage dashboards with the following metrics:
  - Request counts per provider and model
  - Token usage per provider and model
  - Cost per provider and model
  - Latency per provider and model
  - Error rates per provider and model
- The web UI MUST support auto-refresh of dashboards.

#### Scenario: Dashboard display
- **WHEN** a user accesses the dashboard
- **THEN** the web UI displays real-time usage metrics

#### Scenario: Dashboard auto-refresh
- **WHEN** the dashboard is displayed
- **THEN** the web UI auto-refreshes every 5 seconds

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