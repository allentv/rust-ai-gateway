## MODIFIED Requirements

### Requirement: API key validation
- The gateway MUST validate incoming API keys by hashing the presented key (with the instance salt) and looking up the hash in the database.
- Validation MUST accept `Authorization: Bearer <key>` headers.
- Invalid or missing keys when auth is required MUST return `GatewayError::Authentication` mapped to `401 Unauthorized`.
- Revoked keys (where `revoked_at` is set) MUST be rejected with `401 Unauthorized`.
- When `required: false`, a missing key MUST be allowed.
- When the key list is empty, any key MUST be accepted (open mode).
- Config-based keys (`auth.api_keys`) are a migration seed only — they are imported into the database on first startup and ignored at runtime thereafter.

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
