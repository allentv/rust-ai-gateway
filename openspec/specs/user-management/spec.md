# User Management

## Purpose

Provide simple local user accounts for the web playground so customer org users can log in with a username/email and password. No SSO/OIDC — just local accounts stored in SQLite.

## Requirements

### Requirement: User registration
- The gateway MUST expose `POST /v1/users` to create a user.
- The request body MUST accept: `username` (required, unique), `email` (required, unique), `password` (required, min 8 chars).
- The response MUST return the created user (id, username, email, created_at) WITHOUT the password.
- A default role of `member` MUST be assigned to new users.

#### Scenario: Create user
- **WHEN** `POST /v1/users` is called with valid username, email, and password
- **THEN** a user is created and returned with id, username, email, created_at

#### Scenario: Duplicate username
- **WHEN** `POST /v1/users` is called with an existing username
- **THEN** the response returns `409 Conflict` with error message

#### Scenario: Duplicate email
- **WHEN** `POST /v1/users` is called with an existing email
- **THEN** the response returns `409 Conflict` with error message

#### Scenario: Short password
- **WHEN** `POST /v1/users` is called with a password shorter than 8 characters
- **THEN** the response returns `400 Bad Request` with validation error

### Requirement: User login
- The gateway MUST expose `POST /v1/auth/login` to authenticate a user.
- The request body MUST accept: `username` (or email) and `password`.
- On success, the response MUST return a session token (JWT or opaque bearer token) and user info.
- The token MUST expire after a configurable duration (default: 24 hours).
- Failed login MUST return `401 Unauthorized`.

#### Scenario: Successful login with username
- **WHEN** `POST /v1/auth/login` is called with valid username and password
- **THEN** a session token and user info are returned

#### Scenario: Successful login with email
- **WHEN** `POST /v1/auth/login` is called with valid email and password
- **THEN** a session token and user info are returned

#### Scenario: Invalid credentials
- **WHEN** `POST /v1/auth/login` is called with wrong password
- **THEN** `401 Unauthorized` is returned

### Requirement: User listing
- The gateway MUST expose `GET /v1/users` to list all users.
- The response MUST include: id, username, email, role, created_at, last_login_at.
- Password hashes MUST NOT be returned.

#### Scenario: List users
- **WHEN** `GET /v1/users` is called
- **THEN** all users are returned with metadata

### Requirement: Default admin user
- On first startup (no users in database), the gateway MUST create a default admin user.
- Default credentials: `admin` / `changeme`.
- The gateway MUST log a warning on startup if the default password is still in use.
- The admin user MUST have role `admin`.

#### Scenario: First startup creates admin
- **WHEN** the gateway starts with an empty user table
- **THEN** a default admin user is created with username `admin` and password `changeme`

#### Scenario: Default password warning
- **WHEN** the gateway starts and the default admin password is unchanged
- **THEN** a warning is logged: "Default admin password is in use. Change it immediately."

### Requirement: Password hashing
- Passwords MUST be hashed using bcrypt (cost factor ≥ 10).
- Plain text passwords MUST NOT be stored in the database.
- Plain text passwords MUST NOT be returned in any API response.

#### Scenario: Password stored hashed
- **WHEN** a user is created
- **THEN** the database stores a bcrypt hash, not the plain text

#### Scenario: Password never leaked
- **WHEN** any user-related endpoint returns data
- **THEN** no password or password hash is included in the response

### Requirement: Playground login page
- The playground MUST redirect to `/ui/login` if no valid session token exists.
- The login page MUST provide username/email and password fields.
- On successful login, the token MUST be stored in localStorage and the user redirected to the playground.
- A logout button MUST clear the token and redirect to `/ui/login`.

#### Scenario: Unauthenticated access
- **WHEN** a user navigates to `/ui` without a session token
- **THEN** the browser redirects to `/ui/login`

#### Scenario: Login flow
- **WHEN** the user enters credentials and clicks login
- **THEN** the token is stored and the user sees the chat playground

#### Scenario: Logout
- **WHEN** the user clicks logout
- **THEN** the token is cleared and the user is redirected to `/ui/login`
