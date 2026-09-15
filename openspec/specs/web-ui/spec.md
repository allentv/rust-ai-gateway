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