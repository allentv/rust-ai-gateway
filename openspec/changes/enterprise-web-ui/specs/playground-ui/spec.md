# Playground UI — enterprise extensions

## ADDED Requirements

### Requirement: SSO login
- When the gateway reports SSO enabled, the login screen MUST offer an SSO sign-in path alongside any password form.
- The SSO sign-in MUST send the browser through the gateway's authorization endpoint (`GET /v1/sso/login`) and complete on the gateway callback (`GET /v1/sso/callback`), storing the returned local JWT.
- When the gateway has password authentication disabled (`password_auth_disabled`), the login screen MUST NOT render a password form and MUST present only the SSO path.
- When SSO is not enabled, the login screen MUST behave exactly as before (password form only).
- Login failures (IdP error, rejected token) MUST surface a readable error on the login screen and MUST NOT leave a partial session behind.

#### Scenario: SSO-enabled login
- **WHEN** a user opens the login screen while SSO is enabled and clicks "Sign in with SSO"
- **THEN** the browser is redirected to the IdP authorization URL from `GET /v1/sso/login` and, after successful authentication, the callback response token is stored and the user lands authenticated in the UI

#### Scenario: SSO-only deployment
- **WHEN** the gateway runs with password auth disabled and a user opens the login screen
- **THEN** only the SSO sign-in path is offered (no password form)

#### Scenario: SSO failure surfaces error
- **WHEN** the SSO callback completes with an error (e.g. token rejected)
- **THEN** the login screen shows the error message and no token is stored

### Requirement: Session handling
- The UI MUST store and read the session token through a single session helper (no scattered direct storage access).
- The UI MUST proactively end sessions: when the stored token's `exp` is in the past, the UI MUST clear it and return the user to the login screen instead of issuing doomed requests.
- When any authenticated API call returns 401, the UI MUST clear the session and redirect to the login screen.
- Session state MUST survive ordinary page reloads while the token is valid.

#### Scenario: Expired token proactively cleared
- **WHEN** a user with an expired stored token navigates within the UI
- **THEN** the token is cleared and the login screen is shown without a failed API round-trip

#### Scenario: 401 anywhere ends the session
- **WHEN** an API call returns 401 while the user is authenticated
- **THEN** the session is cleared and the user is redirected to the login screen

#### Scenario: Valid session survives reload
- **WHEN** a user reloads the page while holding a valid token
- **THEN** the user remains authenticated

### Requirement: Audit log viewer
- The UI MUST provide an audit log screen listing audit records (request ID, timestamp, user, key, provider, model, tokens, cost, latency, status, error) newest first.
- The viewer MUST support filters: time range, user, key, provider, and HTTP status.
- The viewer MUST support pagination over the full result set (not just the first page).
- The viewer MUST provide export of the currently filtered view as JSON and CSV via the gateway export endpoint.
- The audit screen MUST be restricted to roles permitted by the gateway's RBAC for audit access (enforced server-side; the UI hides the entry point when the role cannot access it).

#### Scenario: Filtered audit query
- **WHEN** an operator filters audit logs by provider=openai and status=500
- **THEN** the list shows only matching records, newest first

#### Scenario: Export filtered view
- **WHEN** an operator clicks CSV export with active filters
- **THEN** the browser downloads a CSV containing exactly the filtered records

#### Scenario: Pagination
- **WHEN** the result set exceeds one page
- **THEN** the operator can page through all records

## MODIFIED Requirements

### Requirement: API key management panel
- The key management panel MUST display a list of all API keys with: name, key prefix (first 8 chars + `...`), creation date, revocation state, team, budget summary, expiry, and tokens-per-minute where set.
- The "Create Key" form MUST support optional enterprise fields: team, monthly budget (max cost, max tokens, max requests), expiry timestamp, and tokens-per-minute, sent on `POST /v1/keys`.
- Keys MUST be editable after creation: team, budget, expiry, and tokens-per-minute are updatable via `PUT /v1/keys/:id` without recreating the key.
- Unset enterprise fields MUST render as "none" (not zeros) and MUST be omitted from API payloads when not provided.
- All previously specified panel behavior (name-only creation, one-time full-key reveal with copy, revoke with confirmation) remains unchanged.

#### Scenario: List keys
- **WHEN** the user opens the key management panel
- **THEN** all API keys are displayed with metadata, including enterprise fields where set

#### Scenario: Create key
- **WHEN** the user enters a name and clicks "Create Key"
- **THEN** a new API key is created and the full key is shown once with a copy button

#### Scenario: Revoke key
- **WHEN** the user clicks "Revoke" on a key and confirms
- **THEN** the key is deleted and no longer accepted for authentication

#### Scenario: Key usage stats
- **WHEN** the user views the key list
- **THEN** each key shows request count and total token count

#### Scenario: Create key with budget
- **WHEN** a user creates a key with team "platform" and monthly max cost 10 USD
- **THEN** the key is created with `team: "platform"` and `budget.max_cost_micros` set, and both render in the key list

#### Scenario: Edit key expiry
- **WHEN** an operator sets an expiry on an existing key
- **THEN** `PUT /v1/keys/:id` updates the key and the list shows the new expiry

#### Scenario: Omit unset fields
- **WHEN** a user creates a key without enterprise fields
- **THEN** the request payload contains none of team/budget/expires_at/tokens_per_minute and the key validates as before
