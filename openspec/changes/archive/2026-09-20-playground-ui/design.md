## Context

The gateway currently serves an HTTP API with config-file-based API keys and SQLite persistence. No web UI exists. Customer demos next week need a visual chat playground and a way for customer org users to self-serve API keys with simple accounts.

Key existing pieces:
- `gateway-core/src/storage/` — SQLite backend with sqlx, migrations, pool
- `gateway-api/src/middleware.rs` — auth middleware validates against config keys
- `gateway-api/src/router.rs` — axum router with `/v1/*` routes
- `gateway-config/src/schema.rs` — `AuthConfig` with `api_keys: Vec<String>`
- `crates/gateway-cli/src/` — CLI with config/cache/status commands

## Goals / Non-Goals

**Goals:**
- Embedded web playground served at `/ui` from the gateway binary
- Simple local user accounts (username, email, bcrypt password) in SQLite
- Login flow with bearer token session
- API key CRUD backed by SQLite
- Default admin user on first startup
- Customer org users can create accounts, get API keys, and use the chat UI

**Non-Goals:**
- SSO/OIDC (separate spec, deferred)
- RBAC (all users are `member`; admin is only for user management)
- Team management, virtual keys, audit logs
- Usage dashboards, cost dashboards
- Password reset flow (demo scope — admin creates accounts)

## Decisions

### 1. Embedded static files via `include_str!` / `include_bytes!`
Use `rust-embed` or `include_dir` crate to embed the playground HTML/JS/CSS into the binary. Serve via axum's `ServeDir` or a custom handler. No external file system dependency.

**Alternative considered:** Separate static file server — rejected because it adds deployment complexity for demos.

### 2. SQLite tables for users and API keys
Two new tables in the existing SQLite database:

```sql
CREATE TABLE users (
    id TEXT PRIMARY KEY,
    username TEXT UNIQUE NOT NULL,
    email TEXT UNIQUE NOT NULL,
    password_hash TEXT NOT NULL,
    role TEXT NOT NULL DEFAULT 'member',
    created_at TEXT NOT NULL,
    last_login_at TEXT
);

CREATE TABLE api_keys (
    id TEXT PRIMARY KEY,
    user_id TEXT,
    name TEXT NOT NULL,
    key_hash TEXT NOT NULL,
    prefix TEXT NOT NULL,
    created_at TEXT NOT NULL,
    last_used_at TEXT,
    request_count INTEGER DEFAULT 0,
    token_count INTEGER DEFAULT 0,
    revoked INTEGER DEFAULT 0,
    FOREIGN KEY (user_id) REFERENCES users(id)
);
```

Keys are stored as SHA-256 hashes; prefix is first 8 chars of the plaintext key shown at creation.

### 3. Session tokens via simple JWT
Use `jsonwebtoken` crate for session tokens. Claims: `sub` (user_id), `role`, `exp`. Secret from config or auto-generated at startup. Tokens expire in 24h (configurable).

**Alternative considered:** Opaque session tokens with server-side storage — rejected because JWT is stateless and simpler for demo scope.

### 4. Auth middleware dual-mode
The auth middleware loads keys from both config file and database. On startup, it reads all non-revoked keys from SQLite and merges with config keys. A background task refreshes the key cache every 30s.

Config-file keys are prefixed `config-` in the cache to distinguish them. Dynamic keys are prefixed with their stored prefix (e.g., `sk-xxxxxx`).

### 5. Default admin bootstrap
On startup, if the `users` table is empty, create `admin`/`changeme` with role `admin`. Log a warning. The admin user can create other users via `POST /v1/users`.

### 6. Password hashing
Use `bcrypt` crate with cost factor 12. Hash on creation, verify on login. No plain text anywhere.

### 7. Playground architecture
Single `index.html` with inline CSS and JS (or bundled into a few files). Uses `fetch()` for API calls, `EventSource` or manual SSE parsing for streaming. No build toolchain — plain HTML/JS for simplicity and fast iteration.

Components:
- Login page (`/ui/login`)
- Chat playground (main view)
- Key management panel (sidebar or modal)
- User list (admin only, modal)

## Risks / Trade-offs

- **JWT secret rotation**: Not implemented — demo scope. If the gateway restarts, existing tokens become invalid. Acceptable for demos.
- **No password reset**: Admin creates accounts. Fine for demo; real product needs reset flow.
- **No rate limiting on login**: Brute force possible. Demo scope — acceptable.
- **Embedded files increase binary size**: ~50-100KB for the playground HTML/JS/CSS. Negligible.
