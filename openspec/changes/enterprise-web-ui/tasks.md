# Enterprise Web UI — Tasks

## 1. Session foundation

- [ ] 1.1 Consolidate token access into `auth.ts` session helpers (get/set/clear/isTokenExpired) and migrate all direct localStorage access in `api.ts`/`main.tsx`; verify with `pnpm build` clean and no remaining direct `localStorage` references outside `auth.ts` (`grep -rn localStorage src/` shows only auth.ts)
- [ ] 1.2 Add 401 handling to `apiFetch`: any 401 clears the session and navigates to login; verify with a vitest unit test simulating a 401 response
- [ ] 1.3 Add proactive expiry gate on app entry (expired token → clear + login screen); verify with vitest expiry-math tests (valid, expired, malformed token)
- [ ] 1.4 Set up vitest in `crates/gateway-api/src/ui` and verify `pnpm test` runs green

## 2. SSO login

- [ ] 2.1 Add `GET /v1/sso/login` fetch + "Sign in with SSO" button on the login screen (shown when the gateway has SSO enabled); verify button appears against a local gateway with `auth.sso.enabled: true` and navigates to the returned authorization URL
- [ ] 2.2 Add the `/ui/sso-callback` route: read `code`/`state` params, fetch `GET /v1/sso/callback?code=`, store token via session helper, navigate home; verify end-to-end browser login against a local OIDC provider (or mock IdP) lands authenticated
- [ ] 2.3 SSO-only mode: when the gateway reports password auth disabled, hide the password form entirely; verify against a local gateway with `password_auth_disabled: true`
- [ ] 2.4 SSO failure surfacing: callback fetch errors render on the login screen with no token stored; verify with vitest (mock failed callback response) and one manual failure case
- [ ] 2.5 Document `auth.sso.redirect_uri: https://<gateway>/ui/sso-callback` requirement (example.yaml comment or config docs); verify the doc edit renders in the shipped config example

## 3. Virtual key enterprise fields

- [ ] 3.1 Extend the create-key form with optional team / budget (max cost USD, max tokens, max requests) / expiry / tokens-per-minute fields; verify a created key round-trips through GET /v1/keys with all fields set (budget converted to micros)
- [ ] 3.2 Omit-unset payload building: empty fields omitted from POST /v1/keys; verify with vitest payload-builder tests (all set, none set, partial)
- [ ] 3.3 Key list rendering: team, budget summary, expiry, TPM columns with "none" for unset; verify against keys created with and without enterprise fields
- [ ] 3.4 Per-key edit via PUT /v1/keys/:id (change team/budget/expiry/TPM without recreating); verify an edited key reflects changes in the list and persists after reload

## 4. Audit log viewer

- [ ] 4.1 Add `audit.tsx` screen at `/audit` listing records newest first from GET /v1/audit; verify against a gateway with seeded audit rows (chat traffic)
- [ ] 4.2 Filters (time range, user, key, provider, status) wired to query params; verify filtered results match server data for each filter independently
- [ ] 4.3 Pagination via offset; verify paging through a result set larger than one page shows all records exactly once
- [ ] 4.4 JSON/CSV export buttons hitting GET /v1/audit/export with active filters; verify downloads contain exactly the filtered rows and valid CSV/JSON
- [ ] 4.5 Role-aware nav entry (audit hidden for roles without read access, export admin-only); verify UI hides entry for a viewer-role token while the API still enforces RBAC

## 5. Integration verification

- [ ] 5.1 Full UI build into the binary: `pnpm build` + `cargo build -p gateway-api`; verify the gateway serves the new screens at /ui from the built binary
- [ ] 5.2 vitest suite green (`pnpm test`) and existing workspace untouched: `cargo test --workspace` still passes (UI build artifact only)
- [ ] 5.3 Manual browser smoke pass on a local gateway: password login (enabled), SSO login (enabled), key create/edit with budget, audit filter+export, 401 redirect (revoke token server-side mid-session); record results in the change's tasks notes
- [ ] 5.4 `mise run check` green (lint + fmt + tests) before PR
