# Authentication

## Purpose
Gate the gateway API with API key validation so only authorized clients can make requests.

## Requirements

### Requirement: API key validation
- The gateway MUST validate incoming API keys against a configured key list.
- Validation MUST accept `Authorization: Bearer <key>` headers.
- Invalid or missing keys when auth is required MUST return `GatewayError::Authentication` mapped to `401 Unauthorized`.
- When `required: false`, a missing key MUST be allowed.
- When the key list is empty, any key MUST be accepted (open mode).

#### Scenario: Valid key accepted
- **WHEN** a request presents a key in the configured list
- **THEN** the request is authorized

#### Scenario: Invalid key rejected
- **WHEN** a request presents a key not in the configured list
- **THEN** the request is rejected with `GatewayError::Authentication` (401)

#### Scenario: Missing key when required
- **WHEN** auth is required and the request has no key
- **THEN** the request is rejected with `GatewayError::Authentication`

#### Scenario: Missing key when optional
- **WHEN** auth is optional and the request has no key
- **THEN** the request is allowed

#### Scenario: Open mode with empty key list
- **WHEN** no API keys are configured
- **THEN** any presented key is accepted

#### Scenario: Auth layer in pipeline
- **WHEN** the axum router includes the auth layer and a request presents no or an invalid key
- **THEN** the middleware returns 401 Unauthorized before the handler runs

### Requirement: SSO/OIDC/SAML Integration
- The gateway MUST support SSO via OIDC (OpenID Connect) and SAML 2.0 protocols.
- The gateway MUST integrate with common identity providers: Okta, Azure AD, Keycloak, Google Workspace.
- SSO MUST be configurable via environment variables or configuration files.
- The gateway MUST validate OIDC tokens and SAML assertions for API requests.
- When SSO is enabled, the gateway MUST reject requests without valid tokens.
- The gateway MUST support RBAC with roles: admin, team-lead, member, viewer.

#### Scenario: OIDC token validation
- **WHEN** a request presents a valid OIDC token
- **THEN** the gateway allows the request

#### Scenario: Invalid OIDC token
- **WHEN** a request presents an invalid OIDC token
- **THEN** the gateway returns `401 Unauthorized`

#### Scenario: SAML assertion validation
- **WHEN** a request presents a valid SAML assertion
- **THEN** the gateway allows the request

#### Scenario: RBAC with admin role
- **WHEN** a user with admin role requests admin features
- **THEN** the request is allowed

#### Scenario: RBAC with team-lead role
- **WHEN** a user with team-lead role manages team virtual keys
- **THEN** the request is allowed

#### Scenario: RBAC with member role
- **WHEN** a user with member role uses virtual keys
- **THEN** the request is allowed

#### Scenario: RBAC with viewer role
- **WHEN** a user with viewer role requests audit logs
- **THEN** the request is allowed

#### Scenario: RBAC access denied
- **WHEN** a user without appropriate role requests admin features
- **THEN** the request is denied with `403 Forbidden`