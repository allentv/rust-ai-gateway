## 1. Database Schema & Migrations

- [x] 1.1 Add SQL migration for `users` table (id, username, email, password_hash, role, created_at, last_login_at) in `crates/gateway-core/migrations/`. Verify: `cargo test --package gateway-core` passes, migration file exists.
- [x] 1.2 Add SQL migration for `api_keys` table (id, user_id, name, key_hash, prefix, created_at, last_used_at, request_count, token_count, revoked) in `crates/gateway-core/migrations/`. Verify: migration file exists, schema matches design.
- [x] 1.3 Add Rust structs for `User` and `ApiKey` in `gateway-core/src/storage/` with CRUD methods (create, get_by_id, get_by_username, get_by_email, list, delete/revoke). Verify: unit tests pass for all CRUD operations.

## 2. Authentication Middleware Update

- [x] 2.1 Create `gateway-core/src/auth.rs` with `AuthManager` that loads keys from both config file and SQLite. Merge on startup, refresh every 30s. Config keys prefixed `config-`, dynamic keys use stored prefix. Verify: unit tests for key loading, merging, and refresh.
- [x] 2.2 Create `gateway-core/src/auth/jwt.rs` with JWT session token generation and validation (HS256, 24h expiry, claims: sub, role, exp). Use `jsonwebtoken` crate. Verify: unit tests for token creation, validation, expiry.
- [x] 2.3 Update `gateway-api/src/middleware.rs` auth function to use `AuthManager` instead of direct config lookup. Verify: existing auth tests pass, `mise run check` passes.

## 3. User Management API

- [x] 3.1 Add `POST /v1/users` handler in `gateway-api/src/handlers/` — create user with bcrypt password (cost 12), validate unique username/email, min 8 char password. Return user without password. Verify: handler test for create, duplicate username (409), duplicate email (409), short password (400).
- [x] 3.2 Add `POST /v1/auth/login` handler — accept username-or-email + password, verify bcrypt, return JWT token + user info. Return 401 on invalid credentials. Verify: handler test for successful login (username), successful login (email), invalid credentials (401).
- [x] 3.3 Add `GET /v1/users` handler — list all users (id, username, email, role, created_at, last_login_at). No password in response. Verify: handler test returns user list without password fields.
- [x] 3.4 Add default admin user bootstrap in `gateway-api/src/startup.rs` — on first startup (empty users table), create `admin`/`changeme` with role `admin`. Log warning if default password unchanged. Verify: startup test creates admin user, warning logged.

## 4. API Key Management API

- [x] 4.1 Add `POST /v1/keys` handler — create API key with name, generate `sk-` prefixed key, store SHA-256 hash + prefix, return full key once. Verify: handler test for create, returns key with prefix.
- [x] 4.2 Add `GET /v1/keys` handler — list all keys with metadata (id, name, prefix, created_at, last_used_at, request_count, token_count). No full key in response. Verify: handler test returns list without full keys.
- [x] 4.3 Add `DELETE /v1/keys/:id` handler — revoke key (set revoked=1). Verify: handler test for revoke, revoked key rejected by auth.
- [x] 4.4 Update auth middleware to increment `request_count` and update `last_used_at` on successful dynamic key auth. Verify: test that counters increment after authenticated requests.

## 5. Static File Serving

- [x] 5.1 Add `rust-embed` (or `include_dir`) dependency to `gateway-api`. Create `gateway-api/src/ui/` module with embedded static file handler for `/ui/*`. Verify: cargo build succeeds, handler serves embedded files with correct content types.
- [x] 5.2 Create minimal `index.html` with inline CSS/JS for the playground. Include: login form, chat interface (input + model selector + streaming output), key management panel, user list (admin). Embed in binary. Verify: `GET /ui` returns HTML, `GET /ui/app.js` returns JS.

## 6. Playground UI — Login

- [x] 6.1 Implement login page (`/ui/login`) — username/email + password form, calls `POST /v1/auth/login`, stores token in localStorage, redirects to `/ui`. Verify: manual test — login flow works end-to-end.
- [x] 6.2 Implement auth guard — if no token in localStorage, redirect to `/ui/login`. Add logout button that clears token and redirects. Verify: manual test — unauthenticated access redirects to login.

## 7. Playground UI — Chat

- [x] 7.1 Implement chat interface — text input, send button, model selector dropdown (populated from `GET /v1/models`). Verify: manual test — models load, message can be sent.
- [x] 7.2 Implement SSE streaming display — parse streaming response, append tokens to output area in real-time. Verify: manual test — tokens appear as they stream.
- [x] 7.3 Display usage headers (`x-tributary-usage-*`, `x-tributary-cost-micros`) after completion in a stats bar. Verify: manual test — headers shown after response finishes.

## 8. Playground UI — Key Management

- [x] 8.1 Implement key management panel — list keys with prefix, name, created_at, last_used_at, request_count, token_count. Verify: manual test — keys display with metadata.
- [x] 8.2 Implement "Create Key" form — name input, calls `POST /v1/keys`, shows full key once with copy button. Verify: manual test — key created and copy works.
- [x] 8.3 Implement "Revoke" button per key with confirmation dialog, calls `DELETE /v1/keys/:id`. Verify: manual test — key revoked and removed from list.

## 9. Playground UI — User List

- [x] 9.1 Implement user list panel (visible to admin role) — show username, email, role, created_at, last_login_at. Verify: manual test — admin sees user list.

## 10. Router & Wiring

- [x] 10.1 Add all new routes to `gateway-api/src/router.rs`: `/v1/users` (GET, POST), `/v1/auth/login` (POST), `/v1/keys` (GET, POST), `/v1/keys/:id` (DELETE), `/ui` and `/ui/*` (GET). Login route MUST NOT require auth. Verify: `cargo test --workspace` passes, all routes respond.
- [x] 10.2 Wire `AuthManager` into `AppState`, initialize on startup with config + SQLite keys. Pass to auth middleware. Verify: gateway starts, auth works for both config and dynamic keys.
- [x] 10.3 Update CORS to allow the playground origin if needed. Verify: playground can make API calls without CORS errors.

## 11. Integration Verification

- [x] 11.1 End-to-end smoke test: start gateway, create user via API, login, create API key, send chat request with key, verify streaming response and usage headers. Verify: full flow works.
- [x] 11.2 Run `mise run check` (fmt + lint + full test suite). Verify: zero failures.
