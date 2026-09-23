## Why

Enterprise customers evaluate the gateway in a non-SSO environment first, then transition to SSO during a trial period before committing to production. Today the gateway has no user model — users are derived entirely from SSO tokens, and the only auth mechanism is API key validation. There's no way to create the first admin user, invite team members, or manage user lifecycle without an external IdP. This blocks the enterprise evaluation flow entirely.

## What Changes

- **First admin bootstrap**: `tributary bootstrap --email <email>` CLI command creates the initial admin user with a password. Runs once on first startup; subsequent invocations rejected.
- **User CRUD API**: New endpoints for managing users — create, list, get, update, deactivate. Users have email, password hash, display name, role, team membership, and auth method (password vs SSO).
- **Invitation flow**: Admins invite users by email. The gateway generates a token-based invitation link and returns it in the API response; delivery (email, Slack, etc.) is the caller's responsibility — the gateway sends no email. Invitations expire after 7 days.
- **Password-based authentication**: Login endpoint (`POST /v1/auth/login`) that validates email + password and returns a session token. Used as fallback when SSO is not configured, and during the non-SSO evaluation phase.
- **SSO migration/merge**: When SSO is enabled, existing users with matching email addresses are linked to their SSO identity on first SSO login. Password auth is disabled for the org after SSO is enabled. Users without a matching email create new SSO-only accounts.

## Capabilities

### New Capabilities

- `user-management`: User CRUD, invitation lifecycle, password-based auth, first admin bootstrap, and SSO migration for the enterprise evaluation flow.

### Modified Capabilities

- `authentication`: Add password-based authentication as an alternative to API keys and SSO. The existing "API key validation" and "SSO/OIDC/SAML Integration" requirements remain; a new requirement adds login endpoint and session token management for password-based users.

## Impact

- New module: `gateway-core/src/user_store.rs` — user schema, CRUD operations, password hashing (bcrypt), invitation tokens.
- New module: `gateway-core/src/auth/password.rs` — password-based login, session token generation/validation.
- `gateway-api/src/handlers/` — new `users.rs` and `auth.rs` handler modules for user CRUD and login endpoints.
- `gateway-api/src/main.rs` — initialize user store at startup, add to `AppState`.
- `gateway-cli/src/commands/` — new `bootstrap` command for first admin creation.
- Config: new `auth.password` section for session token expiry, bcrypt cost, invitation expiry.
- Database: `users` table (id, email, password_hash, display_name, role, auth_method, sso_subject, team_ids, created_at, updated_at, deactivated_at) and `invitations` table (id, email, role, team_id, token, expires_at, accepted_at).
- Tests: user store CRUD, password auth, invitation lifecycle, SSO merge, bootstrap guard.
