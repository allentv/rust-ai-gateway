# Tasks — Cache Instances Wiring

## 1. Config schema & validation (`gateway-config`)

- [x] 1.1 Add schema-level `CacheInstanceConfig` and `cache.instances:
      HashMap<String, CacheInstanceConfig>` to `CacheConfig`, keeping flat
      fields untouched; verify: serde tests show flat-only YAML parses
      byte-identical to today and an `instances:` YAML parses per-instance
      fields (backend, ttl_seconds, url, key_prefix).
- [x] 1.2 Validate instance entries — `redis`/`valkey` backends require
      `url`, and a `response` instance must not set `ttl_seconds: 0` while
      enabled (mirrors the flat rule); verify: `validate()` rejects those two
      configs and accepts `memory` instances.

## 2. Registry & response wiring (`gateway-core`)

- [x] 2.1 Add `From<&gateway_config::schema::CacheInstanceConfig> for
      CacheInstanceConfig` and `CacheInstances::from_config(&CacheConfig)`
      with the spec fallbacks; verify: unit tests — flat-only config yields
      `response`=memory backend + `rate_limit`/`session`=`None`, an
      `instances` map yields independent backends (memory vs memory with
      distinct prefixes), unknown backend returns `CacheError::UnsupportedBackend`.
- [x] 2.2 Make `ChatCache::new` delegate to the shared response-instance
      resolver (`instances.response` wins wholesale when present, else the
      flat mapping); verify: existing `ChatCache` tests in
      `middleware/mod.rs` pass unchanged, plus a new test shows an
      `instances.response` entry overriding flat fields.
- [x] 2.3 Add `SessionCache` (`get`/`set`/`delete`/`clear` on `Bytes`,
      no-op when no `session` instance); verify: unit tests — unconfigured →
      `get` returns `None` and `set`/`clear` are no-ops; memory backend →
      roundtrip within TTL and miss after expiry.

## 3. Backend-backed rate limiting (`gateway-core`)

- [x] 3.1 Extend `ProviderRateLimiter` with an optional `CacheBackend` +
      per-provider RPM map; `check_rate_limit` uses fixed 60s window counters
      (`increment` + TTL attach on first hit) when the backend is present and
      the governor path otherwise; verify: unit tests — memory backend allows
      exactly `requests_per_minute` calls then rejects within the window,
      backend error fails open (allows + logged), no backend → existing
      governor tests still pass.
- [x] 3.2 Carry the configured backend across config reload in
      `rebuild_all` (new `cache_instances` parameter); verify: test shows a
      limiter backed by a memory backend still rejects over-limit providers
      after `rebuild_all` runs.

## 4. API wiring (`gateway-api`)

- [x] 4.1 Add `cache_instances: Arc<CacheInstances>` and
      `session: Arc<SessionCache>` to `AppState`; build the registry first in
      `startup.rs` (fail-fast) and derive cache/session/limiter from it;
      update every `AppState` test constructor; verify: `cargo test -p
      gateway-api` passes and startup with a bad instance backend fails fast
      with the factory error.
- [x] 4.2 Document `cache.instances` in `config/example.yaml` (including the
      wholesale-precedence note for `response`); verify: `validate()` passes
      on `config/example.yaml` as-is.

## 5. Verification & sign-off

- [x] 5.1 `mise run check` (fmt + clippy `-D warnings` + tests) green across
      the workspace.
- [x] 5.2 Smoke: start the gateway with a flat config (behavior unchanged —
      `/v1/cache/stats` responds) and with an `instances:` config (mixed
      backends); then flip `openspec/specs/cache-instances-wiring/spec.md`
      status from `Planned (blocked on pluggable-cache)` to `Implemented`
      and run `mise run graft-build`.