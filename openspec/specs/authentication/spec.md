# Authentication

## Purpose
Gate the gateway API with API key validation so only authorized clients can make requests.

## Requirements

### Requirement: API key validation
- The gateway MUST validate incoming API keys by hashing the presented key (with the instance salt) and looking up the hash in the database.
- Validation MUST accept `Authorization: Bearer <key>` headers.
- Invalid or missing keys when auth is required MUST return `GatewayError::Authentication` mapped to `401 Unauthorized`.
- Revoked keys (where `revoked_at` is set) MUST be rejected with `401 Unauthorized`.
- When `required: false`, a missing key MUST be allowed.
- When the key list is empty, any key MUST be accepted (open mode).
- Config-based keys (`auth.api_keys`) are a migration seed only — they are imported into the database on first startup and ignored at runtime thereafter.
- The auth middleware MUST accept session tokens as an alternative to API keys.
- When a session token is presented, the gateway MUST validate it against the user store instead of the API key list.

#### Scenario: Valid key accepted
- **WHEN** a request presents a key whose hash matches a non-revoked entry in the database
- **THEN** the request is authorized and the key ID is attached to the request for downstream middleware

#### Scenario: Invalid key rejected
- **WHEN** a request presents a key whose hash does not match any database entry
- **THEN** the request is rejected with `GatewayError::Authentication` (401)

#### Scenario: Missing key when required
- **WHEN** auth is required and the request has no key
- **THEN** the request is rejected with `GatewayError::Authentication`

#### Scenario: Missing key when optional
- **WHEN** auth is optional and the request has no key
- **THEN** the request is allowed

#### Scenario: Open mode with empty key list
- **WHEN** no API keys are configured (database empty and no config-based keys)
- **THEN** any presented key is accepted

#### Scenario: Revoked key rejected
- **WHEN** a request presents a key whose hash matches a revoked entry in the database
- **THEN** the request is rejected with `GatewayError::Authentication` (401)

#### Scenario: Auth layer in pipeline
- **WHEN** the axum router includes the auth layer and a request presents no or an invalid key
- **THEN** the middleware returns 401 Unauthorized before the handler runs

#### Scenario: Session token accepted
- **WHEN** a request presents a valid session token (not an API key)
- **THEN** the request is authorized with the user's role from the token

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

### Requirement: Dynamic API key storage
- API keys MUST be stored in the persistence layer (SQLite by default) in addition to config-file keys.
- Config-file keys MUST continue to work (backward compatible) and be treated as read-only admin keys.
- Dynamic keys MUST support metadata: name, prefix (first 8 chars), hashed key, created_at, last_used_at, request_count, token_count.
- The full API key MUST be shown only once at creation time; only the prefix is stored.

#### Scenario: Config-file key accepted
- **WHEN** a request presents a key defined in the config file
- **THEN** the request is authorized

#### Scenario: Dynamic key accepted
- **WHEN** a request presents a key created via the API
- **THEN** the request is authorized

#### Scenario: Revoked key rejected
- **WHEN** a request presents a key that has been revoked
- **THEN** the request is rejected with 401

### Requirement: API key CRUD API
- The gateway MUST expose `POST /v1/keys` to create a key (body: `{"name": "..."}`).
- The gateway MUST expose `GET /v1/keys` to list all keys with metadata.
- The gateway MUST expose `DELETE /v1/keys/:id` to revoke a key.
- Key creation MUST return the full key exactly once; subsequent reads show only the prefix.
- The key CRUD endpoints MUST be protected by admin-level authentication (any valid API key for now; RBAC deferred).

#### Scenario: Create API key
- **WHEN** `POST /v1/keys` is called with a valid name
- **THEN** a new key is created and the full key + metadata are returned

#### Scenario: List API keys
- **WHEN** `GET /v1/keys` is called
- **THEN** all keys are returned with metadata (prefix, not full key)

#### Scenario: Revoke API key
- **WHEN** `DELETE /v1/keys/:id` is called
- **THEN** the key is deleted and rejected for future auth

#### Scenario: Key usage tracking
- **WHEN** a request is authenticated with a dynamic key
- **THEN** the key's request_count is incremented and last_used_at is updated
