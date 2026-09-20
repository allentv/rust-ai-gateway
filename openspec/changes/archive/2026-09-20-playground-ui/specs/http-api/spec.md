## ADDED Requirements

### Requirement: User management endpoints
- The gateway MUST expose `POST /v1/users` to create a user.
- The gateway MUST expose `GET /v1/users` to list users.
- The gateway MUST expose `POST /v1/auth/login` to authenticate and return a session token.
- These endpoints MUST be protected by the auth middleware (except `/v1/auth/login` which is public).

#### Scenario: Create user
- **WHEN** `POST /v1/users` is called with valid body
- **THEN** a user is created and returned (no password in response)

#### Scenario: Login
- **WHEN** `POST /v1/auth/login` is called with valid credentials
- **THEN** a session token and user info are returned

### Requirement: API key management endpoints
- The gateway MUST expose `POST /v1/keys` to create an API key.
- The gateway MUST expose `GET /v1/keys` to list API keys.
- The gateway MUST expose `DELETE /v1/keys/:id` to revoke an API key.
- These endpoints MUST be protected by the auth middleware.

#### Scenario: Create key endpoint
- **WHEN** `POST /v1/keys` is called with `{"name": "my-key"}`
- **THEN** the response contains `{"id": "...", "name": "my-key", "key": "sk-...full-key...", "prefix": "sk-xxxxxx", "created_at": "..."}`

#### Scenario: List keys endpoint
- **WHEN** `GET /v1/keys` is called
- **THEN** the response contains `{"keys": [{"id": "...", "name": "...", "prefix": "...", "created_at": "...", "last_used_at": "...", "request_count": 0, "token_count": 0}]}`

#### Scenario: Revoke key endpoint
- **WHEN** `DELETE /v1/keys/:id` is called
- **THEN** the response contains `{"revoked": true}` and the key is no longer valid

### Requirement: Static file serving
- The gateway MUST serve static files from an embedded directory at the `/ui` path prefix.
- The `/ui` route MUST NOT require API key authentication.
- The route MUST support index.html fallback for SPA routing.

#### Scenario: Serve index page
- **WHEN** `GET /ui` is requested
- **THEN** the gateway returns the embedded index.html

#### Scenario: Serve static asset
- **WHEN** `GET /ui/app.js` is requested
- **THEN** the gateway returns the embedded JavaScript file with `Content-Type: application/javascript`
