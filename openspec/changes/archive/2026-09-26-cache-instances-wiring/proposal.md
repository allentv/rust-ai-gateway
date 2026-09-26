# Cache Instances Wiring

## Why

The `pluggable-cache` work delivered `CacheBackend` + `CacheFactory`, but the
gateway still builds exactly **one** backend from the flat `cache:` config — the
chat response cache. Rate-limit counters stay in governor's process memory and
there is no general-purpose session/KV cache, so a deployment cannot put
response caching in Redis while keeping rate limits local (or share rate-limit
counters across gateway instances). The pre-authored
`openspec/specs/cache-instances-wiring/spec.md` defines this missing wiring; it
has been `Planned (blocked on pluggable-cache)` and its blocker is now
implemented.

## What Changes

- **Config**: `cache.instances` — a map of named instance configs
  (`response`, `rate_limit`, `session`), each with its own `backend` and
  backend-specific options. Legacy flat fields (`enabled`, `ttl_seconds`,
  `max_size`, redis options, `key_prefix`) remain as defaults for the
  `response` instance; flat-only configs keep working unchanged.
- **Registry**: new `CacheInstances` in `gateway-core` that resolves each
  configured name through `CacheFactory`, applying the spec's fallbacks
  (`response` → memory, `rate_limit` → `None`, `session` → `None`).
- **Response cache**: `ChatCache` is built from the `response` instance
  (existing `/v1/cache/stats` and `DELETE /v1/cache` keep operating on it —
  handler surface unchanged).
- **Session cache**: new `SessionCache` wrapper (`get`/`set`/`delete`/`clear`)
  on `AppState`; no-op when no `session` instance is configured. Exposed as an
  internal interface (the spec allows "API endpoint **or** internal interface").
- **Rate limiting**: `ProviderRateLimiter` gains an optional
  `CacheBackend`-backed fixed-window counter (60s buckets keyed by provider,
  using `CacheBackend::increment`). When no `rate_limit` instance is
  configured, behavior is exactly today's governor limiter. The
  `RateLimitMiddleware` call surface (`check_rate_limit`) is unchanged.
- **Startup wiring**: `startup.rs` builds the registry first (fail-fast on
  unknown backend / missing redis URL), then derives the response cache,
  session cache, and provider limiter from it.
- **Docs**: `config/example.yaml` gains a documented `instances:` section.

Not in scope (stated to avoid silent narrowing):

- No HTTP endpoints for the session cache — the spec accepts an internal
  interface, and no consumer needs routes yet.
- No hot-reload of cache instances: `rebuild_all` already does not rebuild the
  response cache, so instance config follows the same startup-only rule. The
  rate-limiter's backend reference is carried across reloads so a reload never
  silently degrades a configured distributed limiter back to governor.
- Terraform provider `cache` resource stays flat-only; flat config remains
  fully supported.

## Capabilities

### New Capabilities

- None. `cache-instances-wiring` already exists as a main spec
  (`openspec/specs/cache-instances-wiring/spec.md`) authored ahead of
  implementation.

### Modified Capabilities

- None at requirement level — this change implements the existing spec as
  written. The change therefore declares `skip_specs: true`; on completion the
  main spec's status line flips from `Planned (blocked on pluggable-cache)` to
  `Implemented`.

## Impact

- **Crates**: `gateway-config` (schema + validation), `gateway-core`
  (`cache` registry/session, `middleware::ProviderRateLimiter`,
  `hot_reload`), `gateway-api` (`AppState`, `startup`, test constructors).
- **Config**: additive; existing flat configs parse unchanged (backward-
  compatible scenario in the spec).
- **Tests**: new coverage for instance resolution, fallbacks, session no-op,
  backend-backed rate limiting; existing `ChatCache`/middleware tests keep
  passing via `ChatCache::new` delegating to the `response` instance resolver.