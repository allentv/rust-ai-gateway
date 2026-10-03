# Enterprise Features — Phase 1 sync

## MODIFIED Requirements

### Requirement: SSO/OIDC Integration
- The gateway MUST support SSO via OIDC (OpenID Connect) and SAML 2.0 protocols.
- The gateway MUST validate OIDC tokens and SAML assertions presented as `Bearer` tokens on API requests.
- OIDC validation MUST use issuer discovery (or an explicit JWKS URI), JWKS-based signature verification (RS256), and token expiry checks. SAML validation MUST verify XML signatures against configured IdP certificates and check destination, recipient, audience, and assertion conditions.
- SSO MUST be configurable via configuration files (environment-variable substitution supported).
- IdP interop MUST follow the OIDC and SAML standards such that compliant identity providers (Okta, Azure AD, Keycloak, Google Workspace) work without gateway changes; live per-IdP integration validation is tracked separately from this requirement.
- When SSO is enabled, the gateway MUST reject API requests bearing SSO tokens that fail validation with `401 Unauthorized`.
- When SSO login identifies an existing user by email, the gateway MUST merge the SSO identity onto that user (preserving role and team assignments) per the email-match merge logic in the user-management spec.

#### Scenario: OIDC token validation
- **WHEN** a request presents a valid OIDC token
- **THEN** the gateway allows the request

#### Scenario: Invalid OIDC token
- **WHEN** a request presents an invalid OIDC token
- **THEN** the gateway returns `401 Unauthorized`

#### Scenario: SAML assertion validation
- **WHEN** a request presents a valid SAML assertion
- **THEN** the gateway allows the request

#### Scenario: Expired SSO token
- **WHEN** a request presents an expired OIDC token or SAML assertion
- **THEN** the gateway returns `401 Unauthorized` with an expiry-specific error message

### Requirement: SSO Group Mapping to Teams
- The gateway MUST map SSO groups (OIDC `groups` claim or SAML groups) to gateway teams and roles.
- Group-to-team mapping MUST be configurable via YAML/TOML.
- Groups MUST be automatically synced to users on every SSO login: team assignments and role are rewritten from the mapping on each login.
- When a user matches multiple mapped groups, the user MUST receive every matched team (deduplicated) and the highest-privileged matched role.
- Users whose groups match no mapping entry MUST receive the configured `default_role` (default `viewer`).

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
- **THEN** the user is added to both "engineering" and "data-science" teams and receives the higher-privileged matched role

#### Scenario: Group change on next login
- **WHEN** a user's group membership changes in the IdP
- **THEN** on next login, the user's team assignments and role are updated from the mapping

#### Scenario: Default role for unmapped groups
- **WHEN** a user belongs to a group not in the mapping
- **THEN** the user gets the configured default role ("viewer" by default)

### Requirement: SSO User Attribute Extraction
- The gateway MUST extract and store the following OIDC/SAML attributes: `sub`, `email`, `name`, `groups`, `department`, `job_title`.
- Extracted attributes MUST be stored on the user profile (`department`, `job_title`, and a JSON attribute map).
- The gateway MUST support custom attribute mapping for IdP-specific claims; custom attributes MUST be stored in the user's attribute map under the configured gateway attribute name.
- Claims absent from the token MUST NOT be invented: absent attributes are stored as empty/cleared.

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
- **THEN** the gateway maps it to the gateway attribute "team_id" in the user's stored attributes

#### Scenario: Absent claims are not invented
- **WHEN** a token omits an attribute configured in the mapping
- **THEN** that attribute is cleared/stored empty rather than populated with a default

### Requirement: Group-Based Access Control (GBAC)
- The gateway MUST support group-based access control in addition to RBAC, evaluated from SSO group membership against configurable per-group provider/model permissions.
- GBAC evaluation semantics MUST be: configuration-order scan of the user's groups; wildcard `*` permitted for provider and model; when at least one of the user's groups has permission entries and none cover the requested provider/model, the request MUST be denied naming the restricting group; users whose groups have no permission entries are unrestricted.
- NO group_permissions configured means no GBAC restriction (backward compatible).
- Request-path enforcement (denying chat requests for provider/model combinations a user's groups do not cover) is REQUIRED by this capability and is pending: the evaluation engine and configuration exist and are tested, but no HTTP request path invokes it yet.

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

#### Scenario: Restricting group named on denial
- **WHEN** a user's groups include at least one with configured permissions and nothing covers the requested provider/model
- **THEN** the denial names the first restricting group in configuration order

### Requirement: Virtual Keys with Per-Team Budgets
- The gateway MUST support virtual keys that carry a team label and configurable budget limits (max cost, max tokens, max requests) and rate limits (requests per minute, tokens per minute).
- Budget periods MUST be calendar months (UTC); token-per-minute limits MUST use fixed 60-second windows.
- Per-key limits MUST be stored as structured key metadata and seeded into the enforcement tracker on key creation/update.
- The gateway MUST track usage per virtual key and enforce limits before handling a request.
- Exceeding budget, TPM, or RPM limits MUST return `429 Too Many Requests` with a `Retry-After` header and an error body whose `type` is `budget_exceeded` (cost/token/request budget) or `rate_limit_exceeded` (TPM/RPM).
- A key whose expiry timestamp is in the past MUST be treated as revoked (rejected at authentication).
- Usage recording MUST reflect tokens and estimated cost from non-streaming chat responses; streaming responses are exempt (their bodies are never buffered).

#### Scenario: Virtual key within budget
- **WHEN** a virtual key is used within its budget limits
- **THEN** the request is allowed

#### Scenario: Virtual key exceeds budget
- **WHEN** a virtual key exceeds its budget limits
- **THEN** the gateway returns `429 Too Many Requests` with error type `budget_exceeded`

#### Scenario: Virtual key with rate limit
- **WHEN** a virtual key exceeds its rate limit
- **THEN** the gateway returns `429 Too Many Requests` with `Retry-After` header

#### Scenario: TPM window exceeded
- **WHEN** a key with a tokens-per-minute limit exceeds it inside a 60-second window
- **THEN** the gateway returns `429` with `Retry-After` set to the remaining window seconds

#### Scenario: Expired key rejected
- **WHEN** a request presents a key whose `expires_at` is in the past
- **THEN** the gateway rejects the request at authentication as if the key were revoked

### Requirement: Role-Based Access Control (RBAC)
- The gateway MUST support RBAC with roles: `admin`, `team-lead`, `member`, `viewer` (privilege order as listed).
- The gateway MUST enforce a route→role map for management endpoints, failing closed to `admin` for unknown management paths; probe, login/UI, and other explicitly public paths require no role.
- RBAC enforcement MUST apply to user-principal (JWT/SSO) requests; API-key-authenticated request behavior on existing endpoints MUST remain unchanged.
- Requests carrying a token whose role is not a known role MUST be rejected with `403 Forbidden`.
- Admins MUST have full access to all gateway features.
- Team leads MUST access virtual key management endpoints; per-key team restriction (limiting a team lead to their own team's keys) is not yet enforced because session claims do not carry team membership — route-level access is the shipped semantics.
- Members MUST use their assigned virtual keys (chat and read-own scope).
- Viewers MUST have read-only access to audit logs and usage data.

#### Scenario: Admin access
- **WHEN** a user with admin role requests admin features
- **THEN** the request is allowed

#### Scenario: Team lead access
- **WHEN** a user with team-lead role manages virtual keys
- **THEN** the request is allowed at the route level

#### Scenario: Member access to admin features
- **WHEN** a user with member role requests admin features
- **THEN** the request is denied with `403 Forbidden`

#### Scenario: Unknown management path fails closed
- **WHEN** a request hits a management path absent from the route→role map
- **THEN** admin privilege is required

#### Scenario: Unknown role in token
- **WHEN** a user-principal token carries a role outside the known role set
- **THEN** the gateway returns `403 Forbidden`

### Requirement: Audit Logging
- The gateway MUST log all API requests and responses with detailed metadata.
- Audit logs MUST include: request ID, timestamp, user ID, virtual key, provider, model, token usage (input/output/total), cost, latency, and response status.
- Audit logs MUST be stored in a durable relational store (SQLite, PostgreSQL, or MySQL) with the same schema on each backend.
- Audit records MUST be queryable via API with filters (time range, user, key, provider, status) and offset pagination, newest first.
- Audit logs MUST be exportable via API in JSON and CSV formats, honoring active filters.
- Retention MUST be configurable in days, with periodic purging of records older than the retention window.
- The audit log web UI is part of the web UI capability, not this requirement.

#### Scenario: Request logged
- **WHEN** a request is processed by the gateway
- **THEN** an audit log entry is created with request ID, timestamp, user ID, virtual key, provider, model, token usage, cost, latency, and response status

#### Scenario: Audit log query
- **WHEN** a user queries audit logs via API
- **THEN** the gateway returns matching log entries with metadata, newest first, with a total count

#### Scenario: Audit log export
- **WHEN** a user requests audit export with `format=csv` (or `json`)
- **THEN** the gateway returns a CSV (or JSON) download of exactly the filtered records

### Requirement: Provider Management
- The gateway MUST support adding, editing, and removing providers at runtime via an admin-only API, alongside statically configured providers.
- Providers MUST be configurable with API keys, base URLs, model lists, and rate limits.
- The gateway MUST validate provider configurations before applying them: non-empty API key and base URL, parseable base URL, valid name shape.
- Runtime changes MUST take effect for routing without a gateway restart (router rebuilt from the registry).
- API responses MUST never include provider secrets; listings show redacted summaries.
- Configuration-file reload MUST take precedence: reload re-seeds the runtime registry from the file, discarding runtime edits.
- Provider add/remove MUST publish gateway events (`ProviderAdded`/`ProviderRemoved`).
- Duplicate provider names MUST be rejected with `409 Conflict`; invalid configurations with `400`; unknown names on edit/remove with `404`.

#### Scenario: Add provider
- **WHEN** an admin adds a new provider via API with a valid configuration
- **THEN** the gateway validates the configuration, adds the provider, and routes subsequent requests to it without restart

#### Scenario: Edit provider
- **WHEN** an admin edits a provider configuration
- **THEN** the gateway validates the new configuration and updates the provider

#### Scenario: Remove provider
- **WHEN** an admin removes a provider
- **THEN** the gateway removes the provider and updates routing rules

#### Scenario: Duplicate add rejected
- **WHEN** an admin adds a provider whose name is already active
- **THEN** the gateway returns `409 Conflict`

#### Scenario: Secrets redacted
- **WHEN** an admin lists providers
- **THEN** the response contains no API keys, only redacted summaries (e.g. `has_api_key`)

#### Scenario: Config reload precedence
- **WHEN** the configuration file is reloaded after runtime provider edits
- **THEN** the provider set matches the file, discarding runtime additions and removals

### Requirement: Monitoring and Alerting
- The gateway MUST expose Prometheus metrics for request counts, latency, error rates, and cost.
- The gateway MUST support alerting on anomalies: cost spikes against a baseline window and error-rate thresholds, with a configurable evaluation window and a minimum-request gate before alerting.
- Alerts MUST be delivered via a configured channel (webhook JSON POST or log-only when no webhook URL is set).

#### Scenario: Prometheus metrics
- **WHEN** Prometheus scrapes the gateway
- **THEN** the gateway exposes metrics for request counts, latency, error rates, and cost

#### Scenario: Alerting
- **WHEN** an anomaly is detected
- **THEN** the gateway sends an alert via configured channel

#### Scenario: Error-rate threshold with gate
- **WHEN** the error rate in the evaluation window meets the configured threshold and the window contains at least the minimum request count
- **THEN** an error-rate alert fires via the configured channel

### Requirement: Team Management
- Team membership MUST be maintained through SSO group mapping: mapped groups write team assignments onto user records on login, and virtual keys MUST carry a team label.
- Creating, editing, and deleting teams as first-class gateway resources (team CRUD API, member management per team) is REQUIRED by this capability and deferred to a future change; until then teams exist only as labels on users and keys.

#### Scenario: Create team
- **WHEN** a user creates a new team via the future team management API
- **THEN** the gateway creates the team with default roles

#### Scenario: Assign virtual key to team
- **WHEN** a user assigns a virtual key to a team
- **THEN** the gateway updates the team's budget and rate limits

#### Scenario: Delete team
- **WHEN** a user deletes a team
- **THEN** the gateway removes the team and its virtual keys

## ADDED Requirements

### Requirement: SSO Login Endpoints and Local Sessions
- When SSO is enabled, the gateway MUST provide `GET /v1/sso/login` returning an IdP authorization URL (built from configured endpoints or issuer discovery, including client ID, redirect URI, scopes, and a state value).
- The gateway MUST provide `GET /v1/sso/callback` exchanging an authorization code with the IdP token endpoint (client secret used server-side, never exposed to browsers) and returning a local gateway JWT along with the user's role and identity.
- The gateway MUST provide a SAML single sign-on consumer endpoint (`POST /saml/acs`) accepting base64 SAML responses and returning the same local-session response shape.
- Local JWTs issued at login MUST carry the user's id and mapped role and MUST be accepted by the existing JWT auth path.
- When password authentication is disabled (SSO-only deployments), password login MUST be rejected; the SSO endpoints remain available.
- SSO login failures (code exchange errors, invalid assertions) MUST return 4xx/5xx errors with structured error bodies and MUST NOT mint local sessions.

#### Scenario: Authorization URL issued
- **WHEN** a client requests `GET /v1/sso/login` on an OIDC-enabled gateway
- **THEN** the gateway returns an authorization URL containing the configured client ID, redirect URI, scopes, and a state value

#### Scenario: Code exchange returns local JWT
- **WHEN** the IdP redirects to the callback with an authorization code
- **THEN** the gateway exchanges the code server-side and returns a local JWT with the user's mapped role

#### Scenario: SAML ACS login
- **WHEN** an IdP posts a valid SAML response to the ACS endpoint
- **THEN** the gateway validates the assertion and returns a local session response

#### Scenario: SSO-only deployment rejects password login
- **WHEN** password auth is disabled and a client attempts password login
- **THEN** the gateway rejects the attempt and directs the client to SSO

### Requirement: Virtual Key Management API
- The gateway MUST support creating virtual keys with optional team, budget (max cost/tokens/requests), expiry, and tokens-per-minute fields in the creation request.
- When virtual keys are enabled with configured defaults, keys created without explicit limits MUST inherit the configured default budget and default tokens-per-minute; explicitly provided values MUST win.
- The gateway MUST support updating a key's team/budget/expiry/TPM metadata after creation without recreating the key (partial updates leave unspecified fields unchanged).
- Revoking a key MUST also clear its enforcement state (usage windows and budget counters).
- Error responses MUST use the gateway's structured error body shape.

#### Scenario: Create key with enterprise fields
- **WHEN** an admin creates a key with team and monthly max cost set
- **THEN** the key is stored with that metadata and enforcement applies the budget from the current calendar month

#### Scenario: Partial metadata update
- **WHEN** an admin updates only the team on an existing key
- **THEN** budget, expiry, and TPM remain unchanged

#### Scenario: Config defaults applied
- **WHEN** virtual keys are enabled with a default budget and a key is created without one
- **THEN** the created key carries the default budget

### Requirement: Role Assignment API
- The gateway MUST provide an admin-only API for assigning a role to a user.
- Role values MUST be validated against the known role set; unknown roles MUST be rejected with `400` and a structured error body.
- Assigning a role to a nonexistent user MUST return `404`.
- Non-admin principals MUST be denied with `403 Forbidden`.

#### Scenario: Admin assigns role
- **WHEN** an admin sets a user's role to `team-lead`
- **THEN** the user's role is updated and reflected on subsequent reads

#### Scenario: Invalid role rejected
- **WHEN** an admin submits an unknown role name
- **THEN** the gateway returns `400` naming the valid roles
