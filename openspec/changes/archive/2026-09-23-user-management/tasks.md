## 1. User Store Foundation

- [ ] 1.1 Create `gateway-core/src/user_store.rs` with `User` and `Invitation` structs matching the design schema. Verify: module compiles, structs derive Serialize/Deserialize/Clone.
- [ ] 1.2 Add `users` and `invitations` table migrations to `gateway-core/src/storage/`. Verify: migration runs against SQLite in tests.
- [ ] 1.3 Implement `UserStore` trait with CRUD methods: `create_user`, `get_user`, `list_users`, `update_user`, `deactivate_user`. Verify: unit tests pass for each method against SQLite.
- [ ] 1.4 Implement `InvitationStore` trait: `create_invitation`, `get_invitation_by_token_hash`, `accept_invitation`, `list_pending_invitations`. Verify: unit tests pass for invitation lifecycle.
- [ ] 1.5 Add `UserStore` and `InvitationStore` to `AppState` in `gateway-api/src/lib.rs` and initialize in `main.rs`. Verify: gateway starts without errors.

## 2. Password Auth

- [ ] 2.1 Implement password hashing (bcrypt) and verification in `gateway-core/src/auth/password.rs`. Verify: roundtrip test — hash password, verify matches, reject wrong password.
- [ ] 2.2 Implement JWT session token generation and validation. Verify: roundtrip test — generate token, validate claims, reject expired token.
- [ ] 2.3 Create `POST /v1/auth/login` handler in `gateway-api/src/handlers/auth.rs`. Verify: login with valid credentials returns token; invalid credentials return 401; deactivated user returns 401.
- [ ] 2.4 Add rate limiting to login endpoint (5 attempts/min per IP). Verify: 6th attempt within 1 minute returns 429.
- [ ] 2.5 Update auth middleware to accept session tokens as alternative to API keys. Verify: request with valid session token is authorized; request with expired token returns 401.

## 3. First Admin Bootstrap

- [ ] 3.1 Add `bootstrap` subcommand to `gateway-cli/src/commands/` that accepts `--email` and prompts for password. Verify: `tributary bootstrap --email admin@example.com` creates admin user in database.
- [ ] 3.2 Add guard: bootstrap rejects if any user with role `admin` already exists. Verify: running bootstrap twice returns error on second invocation.
- [ ] 3.3 Enforce minimum password length (8 chars) in bootstrap. Verify: short password is rejected with error message.

## 4. User CRUD API

- [ ] 4.1 Create `POST /v1/users` handler — admin creates user, sends invitation. Verify: returns user object with status `invited`; non-admin returns 403.
- [ ] 4.2 Create `GET /v1/users` handler — admin lists all active users. Verify: returns array of users without password hashes.
- [ ] 4.3 Create `GET /v1/users/:id` handler — admin gets user details. Verify: returns user object; non-existent ID returns 404.
- [ ] 4.4 Create `PATCH /v1/users/:id` handler — admin updates display_name, role, team_ids. Verify: fields update correctly; invalid role returns 400.
- [ ] 4.5 Create `DELETE /v1/users/:id` handler — admin soft-deletes user. Verify: user has `deactivated_at` set; deactivated user cannot log in.
- [ ] 4.6 Enforce unique email constraint (case-insensitive). Verify: creating user with duplicate email (different case) returns 409.

## 5. Invitation Flow

- [ ] 5.1 Create `POST /v1/invitations` handler — admin creates invitation, gateway returns token in response (no email sent). Verify: returns invitation object with token; duplicate pending invitation returns 409.
- [ ] 5.2 Create `POST /v1/invitations/:token/accept` handler — user sets password. Verify: accepting invitation activates user, stores password hash, marks invitation accepted.
- [ ] 5.3 Enforce invitation expiry (7 days default). Verify: expired token returns 410 Gone.
- [ ] 5.4 Enforce single-use tokens. Verify: accepting same token twice returns 404.
- [ ] 5.5 Add config fields: `auth.password.session_expiry`, `auth.password.bcrypt_cost`, `auth.password.invitation_expiry_days`. Verify: config validates and defaults apply.

## 6. SSO Migration

- [ ] 6.1 Implement email-match merge logic: on SSO login, look up existing user by email. Verify: matching user gets SSO subject linked, auth_method set to `merged`, role/team preserved.
- [ ] 6.2 Implement SSO new-user creation: no email match creates SSO-only user. Verify: new user created with SSO attributes, auth_method `sso`.
- [ ] 6.3 Disable password login when SSO is enabled. Verify: `POST /v1/auth/login` returns 403 when SSO config is present.
- [ ] 6.4 Update `enterprise-features` spec delta to reference SSO migration merge. Verify: spec is consistent with user-management spec.

## 7. Verification

- [ ] 7.1 End-to-end smoke test: bootstrap admin → login → create user → invite → accept → list users. Verify: full flow works against SQLite.
- [ ] 7.2 Run `mise run check` (lint + fmt + test). Verify: all existing tests pass, new tests pass.
- [ ] 7.3 Verify config-based `auth.api_keys` migration still works alongside new user management. Verify: existing API key auth is unaffected.
