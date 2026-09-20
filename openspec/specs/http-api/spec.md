# HTTP API

## Purpose
Serve the gateway's HTTP surface: chat completions with SSE streaming, health, and model listing — OpenAI-compatible request/response formats.

## Requirements

### Requirement: Chat completions endpoint
- The gateway MUST expose `POST /v1/chat/completions` accepting a JSON `ChatRequest`.
- It MUST reject requests with empty messages with a validation error mapped to an HTTP 400 status.
- Non-streaming requests MUST return OpenAI-compatible JSON (`ChatResponse`).
- Errors MUST be mapped to HTTP status codes via `GatewayError` -> `(StatusCode, Json<Value>)`.

#### Scenario: Valid non-streaming request
- **WHEN** a POST to /v1/chat/completions has valid JSON and non-empty messages with `stream: false`
- **THEN** the endpoint returns an OpenAI-compatible JSON response with 200

#### Scenario: Empty messages rejected
- **WHEN** a POST to /v1/chat/completions has an empty messages array
- **THEN** the endpoint returns an HTTP 400 validation error

#### Scenario: Provider error mapped to status code
- **WHEN** the provider returns a `GatewayError`
- **THEN** the endpoint responds with the HTTP status code mapped from that error variant

### Requirement: SSE streaming responses
- The gateway MUST serve `stream: true` requests as SSE events.
- Each chunk MUST be formatted as `data: {chunk}\n\n` with OpenAI-compatible JSON.
- The stream MUST terminate with a `data: [DONE]` event.
- Mid-stream errors MUST be sent as error events (HTTP status cannot change after streaming starts).

#### Scenario: Streaming request returns SSE events
- **WHEN** a POST to /v1/chat/completions has `stream: true`
- **THEN** the response is an SSE stream of chunk events ending with `data: [DONE]`

### Requirement: Health endpoint
- The gateway MUST expose `GET /health` returning `200 OK` with status JSON, with no external dependencies.

#### Scenario: Health check
- **WHEN** a GET /health request is made
- **THEN** the endpoint returns 200 with a status JSON body

### Requirement: Models endpoint
- The gateway MUST expose `GET /v1/models` returning the list of available models across all providers in OpenAI-compatible format (id, object, owned_by/provider).

#### Scenario: List models
- **WHEN** a GET /v1/models request is made
- **THEN** the endpoint returns a list of model metadata from all providers

### Requirement: Server startup and shutdown
- The gateway API binary MUST load config from a CLI-provided path (default `config/default.yaml`).
- It MUST enable CORS and request tracing middleware.
- It MUST shut down gracefully on Ctrl+C and SIGTERM.

#### Scenario: Graceful shutdown on SIGTERM
- **WHEN** the server receives SIGTERM or Ctrl+C
- **THEN** it stops accepting connections and shuts down gracefully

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
