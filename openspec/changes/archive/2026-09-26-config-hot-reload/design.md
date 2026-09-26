# Design — Config Hot-Reload

## Context

`GatewayConfig` is loaded and validated once at startup (`gateway-config`), then wrapped in `Arc<AppState>` for the lifetime of the process. Any config change today requires a full restart. The config file path is known (CLI arg `--config`). Motivation: see proposal.md — Why.

## Goals / Non-Goals

**Goals**
- Watch the active config file and reload on modification.
- Re-validate the reloaded config; reject invalid configs, keeping the previous one active.
- Rebuild derived runtime state (rate limiters, cache, auth keys, routing) atomically from the new config.
- Log reload events and validation failures.
- Zero new dependencies: use `std::fs::metadata` for mtime polling (cross-platform, no `notify` crate).

**Non-Goals**
- Watching multiple config files or directories.
- Hot-reload of config file format/schema changes (same schema, content-only).
- Rolling restarts or graceful drain on config change.

## Decisions

1. **mtime-based polling, not `notify`/inotify.**
   `std::fs::metadata().modified()` is cross-platform, dependency-free, and sufficient for a single config file. A 1-second poll interval keeps latency low without measurable CPU cost. The `notify` crate adds ~40 transitive dependencies and platform-specific edge cases (inotify watch limits, FSEvents quirks) that provide no benefit for one file.
   *Alternative rejected*: `notify` crate — overkill for single-file mtime polling.

2. **New `gateway-config` module `watch` with `ConfigWatcher` struct.**
   `ConfigWatcher::new(path)` starts a background `tokio::spawn` task that polls mtime. It exposes `watcher.reload_signal() -> tokio::sync::watch::Receiver<GatewayConfig>` so consumers subscribe without polling. The watcher owns the config path and the current `Arc<GatewayConfig>`. Reload logic: read file → parse → validate → if valid, update `watch::Sender`; if invalid, log error and keep previous config.

3. **`AppState` keeps `config: GatewayConfig` and wraps derived state in `Rebuildable<T>`.**
   `Rebuildable<T>` uses `tokio::sync::RwLock<T>` internally, allowing the config watcher to swap derived state atomically via `replace()`. Callers use `state.router.read().await` to get a `RwLockReadGuard<T>` which is `Send` (can cross `.await` points). This approach was chosen over `watch::Receiver<GatewayConfig>` because the derived types (`Router` with `Box<dyn Provider>`, rate limiters with `governor` buckets) can't be cheaply cloned or reconstructed per-request.

4. **Derived state rebuild via `rebuild_all()` function in `gateway-core::hot_reload`.**
   A single `rebuild_all()` function takes references to all `Rebuildable<T>` fields and a `&GatewayConfig`, then rebuilds each construct independently (rate limiters, auth, router). Each construct is rebuilt from scratch via its existing `from_config()` / `new()` constructors. The watch loop calls `rebuild_all()` after a successful config load. Brief inconsistency between rebuilds is acceptable — requests see either old or new state, never corruption.

5. **Stop signal via `tokio::sync::watch` channel.**
   `ConfigWatcher::stop()` sends a shutdown signal; the background task returns. The `gateway-api` main function uses `tokio::select!` on the shutdown signal (e.g., `ctrl_c`) and the watcher's stop.

## Risks / Trade-offs

- [1-second mtime poll latency] → Acceptable: config changes are infrequent operational events, not latency-sensitive paths.
- [Atomic state rebuild across multiple constructs] → Each construct rebuilds independently; brief inconsistency window between rebuilds (e.g., new rate limit keys vs old routing). Acceptable: requests see either old or new state, never corruption.
- [Config parse failure keeps old config indefinitely] → By design; operator is notified via log. Stale config is the safe default.
- [No `notify` dependency] → Polling trades ~1s latency for zero dependency cost; acceptable for operational config changes.

## Migration Plan

1. Add `watch` module to `gateway-config` with `ConfigWatcher` (mtime poll + `watch::Receiver`).
2. Add `hot_reload` module to `gateway-core` with `Rebuildable<T>` wrapper and `rebuild_all()` function.
3. Wrap `router`, `rate_limiter`, `key_rate_limiter`, `auth` fields in `Rebuildable<T>` in `AppState`.
4. Update all callers to use `.read().await` for `Rebuildable<T>` fields.
5. Wire `ConfigWatcher` into `gateway-api` main.rs with background reload task.
6. Rollback: revert the changes; `AppState` holds `Arc<T>` as before.

## Open Questions

- Should `ConfigWatcher` support a configurable poll interval? (Deferred; hardcoded 1s is fine for v1.)
