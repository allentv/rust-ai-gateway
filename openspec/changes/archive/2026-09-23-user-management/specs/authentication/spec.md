## MODIFIED Requirements

### Requirement: API key validation
- The gateway MUST validate incoming API keys against a configured key list.
- Validation MUST accept `Authorization: Bearer <key>` headers.
- Invalid or missing keys when auth is required MUST return `GatewayError::Authentication` mapped to `401 Unauthorized`.
- When `required: false`, a missing key MUST be allowed.
- When the key list is empty, any key MUST be accepted (open mode).
- The auth middleware MUST accept session tokens as an alternative to API keys.
- When a session token is presented, the gateway MUST validate it against the user store instead of the API key list.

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

#### Scenario: Session token accepted
- **WHEN** a request presents a valid session token (not an API key)
- **THEN** the request is authorized with the user's role from the token
