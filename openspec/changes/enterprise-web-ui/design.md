# Design — Enterprise Web UI (Phase 2)

## Context

The embedded Preact+Vite UI (`crates/gateway-api/src/ui/src/`, ~780 lines) predates Phase 1. Login is a password form posting to `POST /v1/auth/login`; the token lives in bare localStorage accessed from `auth.ts`, `api.ts`, and `main.tsx` independently. The key panel creates keys with label+metadata only. There is no audit screen, no SSO affordance, and no UI test infrastructure (Vite build only).

Phase 1 shipped the backends this UI needs: `GET /v1/sso/login` → `{authorization_url, state}`, `GET /v1/sso/callback?code=` → `{token, role, user}` (server-side code exchange using `config.auth.sso.redirect_uri`/`client_secret`), `GET /v1/audit` + `?format=json|csv` export, and `PUT /v1/keys/:id` with team/budget/expiry/TPM. No backend change is required or planned for this change.

## Goals / Non-Goals

**Goals:**
- SSO sign-in from the browser for OIDC deployments, including SSO-only (password-disabled) gateways
- One session helper with proactive expiry and global 401 handling
- Enterprise key fields (team/budget/expiry/TPM) in the key panel
- Audit log viewing/filtering/pagination/export in the UI

**Non-Goals:**
- Team management UI — no teams API exists (Phase 1 shipped `users.team_ids` + role assignment only); revisit with a future teams API change
- Browser flow for SAML ACS — Phase 1's `POST /saml/acs` returns JSON, which cannot be intercepted by a same-tab SPA redirect; SAML users authenticate via bearer token or a future backend affordance (HTML-redirect capability on ACS). OIDC only in this change
- Backend/API changes of any kind
- Dark mode, dashboards, API explorer — tracked in `playground-ui-enhancements`

## Decisions

### 1. SSO flow goes through gateway endpoints, not direct IdP URLs
The UI fetches `GET /v1/sso/login` and top-level-navigates to the returned `authorization_url`. The IdP redirects the browser to the configured `auth.sso.redirect_uri`, which deployments point at a new UI route (`/ui/sso-callback?code=...`). That route then **fetches** `GET /v1/sso/callback?code=...` (same-origin; the gateway exchanges the code server-side using its client_secret) and stores the returned token via the session helper.
- *Why*: the client_secret never reaches the browser; the UI needs zero knowledge of IdP endpoints; `redirect_uri` stays a server config value that deployments align with the UI route.
- *Alternative*: make the gateway callback itself redirect to `/ui` on browser navigations — rejected: requires a backend change this change explicitly excludes.
- *Constraint carried into tasks*: `auth.sso.redirect_uri` must be documented as `https://<gateway>/ui/sso-callback` for UI login to work.

### 2. Session state consolidates into `auth.ts`
One helper owns token read/write/clear plus `exp` decoding (already partially present in `decodeJwt`). `apiFetch` gains a response hook: any 401 clears the session and dispatches a navigation event to login. A tiny `isTokenExpired()` check gates app entry on load.
- *Why*: three files touch localStorage today; scattered access is exactly the "localStorage token, revisit per security review" debt the archived Phase 2 note called out.
- *Alternative*: httpOnly cookie sessions — rejected: requires backend auth changes (out of scope) and contradicts the existing bearer-token API.

### 3. Key fields extend the existing panel, omit-unset semantics
`keys.tsx` gains a collapsible "enterprise fields" section on create and per-key edit, mapping to `team`, `budget.{max_cost_micros,max_tokens,max_requests}`, `expires_at`, `tokens_per_minute`. Cost is entered in USD (or major currency unit) and converted to micros on submit; payloads include only fields the user filled. Edit issues `PUT /v1/keys/:id` with changed fields only.
- *Why*: matches Phase 1 request shapes exactly; omit-unset preserves the spec's "unset fields are unenforced" semantics.
- *Coordination*: `playground-ui-enhancements` adds rate-limit/metadata fields to the same panel — field-disjoint, additive; whichever archives second reconciles the merged form layout.

### 4. Audit viewer is a first-class route with role-aware entry
New `audit.tsx` at `/audit`, calling `GET /v1/audit` with filter query params and `?offset` pagination; export buttons hit `GET /v1/audit/export?format=`. The nav entry renders only for roles the RBAC map allows to read audit (admin, team-lead); export is shown for admin only — server-side RBAC remains the enforcement, UI hiding is courtesy.
- *Why*: RBAC already rejects forbidden roles server-side; hiding avoids dead-end screens without duplicating enforcement logic.

### 5. Testing: vitest for logic, browser smoke for flows
Introduce minimal vitest coverage for the session helper (expiry math, 401 hook) and payload-building helpers (omit-unset, USD→micros). Redirect flows (SSO login, callback route) are verified by a manual browser smoke pass against a local gateway — the repo has no browser-test harness and building one is out of scope.
- *Why*: pure logic is unit-testable cheaply; SSO redirect flows need a live IdP/gateway pair that CI lacks (same reason the archived change deferred live-IdP tests).

## Risks / Trade-offs

- [redirect_uri misconfiguration breaks UI SSO silently (IdP redirects to a route that doesn't exist)] → Document `https://<gateway>/ui/sso-callback` as the required value; the login screen surfaces callback fetch failures with the gateway error message.
- [Token still in localStorage — XSS can steal it] → Consolidation + 401/expiry hygiene reduces blast radius but does not eliminate it; httpOnly-cookie migration is explicitly future work requiring backend changes.
- [Delta overlap with `playground-ui-enhancements` on the key panel] → Fields are disjoint (enterprise vs rate-limit/metadata); merge at archive time reconciles form layout only.
- [SAML-only deployments get no UI login] → Documented non-goal; ACS JSON response is a Phase 1 constraint, noted for a future backend affordance.

## Migration Plan

Pure frontend: ship inside the binary via existing `rust_embed` pipeline (`pnpm build` → `dist/`). No config, storage, or API migrations. Rollback = previous binary. Deployments wanting UI SSO set `auth.sso.redirect_uri` to the UI callback route (config-only, additive).

## Open Questions

- Should the audit export buttons respect a row cap warning when the filtered set exceeds the endpoint's 1000-row clamp? (Spec says "currently filtered view"; clamping is server-side. Answerable during implementation without changing the spec — default: show the server-returned count and note the clamp.)
