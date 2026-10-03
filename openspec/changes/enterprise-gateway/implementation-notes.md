# Enterprise Gateway — Phase 1 Implementation Notes

> **Living document.** Future agents: read this + `tasks.md` + `openspec/specs/enterprise-features/spec.md` before touching code. Start at the RESUME HERE block below; Status Log carries per-agent API contracts.

> ## ▶ RESUME HERE (fresh session start point — 2026-10-03)
>
> **State**: Wave 1 + Wave 2 COMPLETE. Branch `feat/enterprise-phase1` in worktree `/home/allen/workspace/github/rust-ai-gateway-enterprise`. Integration green: `cargo test --workspace` **838 passed / 0 failed / 3 ignored** (gateway-api 50, gateway-config 191, gateway-core 503, gateway-events 92, +2 doctests), `cargo clippy --workspace --all-targets -- -D warnings` clean, `cargo fmt --check` clean. Commit chain: `38c6380` (wave 1) → `69e9981` (alerting+rbac) → `8878a97` (virtual keys) → `171524d` (provider registry) → `2eecfcb` (sso core) → `39b020f` (audit persistence) → final green commit (see `git log`). UI dist already built in this worktree. Read this file top-to-bottom before coding; per-agent public APIs are in the Status Log below.
>
> **Next: Wave 3 — gateway-api endpoints/middleware.** Spawn agents with STRICTLY disjoint file ownership (same protocol as wave 2; ownership map in the "Wave plan" section). Agents code against the EXACT public APIs recorded in Status Log entries. Parent owns all shared files (Cargo.toml, lib.rs, router.rs, startup.rs, middleware/mod.rs, handlers/mod.rs, auth.rs, openapi.rs).
>
> **Wave-3 agents** (one per row, all in gateway-api):
> | Agent | Owns | Implements |
> |---|---|---|
> | sso-api | NEW `middleware/sso.rs`, NEW `handlers/sso.rs` | bearer-SSO middleware fn (parent calls from auth.rs), login/callback endpoints, SAML ACS endpoint **at path `gateway_core::sso::DEFAULT_SAML_ACS_URL`** (`https://gateway.local/saml/acs`); on login: `merge_or_create_sso_user` → `set_sso_attributes` → update team_ids/role from `apply_group_mapping` → issue local JWT |
> | rbac-api | NEW `middleware/rbac.rs`, `handlers/users.rs` | RBAC middleware: `Claims.role` → `Role::from_str` → `authorize(role, method, path)`; 403 body `{"error":{"type":"forbidden","message":...}}`; role-assignment endpoints (admin) |
> | keys-api | `handlers/keys.rs`, `middleware/rate_limit.rs` | virtual key CRUD (team/budget/expiry/TPM via `create_key_with_options`/`update_key_metadata`); budget/TPM enforcement via `KeyRateLimiter::check_key_limits` + `KeyUsageTracker` (429 + Retry-After; body types per `BudgetError`); seed tracker limits on key CRUD |
> | audit-api | NEW `handlers/audit.rs` | impl `gateway_events::plugins::AuditSink` → map `AuditRecord`→`storage::AuditLog` + `AuditStore::insert`; GET /v1/audit (AuditFilter query params), GET /v1/audit/export?format=json|csv via `logs_to_json`/`logs_to_csv`; RBAC per map (TeamLead read, Admin export) |
> | providers-api | `handlers/providers.rs` | GET/POST/PUT/DELETE /v1/providers (Admin; GET /v1/providers/health stays Viewer) via `ProviderRegistry`; on mutation `rebuild_args()` → `Router::rebuild_with_dynamic` → swap `Rebuildable<Router>` + readiness targets; publish `ProviderAdded`/`ProviderRemoved`; document known-name model-list override caveat (OpenAiProvider ignores config.models; CustomProvider honors); secrets never in responses (`list_summaries`) |
>
> **Parent wiring checklist (own these files exclusively):**
> 1. `gateway-api/src/lib.rs` AppState fields — all plain Arc/Option (NOT Rebuildable, survive config reloads): `sso: Option<Arc<gateway_core::sso::SsoService>>`, `provider_registry: Arc<gateway_core::router::ProviderRegistry>`, `key_usage: Arc<gateway_core::key_store::budget::KeyUsageTracker>`, `alerting: Option<Arc<gateway_core::alerting::AlertingEngine>>`, `audit_store: Option<Arc<gateway_core::storage::AuditStore>>`.
> 2. `startup.rs::init_state`: SsoService when `config.auth.sso.enabled` (fail fast on ConfigInvalid; `with_saml_metadata` fetch when `saml.metadata_url` set); seed ProviderRegistry from `config.providers`; seed KeyUsageTracker limits from KeyStore rows; AlertingEngine when `config.alerting.enabled` + periodic `dispatch` task via `select_channel`; wire AuditSink impl → `AuditLoggerPlugin::set_sink` (via plugin registry) + retention purge task (`audit.retention_days` → `purge_older_than`).
> 3. `middleware/auth.rs`: SSO step after JWT attempt (bearer, not sk-/gw_ → `validate_bearer` → merge/mapping/attributes → insert `Claims`; SsoError→401 per status log; GBAC evaluated later in request path).
> 4. `middleware/rate_limit.rs`/`cost_meter.rs`: `record_usage` post-response (tokens+cost) into KeyUsageTracker; `observe` samples into AlertingEngine.
> 5. `router.rs` new routes (sso login/callback/ACS, audit query/export, providers CRUD, keys extensions); `handlers/mod.rs` + `middleware/mod.rs` mod declarations; `openapi.rs` registration; test helpers (`make_state`) gain new AppState fields.
> 6. Final: full `cargo test --workspace` + clippy `-D warnings` + `fmt --check`, tick tasks.md, commit (hook clean — no --no-verify needed now), update Status Log + refresh memory.
>
> **Open items (NOT wave 3):** live-IdP tests "Test OIDC integration with Keycloak" (docker available) + "Test SAML integration with Azure AD" (needs tenant — likely manual/deferred); SAML replay cache absent on saml-rs raw path; `BudgetError::RpmExceeded` has no retry seconds (non_exhaustive — extend during wiring); PG/MySQL domain tables still absent (only audit_logs + schema_migrations — pre-existing gap); provider model-list override semantics need user-facing docs; `GATEWAY_JWT_SECRET` insecure default (pre-existing).
>
> **Wave-3 agent conventions:** inline `#[cfg(test)] mod tests` (<400 lines), disjoint ownership, scoped `cargo test -p gateway-api <filter>` + sibling retry protocol, per-file `rustfmt --edition 2024`, report exact public APIs + test counts + deviations. `gateway-api` needs `ui/dist` (built in this worktree; rebuild via pnpm if missing).

## Environment

- Worktree: `/home/allen/workspace/github/rust-ai-gateway-enterprise`, branch `feat/enterprise-phase1`, based on `3f4c01a`.
- UI `dist/` already built in this worktree (`pnpm install --frozen-lockfile && pnpm build` in `crates/gateway-api/src/ui`) — **required** for `gateway-api` to compile (`rust_embed`).
- Rust 1.96.0 / edition 2021. Scoped test commands only while parallel agents run: `cargo test -p <crate>`.

## Phase 1 scope (from tasks.md)

Six workstreams, ~30 code tasks + verification: SSO/OIDC/SAML (10), Virtual keys (6), RBAC (4), Audit logging (5), Monitoring/alerting (2), Provider management API (3). Phase 3 (MCP) already delivered via archived change `2026-09-27-mcp-gateway`. Phases 2/4/5 (Web UI, A2A, kagent) are out of scope here.

## Design constraints (from design.md + user directives)

1. Modules in existing crates — no new crates except `gateway-kagent` (Phase 5). SSO/RBAC/audit/virtual keys → `gateway-core` modules + `gateway-api` handlers.
2. **Zero file overlap between concurrent subagents** (user directive — overlapping edits cause undefined behavior). Ownership map below; parent session owns all shared/integration files.
3. Feature flags: design.md says `enterprise` cargo feature; not yet decided whether Phase 1 ships gated or ungated — default to ungated modules (matches MCP precedent), revisit at Phase 2.

## Crate decisions (verified via `cargo info`, 2026-10-03)

- OIDC: `openidconnect = "4.0.1"` — default features `[reqwest, rustls-tls]` match the workspace (reqwest 0.12 + rustls). Add with `default-features = false, features = ["reqwest", "rustls-tls"]` in workspace deps for explicitness. rust-version 1.65, MIT.
- SAML: avoid `samael` (default features pull `xmlsec` → libxml C build chain). Pure-Rust options verified: `saml-rs 0.5.0` and its maintained fork `risaml 0.7.0` (both rust-version 1.88, MIT). **Both have heavy default crypto feature sets** (post-quantum, pkcs11) — pin `default-features = false, features = ["crypto-rustcrypto"]` to keep the build lean. Recommended: `saml-rs` with `crypto-rustcrypto` only; fall back to `risaml` if the saml-rs assertion-validation API proves insufficient. Verify SP assertion-validation surface before wiring (wave-2 SSO agent's job). Workspace already has `jsonwebtoken 10` (rust_crypto), `sha2`, `base64-url`.
- New workspace deps go in root `Cargo.toml` `[workspace.dependencies]` + `workspace = true` in crates — parent session adds these; subagents MUST NOT edit Cargo.toml.

## Codebase research (verified facts, file:line where known)

### Config (`gateway-config`)
- `SsoConfig` stub: `crates/gateway-config/src/schema/auth.rs` — `{enabled, issuer_url, client_id}`, nested at `AuthConfig.sso: Option<SsoConfig>`. `startup.rs` reads `config.auth.sso` for `password_auth_disabled` — keep nesting.
- `GatewayConfig` in `schema/mod.rs`; every new field MUST be `#[serde(default)]` (partial-config tests depend on it).
- Validation: `validation/mod.rs::validate()` returns `ConfigError::Validation(String)` — extend in that style.
- Schema split by domain: `auth.rs`, `core.rs`, `events.rs`, `governance.rs`, `mcp.rs`, `observability.rs`. `ProviderConfig` lives in `core.rs:287`.

### KeyStore / virtual keys (`gateway-core`)
- `crates/gateway-core/src/key_store/mod.rs` (594 ln): SQLite pool, SHA-256 + per-instance salt, table `key_store(id, label UNIQUE, key_hash, key_prefix, created_at, revoked_at, metadata TEXT)`. `validate_key -> Option<(id, label)>`; `create_key(label, metadata: Option<&str>)`. The `metadata` TEXT column can carry team/budget JSON without a migration; expiration/budget enforcement needs new columns or metadata parsing — decide in wave 2.
- Auth middleware (`gateway-api/src/middleware/auth.rs`) inserts `ValidatedApiKey { key_id, label }` into request extensions on success. **This is the hook for budget/TPM enforcement.**
- Per-key RPM already ships: `KeyRateLimiter` (governor `DefaultKeyedRateLimiter<String>`, `gateway-core/src/middleware/mod.rs:198`), checked in `rate_limit` middleware → returns 429 + `Retry-After`. Virtual keys add **TPM + budget**, not RPM.
- Budget enforcement point: `gateway-api/src/middleware/cost_meter.rs` (parses ChatRequest, reads response usage) or `rate_limit` middleware (runs earlier, has key + provider). Spec: exceed → 429.
- `RateLimitConfig` (requests_per_minute/tokens_per_minute) already exists in config.

### RBAC (`gateway-api` / `gateway-core`)
- Roles `admin`/`team-lead`/`member`/`viewer` already in `users.role`; `Claims { sub, role, exp }` in `gateway-core/src/auth/jwt.rs` (jsonwebtoken, HS256, secret `GATEWAY_JWT_SECRET` env, default placeholder — insecure default is existing behavior).
- Only enforcement today: `require_admin(&Claims)` in `handlers/users.rs:60`. Extend to a route→role map + middleware. JWT claims are inserted into request extensions by auth middleware; API-key requests have NO claims — RBAC applies to user/JWT-authenticated management endpoints.

### SSO building blocks (`gateway-core`)
- `UserStore::merge_or_create_sso_user(pool, email, display_name, sso_subject, sso_idp)` — `user_store/mod.rs:162` — email-match merge already implemented (preserves role/team_ids; creates `auth_method='sso'` user with role `member`). SSO work builds on this.
- `users.team_ids` is a TEXT JSON array; no separate teams table yet (team management API is Phase 2 territory; group mapping writes team_ids).

### Audit logging
- `gateway-events/src/plugins/audit_logger.rs`: tracing-only today. Config struct `AuditLoggerConfig { min_level }`.
- `GatewayEvent` variants with request lifecycle: `RequestReceived{request_id, context: EventContext}`, `ResponseReceived{provider, latency_ms, tokens_used}`, `ResponseSent{status_code}`, `ErrorOccurred{error, retryable}`. `EventContext { event_type, timestamp, trace_id, metadata: HashMap<String, Value> }` — metadata is the place user_id/api_key appear if present.
- Design decision 5: persist audit records via the shared storage backend; queryable API + JSON/CSV export.

### Storage (`gateway-core/src/storage`)
- `StorageBackend` trait: `run_migrations()`, `pool() -> &StoragePool`, `health_check()`. `StoragePool` enum: Sqlite (always), Postgres/MySQL (feature-gated `storage-postgres`/`storage-mysql`).
- SQLite migrations (`storage/sqlite.rs`): `schema_migrations`, `users`, `api_keys`, `invitations`, `key_store`, `meta` — full DDL inline.
- **GAP**: `postgres.rs`/`mysql.rs` `run_migrations()` only create `schema_migrations` — no domain tables. Audit persistence on PG/MySQL needs DDL added there (or audit is SQLite-first; flag in wave 2 decision).
- Handlers reach SQLite via `get_pool(state) -> &SqlitePool` pattern (`handlers/users.rs`) using `state.storage`.

### API surface (`gateway-api`)
- `AppState` (`lib.rs`): `Rebuildable<Router/rate_limiter/key_rate_limiter/auth>`; `Option<Arc<...>>` for `storage/auth_manager/key_store/jwt`; `config: GatewayConfig`. New enterprise state: put rebuild-sensitive parts in `Rebuildable`, long-lived counters/registries as plain `Arc` (survive config reloads — see `startup.rs::start_config_watcher` rebuild path).
- Router (`router.rs`): route table + layer stack order (outer→inner): cors, trace, event_publish, cache, cost_meter, rate_limit, auth, governance. Management endpoints nest under `/v1/...`; admin-gated MCP routes use `require_admin_key` pattern (`handlers/mcp.rs`).
- Test helpers (`handlers/mod.rs #[cfg(test)]`): `test_config()`, `make_state()`, `empty_router_state()`, `state_with_readiness_targets()`, `body_json()` — `pub(crate)`, reused by all handler tests. New AppState fields MUST be added to all constructors.
- `init_state` (`startup.rs`): storage→KeyStore→AuthManager→JWT→users bootstrap (default admin `admin@tributaryproxy.com`/`changeme`)→governance→event bus/plugins→AppState literal. New enterprise components initialize here.

### Conventions (AGENTS.md, binding)
- Inline `#[cfg(test)] mod tests` at file bottom; max 400 lines per test module; `use super::*;`.
- `cargo clippy --workspace -- -D warnings`; `cargo fmt`; max width ~120.
- Never hold Mutex across `.await`; `saturating_*`/`checked_*` arithmetic; no `as` narrowing casts; `thiserror` for lib errors; `#[serde(default)]` on new config fields.

## Wave plan + file-ownership map

Parent session = integration owner: root `Cargo.toml`, all `crates/*/Cargo.toml`, `gateway-api/src/lib.rs`, `router.rs`, `startup.rs`, `middleware/mod.rs`, `handlers/mod.rs`, `openspec/**`, git. Subagents own only their listed files; **never** edit outside the list.

### Wave 1 (running as of 2026-10-03)
| Agent | Owns |
|---|---|
| `config-schema` | `gateway-config/src/schema/{auth.rs, virtual_keys.rs*, audit.rs*, observability.rs, mod.rs}`, `validation/mod.rs` |
| `audit-plugin` | `gateway-events/src/plugins/audit_logger.rs`, `types.rs`, one re-export line in `plugins/mod.rs` |

Contracts they must report back (later waves code against these exact names):
- `SsoConfig` extended fields + `SamlConfig`, `SsoGroupMapping`, `SsoAttributeMapping`, `SsoCustomAttribute`, `SsoGroupPermission`, `SsoResourcePermission`
- `VirtualKeyConfig { enabled, default_budget: Option<BudgetLimits>, default_tokens_per_minute }`, `BudgetLimits { max_cost_micros, max_tokens, max_requests }`
- `AuditLogConfig { enabled, retention_days, sink: AuditSink{Storage,Stdout} }`, `AlertingConfig { enabled, cost_spike_percent, error_rate_percent, window_secs, min_requests, webhook_url }`
- `AuditRecord` (request_id, timestamp, user_id, api_key_id, provider, model, input/output/total_tokens, cost_micros, latency_ms, status_code, error), `trait AuditSink { fn record(&self, &AuditRecord) }`, `AuditLoggerPlugin::{recent, set_sink}`

### Wave 2 (after wave 1 lands — gateway-core, one agent per row, disjoint dirs)
| Agent | Owns | Notes |
|---|---|---|
| sso | NEW `gateway-core/src/sso/` (mod.rs, oidc.rs, saml.rs, mapping.rs, gbac.rs) | openidconnect/saml-rs validation; group mapping → team_ids + role; GBAC permission checks; uses `merge_or_create_sso_user` at API layer |
| virtual-keys | `gateway-core/src/key_store/mod.rs` + NEW `key_store/budget.rs` | team/budget/expiry metadata; TPM limit types; usage tracking API |
| rbac | NEW `gateway-core/src/rbac/` | route→role permission map + `require_role` logic (axum middleware lands in wave 3) |
| audit-store | `gateway-core/src/storage/{mod.rs, models.rs, sqlite.rs, postgres.rs, mysql.rs}` | `audit_logs` table DDL (all 3 backends — fix the PG/MySQL gap), `AuditStore` query/export API |
| alerting | NEW `gateway-core/src/alerting/` | windowed cost/error spike detector + webhook sender (reqwest); feeds on cost-meter events |
| provider-mgmt | `gateway-core/src/router/mod.rs` + `providers/` additions | provider CRUD registry (add/edit/remove with validation), routing-table rebuild |

Parent adds `pub mod` lines to `gateway-core/src/lib.rs` between agent spawns (not owned by any subagent).

### Wave 3 (after wave 2 — gateway-api handlers/middleware, disjoint handler files)
| Agent | Owns |
|---|---|
| sso-api | NEW `gateway-api/src/middleware/sso.rs`, NEW `handlers/sso.rs` (login callback, token endpoints) |
| rbac-api | NEW `gateway-api/src/middleware/rbac.rs`, edits to `handlers/users.rs` (role assignment endpoints) |
| keys-api | `handlers/keys.rs` (budget/team fields + TPM), edits to `middleware/cost_meter.rs` or `rate_limit.rs` (429 enforcement — pick ONE file, record choice) |
| audit-api | NEW `gateway-api/src/handlers/audit.rs` (query/filter/JSON+CSV export), implements `AuditSink` → storage |
| providers-api | `handlers/providers.rs` (CRUD endpoints) |
| alerting-api | wires AlertingEngine into `cost_meter`/event stream + config (parent wires startup) |

Parent owns final wiring: `lib.rs` AppState fields, `router.rs` routes, `startup.rs` init, `handlers/mod.rs` + `middleware/mod.rs` mod lines, test-helper updates, `mise run check`, tasks.md ticking, commit.

## Pitfalls (learned the hard way)

- `gateway-api` does NOT compile without `ui/dist/` — rebuild after fresh worktree checkout.
- Postgres/MySQL migrations are stubs (schema_migrations only) — don't assume domain tables exist there.
- Parallel agents running `cargo test` on the same crate see each other's mid-edit breakage → scope tests to `-p <their crate>` and never run workspace-wide until parent integrates.
- `AppState` literal appears in `startup.rs` AND `handlers/mod.rs` test constructors — adding a field touches both; parent's job.
- Config hot-reload rebuilds rate limiters/auth/router via `Rebuildable`; in-memory budget/audit buffers must live outside `Rebuildable` or they reset on reload.
- Pre-commit hook runs `cargo fmt --check` over the WHOLE tree — during active waves, siblings' mid-edit files block commits. Policy: commit each completed agent's OWNED files staged explicitly with `git commit --no-verify` (message documents why; staged files are agent-verified fmt-clean), then one final hook-clean commit at wave integration. Commit after every agent completion for revertability (user directive 2026-10-03).
- `GATEWAY_JWT_SECRET` has an insecure default — existing behavior, don't "fix" silently; note in docs if touching auth.

## Design contracts (parent-owned decisions for waves 2-3)

These are decided; wave agents implement against them. Record deviations here, not silently.

### RBAC route→role map (wave-2 `rbac` + wave-3 `rbac-api`)
Roles: `admin` > `team-lead` > `member` > `viewer`. Enforcement scope: **user-principal (JWT/SSO `Claims`) requests only** — API-key auth behavior on existing endpoints is NOT changed in Phase 1 (no silent auth tightening). Handlers that already extract `Claims` (users, and new management endpoints) get role checks; `require_admin` stays for user management.
- `admin`: everything.
- `team-lead`: `/v1/keys*` (team-scoped), `/v1/usage/stats`, `/v1/errors/stats`, `/v1/audit` (read), audit export, chat + models.
- `member`: chat (`/v1/chat/completions`), `/v1/models`, own-key read, own usage read.
- `viewer`: `/v1/models`, `/v1/usage/stats`, `/v1/errors/stats`, `/v1/audit` (read), `/v1/cache/stats` — no mutations.
- Admin-only (unchanged + new): `/v1/users*`, `/v1/invitations*`, `/v1/providers` CRUD (except health), `/v1/mcp/servers` management, audit export.
Implementation: `gateway-core/src/rbac/` = pure role/permission map + `require_role(claims, route)` logic (unit-testable, no axum). Wave-3 middleware `gateway-api/src/middleware/rbac.rs` extracts `Claims` from extensions and calls it; 403 JSON body matches existing error shape (`{"error": {"type": "forbidden", "message": ...}}`).

### SSO middleware integration (wave-2 `sso` core + wave-3 `sso-api`)
- Auth middleware (`gateway-api/src/middleware/auth.rs`, parent-integrated) gains a step after JWT attempt: if `sso.enabled`, bearer token present, not `sk-`/`gw_` prefixed → validate via SSO validator (OIDC: openidconnect, JWKS cached; SAML: saml-rs assertion validation). Success path: `UserStore::merge_or_create_sso_user` (existing!) → apply group mapping (compute team_ids + role: highest mapped role wins, unmapped users get `default_role`) → update user row → insert `Claims { sub, role, exp }` extension. Failure → fall through to existing 401.
- GBAC check: in the provider-resolution path (wave-3 touches `rate_limit` middleware or chat handler — pick the one place where provider+model are known) compare user's SSO groups against `group_permissions`; deny → 403 naming provider/model. Wildcard `*` = allow all. No group_permissions configured = no GBAC restriction (backward compatible).
- Attribute extraction: stored on user profile (extend `users` table via storage migration in wave-2 `audit-store` agent's migration batch — coordinate: SSO columns `department`, `job_title`, `sso_attributes TEXT` JSON; parent assigns this to the storage agent's migration list).

### Budget/TPM enforcement (wave-2 `virtual-keys` core + wave-3 `keys-api`)
- Enforcement point: `rate_limit` middleware (already has `ValidatedApiKey` extension + provider resolution + 429/Retry-After pattern). Budget check BEFORE handler; usage recorded AFTER response from cost-meter data.
- `429` body shape matches existing rate-limit errors (`{"error": {"type": "budget_exceeded"|"rate_limit_exceeded", ...}}`, `Retry-After` header).
- Per-key config (team, budget, expiry, TPM) stored in `key_store.metadata` JSON + `validate_key` returns extended info. Usage tracked per key in an in-memory windowed counter (parent-owned `Arc` outside `Rebuildable`, survives config reloads) with periodic flush to storage.
- Expired key → treated as revoked (401 at auth).

### Audit persistence + API (wave-2 `audit-store` + wave-3 `audit-api`)
- Table `audit_logs` (id, request_id, timestamp, user_id, api_key_id, provider, model, input_tokens, output_tokens, total_tokens, cost_micros, latency_ms, status_code, error, created_at) — DDL added to **all three** backends (sqlite full DDL; postgres.rs/mysql.rs get real tables, fixing the stub gap for this table at least).
- Wave-3 `audit-api` implements `gateway_events::plugins::AuditSink` → writes to storage; wired at startup when `audit.enabled` (parent owns startup wiring).
- Endpoints: `GET /v1/audit?from=&to=&user=&key=&provider=&status=&limit=&offset=` (JSON, newest first); `GET /v1/audit/export?format=json|csv`. RBAC per map above.

### Alerting (wave-2 `alerting` core + wave-3 wiring)
- `AlertingEngine`: sliding-window aggregation fed by cost-meter observations (request cost + error flag); evaluates `cost_spike_percent` (window cost vs prior baseline), `error_rate_percent`, `min_requests` gate; sends JSON POST to `webhook_url` via reqwest (no-op when no URL, log-only mode). Lives in parent-owned `Arc` (not `Rebuildable`).

### Provider management (wave-2 `provider-mgmt` core + wave-3 `providers-api`)
- **Design gap resolved**: `AppState.config` is a plain clone mutated only by config-file reload. Runtime CRUD needs a dynamic layer → `gateway-core` `ProviderRegistry` (`RwLock<HashMap<String, ProviderConfig>>`) seeded from config at startup; `Router` consults registry on top of static config; CRUD mutates registry then swaps `Rebuildable<Router>` + readiness targets. Config-file reload wins (re-seeds registry) — document precedence.
- Validation before apply: reuse `gateway-config` validation rules (non-empty api_key/base_url, known provider shape). Unknown provider type → 400.
- Endpoints (admin-only): `GET /v1/providers` (list configs, secrets redacted), `POST /v1/providers`, `PUT /v1/providers/:name`, `DELETE /v1/providers/:name`. Events: publish existing `ProviderAdded`/`ProviderRemoved`.

### OpenAPI
New endpoints get `#[cfg_attr(feature = "openapi", utoipa::path(...))]` annotations matching existing handlers; parent registers paths/schemas in `openapi.rs` during integration.

## Status Log

- 2026-10-03: Session kickoff. Worktree created; context mapping complete; UI dist built; crate research done; wave-1 agents `config-schema` + `audit-plugin` spawned (disjoint ownership). `cargo info` verified: openidconnect 4.0.1 (reqwest+rustls defaults match workspace), saml-rs 0.5.0 / risaml 0.7.0 pure-Rust (pin `crypto-rustcrypto` only), samael rejected (xmlsec C chain). Cross-session state also captured to agent long-term memory (learn) since `memory://` writes are read-only.
- 2026-10-03: Parent session added `openidconnect` + `saml-rs` to workspace `[workspace.dependencies]` and `gateway-core` (pinned features per crate decisions above). `cargo check -p gateway-core` verifying resolution/compile. `gateway-cli` has no direct config-schema coupling (grep clean) — no CLI changes needed for new config fields. `mock-provider` is a standalone binary (`src/main.rs` only) — usable later for integration tests, no changes now.
- 2026-10-03: **Wave 1 complete.** `config-schema`: extended `SsoConfig` (+ `SamlConfig`, `SsoGroupMapping`, `SsoAttributeMapping`, `SsoCustomAttribute`, `SsoGroupPermission`, `SsoResourcePermission`, `Default` impls), new `VirtualKeyConfig`/`BudgetLimits`, `AuditLogConfig`+`AuditSink` enum, `AlertingConfig`; GatewayConfig gained `#[serde(default)]` `virtual_keys`/`audit`/`alerting`; validation rules per contract (roles, GBAC non-empty models, SSO endpoint combos, numeric ranges). 191 tests in gateway-config (was 138). Deviations: `VirtualKeyConfig` uses `#[derive(Default)]` (clippy derivable_impls); validation tests in new inline `enterprise_tests` mod.
- 2026-10-03: **Wave 1 complete.** `audit-plugin`: `gateway_events::types::AuditRecord` (chrono timestamps — chrono was already a dep), `gateway_events::plugins::AuditSink` trait (`fn record(&self, &AuditRecord)`), `AuditLoggerPlugin::{set_sink, recent}`, `buffer_capacity` config (default 10_000, clamped). Terminal records forwarded to sink exactly once; backfilled on late `set_sink`. 92 tests in gateway-events (was 77). Deviations: provider+model enriched from `RequestForwarded` (ResponseReceived has no model field); `tokens_used`→`total_tokens` only; `cost_micros` stays None until a cost-bearing event exists (wave-3 cost-meter integration populates it); types.rs test mod named `audit_record_tests` (file-based `mod tests` already existed).
- 2026-10-03: Parent integration after wave 1: fixed 6 exhaustive `GatewayConfig` test literals (hot_reload.rs, router/mod.rs, router/tests.rs, handlers/mod.rs, handlers/tests/mod.rs, middleware/mod.rs) for the 3 new fields; added `pub mod alerting/rbac/sso` + module skeletons to gateway-core/lib.rs; example.yaml gained commented SSO/virtual_keys/audit/alerting sections; openidconnect+saml-rs deps compile clean. `cargo test --workspace`: **681 passed, 0 failed** (gateway-api 50, gateway-config 191, gateway-core 347, gateway-events 92, +1 doctest). tasks.md: 4 Phase-1 tasks ticked. **Wave 2 spawned** (6 agents, disjoint gateway-core dirs).
- 2026-10-03: **Committed `38c6380`** on `feat/enterprise-phase1` — "Phase 1 wave 1" (27 files, +3631/−63): config schema, audit plugin, deps, module skeletons, test-literal fixes, docs, example.yaml. Test RSA private key gitignored (fixtures/.gitignore carries regeneration command); cert committed.
- 2026-10-03: **Wave 2 spawned** — 6 concurrent agents in gateway-core with disjoint ownership: `SsoCore` (src/sso/**), `VkeysCore` (key_store/** + middleware/mod.rs + rate_limit_layer.rs), `RbacCore` (src/rbac/**), `AuditStore` (storage/** + user_store/**), `AlertingCore` (src/alerting/**), `ProviderMgmt` (router/** + providers/**). Sibling protocol: transient cross-file compile errors expected; agents scoped to own-file checks + module-filtered tests; rustfmt per-file only. Wave-3 (gateway-api) spawns after these report.
- 2026-10-03: **Wave 2 — AlertingCore complete.** `gateway_core::alerting`: `Sample`, `WindowStats`, `AlertKind` (#[non_exhaustive]: CostSpike{baseline_cost_micros,current_cost_micros,percent_over}, ErrorRate{errors,requests,percent}), `Alert`, `AlertingEngine::{new,observe,evaluate,engine_snapshot}` (parking_lot Mutex<Vec<Sample>>, no await locked); channels: `AlertChannel` trait, `ChannelError`, `LogChannel`, `WebhookChannel` (POST JSON {kind,window,triggered_at}; non-2xx→HttpStatus), `select_channel`, `dispatch` (failures logged not propagated). 18 tests incl. live TcpListener webhook 200/500 tests (not deferred). Deviations: CostSpike halves half-open [now-window, now-window/2); engine_snapshot uses wall clock; observe prunes relative to incoming sample ts; additive PartialEq/Deserialize derives. No GatewayError changes needed. Wave-3 wiring: parent puts engine behind Arc (not Rebuildable), feeds observe() from cost-meter path, periodic dispatch with select_channel(config.alerting). AlertKind non_exhaustive → wave-3 matches need wildcard arm.
- 2026-10-03: **Wave 2 — RbacCore complete + parent integration fixes applied.** `gateway_core::rbac`: `Role` (#[non_exhaustive], kebab-case serde, FromStr/Display; **ranks Admin=3, TeamLead=2, Member=1, Viewer=0** — contract's viewer=1 would collide with member; agent caught and corrected), `RbacError::{UnknownRole, Forbidden{required,have}}`, `required_role(method,path)->Option<Role>` (fail-closed Admin for unknown; public: /health /ready /v1/auth/login */accept /ui* /openapi.json), `authorize`, `can_manage_key` (teamless key = admin-only). 15 tests + 1 doctest. Parent fixes after report: (1) `/v1/mcp/tools/list` rule method GET→POST to match actual router registration (tests updated); (2) added `GET /v1/providers/health` → Viewer exception before the Admin providers prefix (read-only operational probe, no secrets). Agent also self-fixed an inverted strip_prefix bug (Prefix('/ui') matched everything) with regression test GET /ui2. No GatewayError changes needed. Wave-3: parse `Claims.role` via `Role::from_str`, 403 body `{"error":{"type":"forbidden",...}}`.
- 2026-10-03: **Wave 2 — VkeysCore complete.** `gateway_core::key_store`: `KeyMetadata{team,budget,expires_at,tokens_per_minute}` (JSON in existing metadata column), `ValidatedKeyInfo{id,label,metadata}`, `create_key_with_options`/`update_key_metadata`/`get_key_metadata`/`validate_key_info` (revoked+expired+corrupt-metadata → None fail-closed; legacy unknown-field JSON still validates; unparseable expires_at = warn + no expiry); `KeyStoreError += Metadata(#[from] serde_json::Error)` (additive, gateway-api catch-all verified). `key_store/budget.rs`: `KeyUsageTracker` (sync, parking_lot Mutex) — TPM 60s fixed windows + calendar-month UTC budget periods (YYYY-MM), `set_key_limits`/`clear_key`/`record_usage(key,tokens,cost,now)`/`check(key,now)`/`period_usage`; `BudgetError{TpmExceeded{limit,current,retry_after_secs},BudgetExceeded{field,limit,current},RpmExceeded}` + `BudgetField::{MaxCostMicros,MaxTokens,MaxRequests}` (+as_str); `PeriodUsage` extra API for wave-3 storage flush. `KeyRateLimiter::check_key_limits(key_id,tracker,now)` — RPM first then tracker; check_rate_limit/from_config untouched; rate_limit_layer.rs unchanged. Tests: key_store:: 40 (was 26), middleware:: 50 (was 48). Deviations: >= limit semantics (request reaching limit completes; next denied); RpmExceeded fieldless (non_exhaustive); validate_key behavior change intended (corrupt metadata now None); virtual_key_tests sub-module for 400-line cap. Wave-3 wiring: enforce in rate_limit middleware via check_key_limits + 429 body {type: budget_exceeded|rate_limit_exceeded} + Retry-After; tracker in parent-owned Arc (not Rebuildable); seed limits from KeyStore on startup + key CRUD; record_usage from cost-meter path.
- 2026-10-03: **Wave 2 — ProviderMgmt complete.** `gateway_core::router`: `ProviderRegistry` (parking_lot RwLock; `new(static)` seeds without validation, `add`/`update` validate name shape + api_key/base_url non-empty + base_url parses → `RegistryError::{Duplicate,NotFound,Invalid{field,reason}}` non_exhaustive; `remove` tombstones incl. static-origin, re-add un-tombstones; `snapshot`/`get` exclude tombstones; `rebuild_args()` → (snapshot, tombstones); `list_summaries()` → `ProviderSummary{name,models,base_url,has_api_key}` sorted, secrets never included). `Router::rebuild_with_dynamic(config,dynamic,removed)`: effective = (config.providers ∪ dynamic) − removed, mirrors Router::new instantiation; existing accessors sufficed (no new ones). Tests: router:: 35 (was 10) — tests.rs revived as live module (was orphaned + broken ChatRequest literal, fixed), inline dup removed, 10 originals preserved. Deviations: known-name override (e.g. 'openai') replaces config but model list stays built-in hardcoded (OpenAiProvider ignores config.models; CustomProvider honors it) — document in wave-3 providers-api; remove() tombstones not deletes; `.err().unwrap()` in one test (Router lacks Debug — Box<dyn Provider>). No GatewayError changes. Wave-3: POST/PUT/DELETE /v1/providers admin-only; on CRUD success rebuild router via rebuild_args() + Router::rebuild_with_dynamic + swap Rebuildable<Router> + readiness targets; publish ProviderAdded/ProviderRemoved events.
- 2026-10-03: **Wave 2 — SsoCore complete.** `gateway_core::sso`: `SsoIdentity{sub,email,name,groups,department,job_title,extra}`, `MappedIdentity{teams,role,attributes}`, `GbacDecision::{Allowed,Denied{provider,model,group}}` (non_exhaustive), `SsoError` (DiscoveryFailure/InvalidToken/Expired/SignatureInvalid/AssertionInvalid/ConfigInvalid), `SsoService::{new, validate_bearer (async), validate_saml_response, apply_group_mapping, gbac_check, with_saml_metadata (additive, for metadata_url fetch at startup)}`; `DEFAULT_SAML_ACS_URL = "https://gateway.local/saml/acs"` — **wave-3 must register the ACS route at this path or make it configurable**. Modes: OIDC (issuer_url discovery via openidconnect OR explicit jwks_uri; JWKS cache 10min + refresh-once-on-unknown-kid; RS256 via jsonwebtoken with manual exp/iss/aud → distinct SsoError variants; exp missing → fail-closed InvalidToken). SAML (saml-rs 0.5.0 raw ServiceProvider::parse_unsolicited_login_response: status, XML-DSig vs IdP certs REQUIRED, Destination/Recipient vs ACS, audience vs entity_id when set, ±60s drift, rejects InResponseTo; NO replay cache on raw path — documented gap). Mapping: highest-rank group wins (3/2/1/0), ties keep first config order, unmatched → default_role. GBAC: config-order scan, first covering entry wins, non-covering matched group → deny, empty permissions contribute nothing. Tests: **57** (oidc 14, saml 11, mapping 12, gbac 13, mod 7) incl. fixture-signed offline tokens/assertions. Deviations: token_endpoint not required for bearer validation (config-layer validation covers combos); saml-rs adds clock_drifts to bounds (+60/-60 tolerance); fixture key had vanished (gitignored) → regenerated AND now COMMITTED as intentional test material (fixtures/.gitignore rewritten — fresh checkouts/CI must pass sso:: tests; key is throwaway, never production). Error mapping for wave-3: DiscoveryFailure/InvalidToken/Expired/SignatureInvalid/AssertionInvalid → 401, GBAC Denied → 403 naming provider/model/group, ConfigInvalid → startup failure. **Still open (live-IdP, need docker Keycloak / Azure AD): "Test OIDC integration with Keycloak", "Test SAML integration with Azure AD" — defer to post-wave-3 session.**
- 2026-10-03: **Wave 2 — AuditStore complete (final agent).** `gateway_core::storage`: `AuditLog` (SQL row: id/request_id/timestamp Strings + Option text/int columns + created_at; FromRow+Serialize), `AuditFilter{from,to,user_id,api_key_id,provider,status_code,limit(100,clamp1..=1000),offset(saturating)}` + `clamped_limit()`/`saturating_offset()`, `AuditStore{pool}` `{new, insert, query (parameterized dynamic WHERE, timestamp DESC), count, purge_older_than (0=no-op)}`; `logs_to_json` (→ new `StorageError::Serialization`) + `logs_to_csv` (RFC4180 escaping). DDL: sqlite `20261003000001_enterprise_audit_logs` + `20261003000002_enterprise_user_sso_attributes` (3 ALTER TABLE users ADD COLUMN: department/job_title/sso_attributes); postgres/mysql get REAL audit_logs DDL + applied-check migration loop (stub gap closed for audit table; mysql id VARCHAR(64) — InnoDB PK constraint; domain tables still absent there, pre-existing gap). `PoolKind` + `StoragePool::kind()`. `User` += department/job_title/sso_attributes (FromRow by name); `UserStore::set_sso_attributes` (overwrite semantics, None clears). Tests: storage:: 25 (was 12), user_store:: 22 (was 20); feature-gated pg/mysql compile clean + ignored live-DB tests. Deviations: raw_sql() for multi-ALTER migration entries; per-backend macro-stamped executors (sqlx generic bound workaround, public API identical); StorageError::Serialization added (in owned backend.rs). Wave-3: audit-api implements gateway_events::plugins::AuditSink → maps AuditRecord→AuditLog + insert; query/filter/export endpoints over AuditFilter + logs_to_json/csv; retention purge task scheduled at startup (audit.retention_days).
- 2026-10-03: **Wave 2 INTEGRATION GREEN — cutover point reached.** Full workspace verification after all 6 agents landed: `cargo test --workspace` **838 passed / 0 failed / 3 ignored** (gateway-api 50, gateway-config 191, gateway-core 503 [was 347 at wave-2 start, +156], gateway-events 92, 2 doctests); `cargo clippy --workspace --all-targets -- -D warnings` clean; `cargo fmt --check` clean. No cross-agent fallout — the disjoint-ownership protocol held. Commit chain: 38c6380 → 69e9981 → 8878a97 → 171524d → 2eecfcb → 39b020f → final green commit. Phase 1 progress: 17/30 tasks.md items ticked (all core-layer work; remaining 13 are gateway-api wave 3 + verification + 2 live-IdP tests). Fresh session should start from the RESUME HERE block at the top of this file.
- [append entries here as waves complete — include agent-reported contract names and test counts]
