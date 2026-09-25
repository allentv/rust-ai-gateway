# Playground UI

## Purpose

Provide an embedded web playground for interacting with the gateway via chat and managing API keys, served as static files from the gateway binary.

## Requirements

### Requirement: Static file serving at /ui
- The gateway MUST serve the playground UI as static files at the `/ui` path prefix.
- The UI MUST be embedded in the gateway binary (no external file system dependency).
- The `/ui` route MUST NOT require API key authentication (the UI itself is public; the API calls it makes are authenticated).
- A request to `/ui` MUST return the index page; `/ui/*` routes MUST serve static assets (JS, CSS, images).

### Requirement: Build pipeline
- The playground UI MUST use TypeScript for type safety during development.
- The playground UI MUST use Vite as the build tool (fast HMR, tree-shaking, minification).
- The playground UI MUST use pnpm as the package manager.
- The build output (dist/) MUST be served by `rust_embed` from the gateway binary.
- A mise task (`ui-build`) MUST be provided to build the UI.
- The UI source code MUST be in `crates/gateway-api/src/ui/src/`.
- The build output MUST be in `crates/gateway-api/src/ui/dist/`.

#### Scenario: Access playground
- **WHEN** a user navigates to `http://localhost:8080/ui`
- **THEN** the gateway returns the playground HTML page

#### Scenario: Static asset loading
- **WHEN** the HTML page references `/ui/app.js` and `/ui/style.css`
- **THEN** the gateway returns the correct files with appropriate content types

### Requirement: Chat playground
- The playground MUST provide a chat interface with:
  - A text input for the user message
  - A model selector dropdown populated from `GET /v1/models`
  - A send button
  - A streaming response area that displays tokens as they arrive
- The playground MUST send requests to `POST /v1/chat/completions` with `stream: true`.
- The playground MUST include the API key in the `Authorization: Bearer <key>` header.
- The playground MUST display `x-tributary-usage-*` and `x-tributary-cost-micros` headers from the response after completion.
- The playground MUST support a configurable gateway endpoint URL (default: same origin).

#### Scenario: Send chat message
- **WHEN** the user types a message and clicks send
- **THEN** the playground sends a streaming chat completion request and displays tokens as they arrive

#### Scenario: Model selection
- **WHEN** the playground loads
- **THEN** the model dropdown is populated with available models from `/v1/models`

#### Scenario: Usage display
- **WHEN** a chat completion finishes
- **THEN** the playground displays input tokens, output tokens, total tokens, and estimated cost

### Requirement: API key management panel
- The playground MUST provide a key management panel accessible from the UI.
- The key management panel MUST display a list of all API keys with: name, key prefix (first 8 chars + `...`), creation date, last used date, request count, token count.
- The key management panel MUST provide a "Create Key" form with a name field.
- On key creation, the full key MUST be displayed once and a copy button MUST be provided.
- The key management panel MUST provide a "Revoke" button per key with confirmation.
- The key management panel MUST be accessible without an API key (for initial setup), OR the first key must be bootstrapped from config.

#### Scenario: List keys
- **WHEN** the user opens the key management panel
- **THEN** all API keys are displayed with metadata

#### Scenario: Create key
- **WHEN** the user enters a name and clicks "Create Key"
- **THEN** a new API key is created and the full key is shown once with a copy button

#### Scenario: Revoke key
- **WHEN** the user clicks "Revoke" on a key and confirms
- **THEN** the key is deleted and no longer accepted for authentication

#### Scenario: Key usage stats
- **WHEN** the user views the key list
- **THEN** each key shows request count and total token count
