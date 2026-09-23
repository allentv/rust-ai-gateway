## Context

The gateway currently authenticates requests via API keys only. SSO/OIDC/SAML is specified but not implemented for user-level auth. The `persistence-layer` change provides the database abstraction (PostgreSQL/SQLite/MySQL) and migration framework. The `api-key-management` change adds hashed key storage. This change adds the user model, password-based auth, invitation flow, and SSO migration on top of the persistence layer.

## Goals / Non-Goals

**Goals:**
- First admin bootstrap via CLI so the gateway is usable without any IdP.
- User CRUD API for admin-managed user lifecycle.
- Invitation flow with token-based password setup.
- Password-based login as the non-SSO auth path for enterprise evaluation.
- SSO migration that merges existing users by email on first SSO login.
- Session tokens (JWT) as the auth credential for password-based users.

**Non-Goals:**
- Self-registration (users sign up without admin invite) — out of scope for enterprise-first model.
- Multi-factor authentication — can be added later via the same user store.
- Email delivery implementation — the gateway defines the invitation API and token; actual email sending is a deployment concern (SMTP config or external service).
- Password reset flow — users can be re-invited or admin can reset; full reset flow is a follow-up.
- Audit logging of user management actions — covered by the enterprise-features audit spec.

## Decisions

### 1. Password hashing: bcrypt with configurable cost

**Decision**: Use bcrypt with a configurable cost factor (default 12).

**Alternatives considered**:
- Argon2id — more memory-hard, but bcrypt is battle-tested in Rust via `bcrypt` crate and sufficient for gateway-scale user counts (hundreds, not millions).
- scrypt — good, but less standard in the Rust ecosystem.

**Rationale**: Bcrypt is the boring choice. The user store handles hundreds of users, not password cracking at scale. Cost factor is configurable for environments with different security requirements.

### 2. Session tokens: JWT with short expiry

**Decision**: Issue JWTs with user ID, role, and expiry. Default 24h expiry, configurable.

**Alternatives considered**:
- Opaque tokens with server-side session table — more control but adds a query per request.
- Refresh tokens — adds complexity; 24h expiry is sufficient for gateway admin sessions.

**Rationale**: JWTs are stateless — no extra DB query on every authenticated request. The gateway already validates tokens (API keys, SSO tokens); JWTs fit the same pattern. The user store only needs to be consulted for user CRUD, not per-request auth.

### 3. Invitation tokens: cryptographically random, stored hashed

**Decision**: Generate 32-byte random tokens, store SHA-256 hashes in the `invitations` table. Tokens are URL-safe base64 encoded.

**Alternatives considered**:
- UUID-based tokens — less entropy, predictable format.
- JWT-based invitation tokens — overengineered; the token is a single-use bearer credential.

**Rationale**: Hashing the token means a database breach doesn't expose valid invitation links. The token is high-entropy and single-use, matching the API key hashing pattern already established.

### 4. SSO merge strategy: email matching with merge-on-first-login

**Decision**: On first SSO login, match by email (case-insensitive). If matched, link SSO subject to existing user. If no match, create new SSO-only user. Password auth is disabled org-wide after SSO is enabled.

**Alternatives considered**:
- Manual merge UI — admin links users manually. More control but adds friction during trial.
- No merge, clean cutover — simpler but loses existing user history and forces re-provisioning.

**Rationale**: Email matching is the natural identity bridge. Enterprise trials start with password users, then add SSO — the same people should keep their roles and history. Disabling password org-wide after SSO is enabled prevents dual-auth confusion and ensures SSO is the single source of truth.

### 5. User table schema

```sql
CREATE TABLE users (
    id TEXT PRIMARY KEY,              -- uuid
    email TEXT NOT NULL UNIQUE,       -- case-insensitive via application
    password_hash TEXT,               -- bcrypt hash, null for SSO-only users
    display_name TEXT NOT NULL,
    role TEXT NOT NULL DEFAULT 'member',  -- admin, team-lead, member, viewer
    auth_method TEXT NOT NULL,        -- 'password', 'sso', 'merged'
    sso_subject TEXT,                 -- OIDC sub / SAML subject, null for password users
    sso_idp TEXT,                     -- identity provider name
    team_ids TEXT NOT NULL DEFAULT '[]',  -- JSON array of team IDs
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL,
    deactivated_at TEXT               -- null if active
);

CREATE TABLE invitations (
    id TEXT PRIMARY KEY,
    email TEXT NOT NULL,
    role TEXT NOT NULL,
    team_ids TEXT NOT NULL DEFAULT '[]',
    token_hash TEXT NOT NULL,         -- SHA-256 of the invitation token
    expires_at TEXT NOT NULL,
    accepted_at TEXT,                 -- null if pending
    created_at TEXT NOT NULL
);
```

### 6. Auth middleware: multi-strategy resolution

**Decision**: The auth middleware attempts credential resolution in order: (1) API key, (2) session token (JWT), (3) SSO token. First successful match wins.

**Alternatives considered**:
- Separate middleware per auth type — more modular but adds complexity to the router.
- Single auth type per deployment — simpler but prevents the evaluation → production transition.

**Rationale**: The evaluation flow requires all three to coexist: API keys for existing integrations, session tokens for the admin UI, SSO for production. The middleware tries each in sequence; this is cheap (no DB hit for API key or JWT validation) and keeps the router simple.

## Risks / Trade-offs

- **Email delivery is out of scope** → The gateway generates invitation tokens and returns them in the API response. Delivery is the caller's responsibility (hosted platform, admin UI, CLI). The gateway ships with no SMTP config, no email templates, and no mail dependencies. Mitigation: None needed — this is a deliberate simplicity boundary.

- **Password auth disabled org-wide on SSO enablement** → If SSO misconfiguration occurs, all users are locked out. Mitigation: The SSO enablement requires valid SSO config (issuer URL, client ID) before disabling password auth. A health check validates SSO connectivity before cutover.

- **Case-insensitive email uniqueness** → Different databases handle case sensitivity differently. Mitigation: Application-level normalization (lowercase on storage and lookup) regardless of database collation.

- **JWT secret rotation** → If the JWT signing key rotates, existing tokens become invalid. Mitigation: Configurable JWT secret with documented rotation procedure; short expiry (24h) limits blast radius.

## Migration Plan

- The `users` and `invitations` tables are created by the persistence-layer migration framework.
- No data migration needed — this is a new table.
- The `tributary bootstrap` command is the entry point for first-time deployment.
- Existing deployments with `auth.api_keys` in config continue to work via the api-key-management migration. User management is additive.

## Open Questions

- Should the gateway support password complexity rules beyond minimum length (e.g., require uppercase + digit)? Current spec says minimum 8 characters only.
- Should invitation expiry be per-invitation configurable, or only globally configurable?
