# Enterprise Web UI (Phase 2)

## Why

Phase 1 shipped the enterprise backends (SSO login endpoints, virtual keys with team/budget/expiry/TPM, audit log query/export, role assignment), but the embedded playground UI predates them: login is password-only against `POST /v1/auth/login`, the key panel knows nothing of budgets or teams, and audit logs are only reachable via raw HTTP. Enterprise deployments that enable SSO cannot authenticate to the UI at all (`password_auth_disabled` makes the current login screen a dead end), and operators have no UI for budget or audit visibility.

## What Changes

- **SSO login in the web UI**: when the gateway has SSO enabled, the login screen offers SSO sign-in (authorization redirect via `GET /v1/sso/login`, callback handled by `GET /v1/sso/callback` returning a local JWT). Password login stays available only when the gateway still accepts it; when `password_auth_disabled`, the SSO path is the only path and the password form is hidden.
- **Session handling hardening**: stop treating the token as opaque localStorage state — expiring sessions logged out proactively (decode `exp`, clear on expiry), 401 responses from any API call clear the token and redirect to login, and the SSO callback token is stored through the same single helper.
- **Virtual key enterprise fields**: the key panel's create/edit forms gain team, monthly budget (cost/tokens/requests), expiry, and tokens-per-minute fields, mapped to the Phase 1 `POST /v1/keys` / `PUT /v1/keys/:id` payloads; the key list displays them.
- **Audit log viewer**: new UI screen backed by `GET /v1/audit` with filters (time range, user, key, provider, status), pagination, and JSON/CSV export via `GET /v1/audit/export`.
- **Deferred**: full team management UI — Phase 1 shipped no teams API (only `users.team_ids` + role assignment), so there is nothing to manage teams against; revisit when a teams API exists.
- No backend changes; every endpoint consumed already exists on `feat/enterprise-phase1`.

## Capabilities

### New Capabilities
- (none — all UI behavior extends the existing embedded playground)

### Modified Capabilities
- `playground-ui`: ADDED requirements for SSO login flow, session handling, and an audit log viewer; MODIFIED requirement for the API key management panel (enterprise fields on create/edit/list alongside the rate-limit/metadata work in flight in `playground-ui-enhancements`).

## Impact

- **Code**: `crates/gateway-api/src/ui/src/` — `auth.ts` (session helpers), `main.tsx` (Login screen + routing), `keys.tsx` (enterprise fields), new `audit.tsx`; UI rebuild via `pnpm build` (dist/ is embedded in the binary).
- **APIs consumed** (all existing): `GET /v1/sso/login`, `GET /v1/sso/callback`, `POST /v1/auth/login`, `GET /v1/audit`, `GET /v1/audit/export`, `GET/POST /v1/keys`, `PUT /v1/keys/:id`.
- **Dependencies**: none new (Preact + Vite stack unchanged).
- **Interaction with `playground-ui-enhancements`**: both changes carry deltas on `playground-ui` (theirs: rate limits/metadata/usage history; ours: team/budget/expiry/TPM fields, SSO, audit). Additive and field-disjoint; merge order at archive time is free.
