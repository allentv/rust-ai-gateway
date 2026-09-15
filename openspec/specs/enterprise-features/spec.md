# Enterprise Features

## Purpose
Provide enterprise-grade features for the AI gateway, including SSO/SAML/OIDC integration, virtual keys with per-team budgets, RBAC, audit logging, and compliance support, so enterprise teams can deploy the gateway in regulated environments.

## Requirements

### Requirement: SSO/OIDC Integration
- The gateway MUST support SSO via OIDC (OpenID Connect) and SAML 2.0 protocols.
- The gateway MUST integrate with common identity providers: Okta, Azure AD, Keycloak, Google Workspace.
- SSO MUST be configurable via environment variables or configuration files.
- The gateway MUST validate OIDC tokens and SAML assertions for API requests.
- When SSO is enabled, the gateway MUST reject requests without valid tokens.

#### Scenario: OIDC token validation
- **WHEN** a request presents a valid OIDC token
- **THEN** the gateway allows the request

#### Scenario: Invalid OIDC token
- **WHEN** a request presents an invalid OIDC token
- **THEN** the gateway returns `401 Unauthorized`

#### Scenario: SAML assertion validation
- **WHEN** a request presents a valid SAML assertion
- **THEN** the gateway allows the request

### Requirement: SSO Group Mapping to Teams
- The gateway MUST map SSO groups (OIDC `groups` claim or SAML groups) to gateway teams.
- Group-to-team mapping MUST be configurable via YAML/TOML.
- Groups MUST be automatically synced to teams on login.
- Users MUST be automatically assigned to teams based on group membership.
- Group membership changes MUST be reflected on next login.

```yaml
sso:
  group_mapping:
    # OIDC groups → gateway teams
    - sso_group: "Engineering"
      gateway_team: "engineering"
      role: "team-lead"
    
    - sso_group: "Engineering-Backend"
      gateway_team: "backend-team"
      role: "member"
    
    - sso_group: "Engineering-Frontend"
      gateway_team: "frontend-team"
      role: "member"
    
    - sso_group: "Data-Science"
      gateway_team: "data-science"
      role: "member"
    
    - sso_group: "Platform-Admins"
      gateway_team: "platform-admins"
      role: "admin"
    
    # Default role for users without group mapping
    default_role: "viewer"
```

#### Scenario: User with SSO group gets team assignment
- **WHEN** a user with OIDC group "Engineering" logs in
- **THEN** the user is automatically added to the "engineering" team with "team-lead" role

#### Scenario: User with multiple groups
- **WHEN** a user belongs to multiple SSO groups (e.g., "Engineering" and "Data-Science")
- **THEN** the user is added to both "engineering" and "data-science" teams

#### Scenario: Group change on next login
- **WHEN** a user's group membership changes in the IdP
- **THEN** on next login, the user's team assignments are updated

#### Scenario: Default role for unmapped groups
- **WHEN** a user belongs to a group not in the mapping
- **THEN** the user gets the default role ("viewer")

### Requirement: SSO User Attribute Extraction
- The gateway MUST extract and store the following OIDC/SAML attributes:
  - `sub` (subject/user ID)
  - `email`
  - `name` (display name)
  - `groups` (group membership)
  - `department` (if available)
  - `job_title` (if available)
- These attributes MUST be stored in the user profile.
- The gateway MUST support custom attribute mapping for IdP-specific claims.

```yaml
sso:
  attribute_mapping:
    user_id: "sub"
    email: "email"
    name: "name"
    groups: "groups"
    department: "department"
    job_title: "job_title"
    # Custom attributes
    custom:
      - sso_claim: "custom:team"
        gateway_attribute: "team_id"
```

#### Scenario: Extract user attributes from OIDC
- **WHEN** a user authenticates via OIDC
- **THEN** the gateway extracts and stores email, name, groups, department, and job_title

#### Scenario: Custom attribute mapping
- **WHEN** the IdP provides a custom claim "custom:team"
- **THEN** the gateway maps it to the gateway attribute "team_id"

### Requirement: Group-Based Access Control (GBAC)
- The gateway MUST support group-based access control in addition to RBAC.
- SSO groups MUST be used to automatically assign permissions.
- Group membership MUST determine which virtual keys, providers, and resources a user can access.
- Group-based permissions MUST be configurable.

```yaml
sso:
  group_permissions:
    # Group "Engineering" can access all OpenAI models
    - group: "Engineering"
      permissions:
        - provider: "openai"
          models: ["gpt-4", "gpt-3.5-turbo"]
        - provider: "anthropic"
          models: ["claude-3-opus"]
    
    # Group "Data-Science" can access only GPT-4
    - group: "Data-Science"
      permissions:
        - provider: "openai"
          models: ["gpt-4"]
    
    # Group "Platform-Admins" has full access
    - group: "Platform-Admins"
      permissions:
        - provider: "*"
          models: ["*"]
```

#### Scenario: Group-based provider access
- **WHEN** a user in "Engineering" group requests access to OpenAI
- **THEN** the request is allowed (group has OpenAI permission)

#### Scenario: Group-based model restriction
- **WHEN** a user in "Data-Science" group requests access to GPT-3.5-turbo
- **THEN** the request is denied (group only has GPT-4 permission)

#### Scenario: Group-based admin access
- **WHEN** a user in "Platform-Admins" group accesses admin features
- **THEN** the request is allowed (group has full access)

### Requirement: Virtual Keys with Per-Team Budgets
- The gateway MUST support virtual keys that can be assigned to teams or projects.
- Virtual keys MUST have configurable budget limits (token count, cost, request count).
- Virtual keys MUST have configurable rate limits (requests per minute, tokens per minute).
- The gateway MUST track usage per virtual key and enforce limits.
- Exceeding budget or rate limits MUST return `429 Too Many Requests`.

#### Scenario: Virtual key within budget
- **WHEN** a virtual key is used within its budget limits
- **THEN** the request is allowed

#### Scenario: Virtual key exceeds budget
- **WHEN** a virtual key exceeds its budget limits
- **THEN** the gateway returns `429 Too Many Requests`

#### Scenario: Virtual key with rate limit
- **WHEN** a virtual key exceeds its rate limit
- **THEN** the gateway returns `429 Too Many Requests` with `Retry-After` header

### Requirement: Role-Based Access Control (RBAC)
- The gateway MUST support RBAC with roles: `admin`, `team-lead`, `member`, `viewer`.
- Admins MUST have full access to all gateway features.
- Team leads MUST manage their team's virtual keys and budgets.
- Members MUST use their assigned virtual keys.
- Viewers MUST have read-only access to audit logs and usage data.

#### Scenario: Admin access
- **WHEN** a user with admin role requests admin features
- **THEN** the request is allowed

#### Scenario: Team lead access
- **WHEN** a user with team-lead role manages team virtual keys
- **THEN** the request is allowed

#### Scenario: Member access to admin features
- **WHEN** a user with member role requests admin features
- **THEN** the request is denied with `403 Forbidden`

### Requirement: Audit Logging
- The gateway MUST log all API requests and responses with detailed metadata.
- Audit logs MUST include: request ID, timestamp, user ID, virtual key, provider, model, token usage, cost, latency, and response status.
- Audit logs MUST be stored in a durable store (PostgreSQL, ClickHouse, or S3).
- Audit logs MUST be queryable via API and web UI.
- Audit logs MUST be exportable in JSON and CSV formats.

#### Scenario: Request logged
- **WHEN** a request is processed by the gateway
- **THEN** an audit log entry is created with request ID, timestamp, user ID, virtual key, provider, model, token usage, cost, latency, and response status

#### Scenario: Audit log query
- **WHEN** a user queries audit logs via API
- **THEN** the gateway returns matching log entries with metadata

### Requirement: Compliance Support
- The gateway MUST support SOC 2 and HIPAA compliance requirements.
- The gateway MUST provide audit trails for all administrative actions.
- The gateway MUST support data residency requirements (data within specific regions).
- The gateway MUST support air-gapped deployments (no external dependencies).

#### Scenario: SOC 2 compliance
- **WHEN** the gateway is deployed in a SOC 2 compliant environment
- **THEN** the gateway provides audit trails for all administrative actions

#### Scenario: HIPAA compliance
- **WHEN** the gateway is deployed in a HIPAA compliant environment
- **THEN** the gateway provides audit trails for all API requests

#### Scenario: Air-gapped deployment
- **WHEN** the gateway is deployed in an air-gapped environment
- **THEN** the gateway runs without external dependencies

### Requirement: Web UI Dashboard
- The gateway MUST provide a web UI for managing providers, virtual keys, teams, and audit logs.
- The web UI MUST be protected by SSO/OIDC.
- The web UI MUST support dark mode and responsive design.
- The web UI MUST provide real-time usage dashboards.

#### Scenario: Web UI access
- **WHEN** a user accesses the web UI
- **THEN** the gateway redirects to SSO login

#### Scenario: Web UI dashboard
- **WHEN** a user is authenticated
- **THEN** the web UI displays usage dashboards with real-time data

### Requirement: Provider Management
- The gateway MUST support adding, editing, and removing providers via API and web UI.
- Providers MUST be configurable with API keys, base URLs, model lists, and rate limits.
- The gateway MUST validate provider configurations before applying them.

#### Scenario: Add provider
- **WHEN** a user adds a new provider via API
- **THEN** the gateway validates the configuration and adds the provider

#### Scenario: Edit provider
- **WHEN** a user edits a provider configuration
- **THEN** the gateway validates the new configuration and updates the provider

#### Scenario: Remove provider
- **WHEN** a user removes a provider
- **THEN** the gateway removes the provider and updates routing rules

### Requirement: Team Management
- The gateway MUST support creating, editing, and deleting teams.
- Teams MUST be assigned to virtual keys with budget limits.
- Teams MUST have members with different roles (admin, team-lead, member, viewer).

#### Scenario: Create team
- **WHEN** a user creates a new team
- **THEN** the gateway creates the team with default roles

#### Scenario: Assign virtual key to team
- **WHEN** a user assigns a virtual key to a team
- **THEN** the gateway updates the team's budget and rate limits

#### Scenario: Delete team
- **WHEN** a user deletes a team
- **THEN** the gateway removes the team and its virtual keys

### Requirement: Monitoring and Alerting
- The gateway MUST expose Prometheus metrics for request counts, latency, error rates, and cost.
- The gateway MUST support OpenTelemetry tracing for request flow.
- The gateway MUST support alerting on anomalies (e.g., sudden cost spikes, high error rates).

#### Scenario: Prometheus metrics
- **WHEN** Prometheus scrapes the gateway
- **THEN** the gateway exposes metrics for request counts, latency, error rates, and cost

#### Scenario: OpenTelemetry tracing
- **WHEN** a request is processed by the gateway
- **THEN** the gateway creates a trace span for the request

#### Scenario: Alerting
- **WHEN** an anomaly is detected
- **THEN** the gateway sends an alert via configured channel

## Non-Goals
- This spec does not cover AI model training or fine-tuning.
- This spec does not cover AI agent orchestration (see MCP and A2A specs).
- This spec does not cover Kubernetes operator (see kagent integration spec).