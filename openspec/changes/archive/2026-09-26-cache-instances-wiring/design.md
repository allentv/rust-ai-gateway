# Design — Cache Instances Wiring

## Context

`gateway-core::cache` already provides the building blocks: the
`CacheBackend` trait, `CacheInstanceConfig`, and `CacheFactory::create` (from
`pluggable-cache`). What's missing is the named-instance layer:

- `gateway_config::schema::CacheConfig` is flat (one backend's worth of
  fields); no `instances` map.
- `ChatCache::new` maps that flat config to a single `CacheInstanceConfig` and
  builds one backend — the response cache. `AppState.cache: Arc<ChatCache>`
  feeds both the cache middleware and `/v1/cache/stats` + `DELETE /v1/cache`.
- `ProviderRateLimiter` holds `HashMap<String, governor::DefaultDirectRateLimiter>`
  built from `config.providers`; no external state.
- `rebuild_all` (hot reload) rebuilds rate limiters/auth/router from a new
  `GatewayConfig`; it never touches the response cache — cache instance config
  is effectively startup-only today.

Dependency direction is `gateway-core → gateway-config` (config cannot
depend on core). See proposal.md for motivation.

## Goals / Non-Goals

**Goals:**
- One resolution point (`CacheInstances`) that turns `cache:` config into the
  three named backends with the spec's exact fallbacks.
- Flat-only configs behave byte-for-byte as today (backward-compatible
  scenario).
- Middleware and cache endpoints keep their current call surface
  (`check_rate_limit`, `ChatCache::{get,put,clear,stats}`).
- Fail fast at startup on unbuildable instance configs (unknown backend,
  missing redis URL).

**Non-Goals:**
- HTTP endpoints for the session cache (spec accepts an internal interface).
- Hot-reload of `cache.instances` itself — instances are built at startup,
  consistent with the response cache's existing startup-only behavior; a
  reload must not *lose* an already-configured backend.
- Per-instance `enabled` runtime toggling beyond what `CacheInstanceConfig`
  already gives backends.
- Terraform provider support for `instances` (flat config stays supported).

## Decisions

1. **Schema-level instance struct lives in `gateway-config`; core converts.**
   `gateway-config` gains `CacheInstanceConfig` (same fields as the core type)
   and `CacheConfig.instances: HashMap<String, CacheInstanceConfig>`. A
   `From<&schema::CacheInstanceConfig> for cache::CacheInstanceConfig` in
   `gateway-core` bridges them — exactly the pattern already used between
   `schema::CacheConfig` and the core type.
   *Alternative rejected*: making `gateway-config` depend on `gateway-core`
   (dependency cycle), or moving the core type into `gateway-config` (drags
   `bytes`/`async-trait` into the config crate).

2. **`CacheInstances` registry in `gateway-core::cache`, built once at
   startup.** Holds `response: DynCacheBackend`, `rate_limit:
   Option<DynCacheBackend>`, `session: Option<DynCacheBackend>` plus typed
   accessors; falls back per spec (`response` → memory from flat/default
   config, `rate_limit`/`session` → `None`).
   *Alternative rejected*: passing `HashMap<String, DynCacheBackend>` around
   and doing string lookups at each subsystem — typos become runtime misses
   and fallback rules get re-implemented per caller.

3. **Flat/instance precedence: explicit `instances.response` wins wholesale;
   flat fields apply only when the entry is absent.** Serde can't distinguish
   "field omitted" from "field set to default" without `Option` on every
   field, and per-field merging produces surprising partial states (e.g.
   flat `enabled: false` + instance entry). The spec defines the flat-only
   fallback scenario but no partial merge; wholesale precedence is the boring,
   predictable reading. Documented in `config/example.yaml`.

4. **`ChatCache::new` delegates to the response-instance resolver.**
   Resolution logic (`instances.response` if present, else today's flat
   mapping) lives in one place used by both `ChatCache::new` and
   `CacheInstances::from_config`, so the ~15 existing constructor call sites
   and tests keep working unchanged while startup shares the registry's
   built backend (no second moka instance).

5. **`SessionCache`: thin `Option<DynCacheBackend>` wrapper with no-op
   semantics.** `get`/`set`/`delete`/`clear` on `Bytes`, mirroring
   `CacheBackend`; all ops become no-ops (`None`/`false`/`Ok`) when no
   `session` instance is configured, satisfying the fallback requirement at
   the type level instead of in every caller.
   *Alternative rejected*: exposing `Option<DynCacheBackend>` directly on
   `AppState` — pushes `None`-handling into all call sites and names nothing.

6. **Backend-backed rate limiting = fixed 60s window counters via
   `CacheBackend::increment`.** Key: `{prefix}{provider}:{epoch_minute}`.
   On `count == 1` the limiter follows with `set(key, value, ttl=60s)` to
   attach expiry (neither `increment` nor a raw counter key carries TTL).
   `count > rpm` → reject with the same `GatewayError::RateLimitExceeded`
   the governor path returns; middleware surface unchanged
   (`check_rate_limit`), so `RateLimitMiddleware` doesn't know which engine
   ran. When no `rate_limit` instance is configured, behavior is exactly
   today's governor path.
   *Alternative rejected*: replacing governor wholesale with a backend —
   the spec mandates governor fallback and in-memory-only deployments shouldn't
   pay backend overhead.

7. **`rebuild_all` carries the rate-limit backend across reloads.**
   `AppState` gains `cache_instances: Arc<CacheInstances>`; `rebuild_all`
   takes it (alongside the existing refs) and attaches
   `cache_instances.rate_limit()` to the rebuilt `ProviderRateLimiter`.
   Instance config itself is not re-read on reload (startup-only, Non-Goal
   above) — but a reload silently reverting a configured distributed limiter
   to governor would be a correctness regression, so the backend reference
   survives the swap.

8. **Rate-check backend errors fail open with a warning.** A Redis outage
   must not convert into a full gateway outage; `warn!` + allow keeps
   availability semantics identical to the cache layer's error handling
   (warn + miss). Fail-closed would trade a partial protection gap for a
   total outage.

## Risks / Trade-offs

- [Window/TTL race: concurrent first increments can each `set` the bucket,
  resetting counts or TTL by 1–2 requests] → Bounded skew well under RPM
  granularity (60s windows); acceptable for provider protection, documented
  here rather than adding a Lua/atomic-TTL dependency.
- [Backend outage during rate checks] → Fail open + `warn!` (Decision 8);
  governor remains the config-absent baseline, so the degraded mode is
  still rate-limited per instance restart.
- [`instances.response` + flat fields has no partial merge] → Wholesale
  precedence (Decision 3), called out in `config/example.yaml` comments.
- [`clear()` semantics on a shared Redis instance] → Per-instance
  `key_prefix` defaults (`chat:`, `rl:`, `session:`) keep namespaces
  disjoint; example config documents setting distinct prefixes when one URL
  backs multiple instances. Redis `clear` will be verified to be
  prefix-scoped during implementation — if it flushes the DB, that gets
  fixed to prefix-scoped `SCAN`+`DEL` in this change rather than shipped.
- [More startup-failing config paths] → Fail-fast is the existing contract
  (`ChatCache::new(...).expect("Failed to create cache")`); validation in
  `gateway-config` reports missing redis URLs earlier with a clearer message.

## Migration Plan

1. `gateway-config`: instance schema + `instances` map + validation (redis
   URL presence, known-backend sanity via factory at startup).
2. `gateway-core`: `From` conversion, `CacheInstances` registry,
   `SessionCache`, `ChatCache::new` delegation.
3. `gateway-core`: backend-backed branch in
   `ProviderRateLimiter::check_rate_limit` + `rebuild_all` signature update.
4. `gateway-api`: `AppState` fields (`cache_instances`, `session`), startup
   wiring (registry built first, fail-fast), all test constructors updated.
5. Docs: `config/example.yaml` `instances:` section; README cache snippet
   stays flat (still valid).
6. Verify: `cargo test --workspace`, `cargo clippy --workspace -- -D
   warnings`, `mise run check`, smoke the gateway with a mixed
   memory/redis config; `mise run graft-build` after the code settles.

Rollback: revert the branch — config is additive, no data migration, old
binaries parse new configs' flat subset unchanged.

## Open Questions

None. (Session HTTP endpoints and Terraform `instances` support are
deliberate Non-Goals, not deferred decisions — both can become their own
changes later without altering this design.)