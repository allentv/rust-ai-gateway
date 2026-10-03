# Enterprise Features — Phase 1 Spec Sync

## Why

`enterprise-gateway` shipped Phase 1 with `skip_specs: true`: SSO/OIDC/SAML, virtual keys with budgets, RBAC, audit logging, alerting, and provider management are implemented, tested (900 green), and archived — but `specs/enterprise-features/spec.md` still reads as a2026-08-14 design document. Three mismatches have accumulated: requirements describe behavior that shipped differently (IdP integration scope, audit store backends, team-lead key scoping), shipped behavior is absent from the spec (SSO login endpoints, key management API, role assignment API, 429 semantics), and at least one requirement has core-only implementation (GBAC has an offline evaluation engine but no request-path enforcement). The spec must describe what the gateway actually does.

## What Changes

- **MODIFIED** `SSO/OIDC Integration`: validation semantics as shipped (bearer tokens on API requests, SAML assertion validation, 401s incl. expiry); IdP integration restated as standards-based interop (discovery/JWKS/signature/audience) with per-IdP live validation explicitly out of band (Keycloak/Azure AD tests deferred at Phase 1 archive).
- **MODIFIED** `Virtual Keys with Per-Team Budgets`: enforcement semantics as shipped — 429 with `budget_exceeded`/`rate_limit_exceeded` error types + `Retry-After`, TPM in fixed 60s windows, budgets per calendar month (UTC), expired keys treated as revoked, per-key limits seeded from stored metadata.
- **MODIFIED** `Role-Based Access Control (RBAC)`: route→role map semantics (fail-closed admin for unknown management routes; public routes exempt), enforcement scoped to user-principal (JWT/SSO) requests with API-key auth behavior unchanged; team-lead key management clarified to route-level access (per-key team restriction not enforced — claims carry no team).
- **MODIFIED** `Group-Based Access Control (GBAC)`: split shipped (evaluation engine + configuration semantics: config-order scan, wildcards, deny-on-non-covering-match) from pending (request-path enforcement in the chat flow).
- **MODIFIED** `Audit Logging`: durable store restated as SQLite/PostgreSQL/MySQL (ClickHouse/S3 never shipped); query filters, pagination, and JSON/CSV export as shipped.
- **MODIFIED** `Provider Management`: runtime CRUD semantics as shipped (admin-only, validation, duplicate→409, secrets redacted in responses, config-file reload precedence over runtime edits, ProviderAdded/Removed events).
- **MODIFIED** `Monitoring and Alerting`: anomaly alerting semantics as shipped (sliding-window cost-spike vs baseline, error-rate threshold, minimum-request gate, webhook/log channel).
- **MODIFIED** `Team Management`: membership as shipped (SSO group mapping writes `users.team_ids`; virtual keys carry a team label) vs CRUD API explicitly deferred to a future change — scenarios unchanged as the target contract.
- **ADDED** `SSO Login Endpoints and Local Sessions`: `/v1/sso/login` authorization URL, `/v1/sso/callback` code exchange → local JWT, SAML ACS endpoint, SSO-only deployments disabling password login.
- **ADDED** `Virtual Key Management API`: create with team/budget/expiry/TPM options, `PUT` partial metadata updates, tracker seeding/clearing, config defaults.
- **ADDED** `Role Assignment API`: admin-only role changes validated against the known role set.

## Capabilities

### New Capabilities
- (none — all deltas refine the existing `enterprise-features` capability)

### Modified Capabilities
- `enterprise-features`: 8 MODIFIED requirements aligned to shipped behavior + 3 ADDED requirements capturing Phase 1 endpoints/API semantics.

## Impact

- **Spec only**: `openspec/specs/enterprise-features/spec.md` updates when this change archives (delta lives here now). No code, config, or API changes.
- **Honest-gap surfaced**: GBAC request-path enforcement is spec-required but only core-implemented; either wire it in a follow-up change or accept the MODIFIED phased wording — decision recorded in design.md.
- **Status marker**: the spec's `Status: Implemented` covers shipped requirements; the phased bullets (GBAC enforcement, team CRUD) name what remains.
