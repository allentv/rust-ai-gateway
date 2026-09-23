# User Management

## Purpose

Manage the full user lifecycle — creation, invitation, authentication, role assignment, and SSO migration — so enterprise customers can evaluate the gateway without an IdP and transition to SSO when ready.

## Requirements

### Requirement: First admin bootstrap
- The gateway MUST provide a CLI command (`tributary bootstrap --email <email>`) that creates the initial admin user.
- The bootstrap command MUST prompt for a password interactively (no plaintext argument).
- The bootstrap command MUST be reject if an admin user already exists.
- The bootstrap command MUST create the user with the `admin` role and `password` auth method.
- The bootstrap command MUST be idempotent-safe: running it twice MUST NOT create duplicate users.

#### Scenario: Bootstrap creates first admin
- **WHEN** an operator runs `tributary bootstrap --email admin@example.com` against an empty database
- **THEN** the gateway creates a user with email `admin@example.com`, role `admin`, and auth method `password`

#### Scenario: Bootstrap rejected when admin exists
- **WHEN** an operator runs `tributary bootstrap` and a user with role `admin` already exists
- **THEN** the command exits with an error message and creates no user

#### Scenario: Bootstrap rejects weak password
- **WHEN** an operator provides a password shorter than 8 characters during bootstrap
- **THEN** the command rejects the password and prompts again

### Requirement: User CRUD API
- The gateway MUST expose `POST /v1/users` to create a user (admin only).
- The gateway MUST expose `GET /v1/users` to list all users (admin only).
- The gateway MUST expose `GET /v1/users/:id` to get a user (admin only).
- The gateway MUST expose `PATCH /v1/users/:id` to update a user (admin only).
- The gateway MUST expose `DELETE /v1/users/:id` to deactivate a user (admin only).
- User creation MUST accept: email (required, unique), display_name (required), role (required, one of: admin, team-lead, member, viewer), team_ids (optional).
- User creation MUST NOT accept a raw password — users are created via invitation or SSO.
- User update MUST allow changing: display_name, role, team_ids.
- User deactivation MUST be a soft delete (set `deactivated_at`); deactivated users MUST NOT be able to authenticate.
- The `email` field MUST be case-insensitive and unique across all active users.

#### Scenario: Admin creates user via invitation
- **WHEN** an admin sends `POST /v1/users` with `{"email": "alice@example.com", "display_name": "Alice", "role": "member", "team_ids": ["team-1"]}`
- **THEN** the gateway creates the user with status `invited` and sends an invitation email

#### Scenario: Duplicate email rejected
- **WHEN** an admin creates a user with an email that already exists (active user)
- **THEN** the gateway returns `409 Conflict`

#### Scenario: Non-admin rejected
- **WHEN** a non-admin user sends `POST /v1/users`
- **THEN** the gateway returns `403 Forbidden`

#### Scenario: List users
- **WHEN** an admin sends `GET /v1/users`
- **THEN** the gateway returns all active users with email, display_name, role, team_ids, auth_method, created_at

#### Scenario: Deactivate user
- **WHEN** an admin sends `DELETE /v1/users/:id`
- **THEN** the user is soft-deleted and future login attempts are rejected

### Requirement: User invitation flow
- The gateway MUST support inviting users by email via `POST /v1/invitations`.
- Invitation MUST accept: email (required), role (required), team_ids (optional).
- Invitation MUST generate a unique, cryptographically random token.
- Invitation MUST expire after 7 days (configurable).
- The gateway MUST expose `POST /v1/invitations/:token/accept` for invited users to set their password.
- Password acceptance MUST enforce minimum 8 characters.
- Upon acceptance, the invitation MUST be marked as accepted and the user MUST be activated.
- Invitations MUST NOT be reusable — each token can only be accepted once.
- Expired invitations MUST return `410 Gone`.

#### Scenario: Admin sends invitation
- **WHEN** an admin sends `POST /v1/invitations` with `{"email": "bob@example.com", "role": "member"}`
- **THEN** the gateway creates a pending invitation and stores the token

#### Scenario: User accepts invitation
- **WHEN** a user visits the invitation link and submits a password
- **THEN** the user account is activated with the password hash stored and the invitation is marked accepted

#### Scenario: Expired invitation rejected
- **WHEN** a user attempts to accept an invitation older than 7 days
- **THEN** the gateway returns `410 Gone`

#### Scenario: Duplicate pending invitation
- **WHEN** an admin invites a user who already has a pending (unexpired) invitation
- **THEN** the gateway returns `409 Conflict`

### Requirement: Password-based login
- The gateway MUST expose `POST /v1/auth/login` accepting `email` and `password`.
- Successful login MUST return a session token (JWT or opaque token with expiry).
- Invalid credentials MUST return `401 Unauthorized` without revealing whether the email exists.
- Deactivated users MUST NOT be able to log in.
- The login endpoint MUST be rate-limited (configurable, default: 5 attempts per minute per IP).
- Session token expiry MUST be configurable (default: 24 hours).

#### Scenario: Successful login
- **WHEN** a user sends valid email and password to `POST /v1/auth/login`
- **THEN** the gateway returns a session token with the user's role and ID

#### Scenario: Invalid password
- **WHEN** a user sends an incorrect password
- **THEN** the gateway returns `401 Unauthorized`

#### Scenario: Deactivated user login
- **WHEN** a deactivated user attempts to log in
- **THEN** the gateway returns `401 Unauthorized`

#### Scenario: Rate limit exceeded
- **WHEN** more than 5 login attempts occur from the same IP within 1 minute
- **THEN** the gateway returns `429 Too Many Requests` with `Retry-After` header

### Requirement: Session token validation
- The gateway MUST validate session tokens on protected endpoints.
- Session tokens MUST carry: user ID, role, expiry.
- Expired tokens MUST return `401 Unauthorized`.
- The auth middleware MUST accept session tokens as an alternative to API keys and SSO tokens.

#### Scenario: Valid session token
- **WHEN** a request presents a valid session token in `Authorization: Bearer <token>`
- **THEN** the request is authorized with the user's role

#### Scenario: Expired session token
- **WHEN** a request presents an expired session token
- **THEN** the gateway returns `401 Unauthorized`

### Requirement: SSO migration merge
- When SSO is enabled, the gateway MUST attempt to match incoming SSO users to existing password-based users by email.
- On first SSO login with a matching email, the SSO identity (subject, attributes) MUST be linked to the existing user record.
- After SSO is enabled, password-based login MUST be disabled for the entire organization.
- Users without a matching email MUST create new SSO-only accounts automatically.
- The merge MUST preserve the user's existing role, team membership, and created_at timestamp.
- The merge MUST NOT overwrite user-managed fields (display_name) with SSO claims unless the user has no local display_name.

#### Scenario: SSO user matches existing password user
- **WHEN** an SSO user with email `alice@example.com` logs in and a password user with that email exists
- **THEN** the SSO identity is linked to the existing user, password auth is disabled, and the user's role/team are preserved

#### Scenario: SSO user with no match creates new account
- **WHEN** an SSO user with email `charlie@example.com` logs in and no user with that email exists
- **THEN** a new SSO-only user is created with attributes from the SSO token

#### Scenario: Password auth disabled after SSO enablement
- **WHEN** SSO is enabled for an organization
- **THEN** `POST /v1/auth/login` returns `403 Forbidden` with a message directing users to SSO

#### Scenario: Merge preserves existing role
- **WHEN** a password user with role `team-lead` is merged with an SSO identity
- **THEN** the user retains the `team-lead` role after merge
