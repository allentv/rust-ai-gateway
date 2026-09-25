# Plugin System Implementation Tasks

## 1. Plugin Registry

- [x] 1.1 Create `crates/gateway-events/src/registry.rs` with `PluginRegistry` struct (plugins: Vec<Arc<dyn Plugin>>)
- [x] 1.2 Implement `register(&mut self, plugin: Arc<dyn Plugin>)` — insert sorted by priority
- [x] 1.3 Implement `init_all(&mut self, config: &PluginConfig) -> Result<(), PluginError>` — init each enabled plugin
- [x] 1.4 Implement `get_by_name(&self, name: &str) -> Option<Arc<dyn Plugin>>`
- [x] 1.5 Implement `list(&self) -> Vec<String>` — return names of all registered plugins
- [x] 1.6 Add `PluginPriority` trait method to Plugin trait: `fn priority(&self) -> u32`
- [x] 1.7 Add `#[cfg(test)]` module with 5 tests: register, init_all, get_by_name, list, priority ordering

## 2. Plugin Pipeline

- [x] 2.1 Add `dispatch(&self, event: &GatewayEvent) -> Result<(), PluginError>` to PluginRegistry
- [x] 2.2 Sort subscribed plugins by priority before dispatch
- [x] 2.3 Execute plugins sequentially in priority order (not concurrent — avoid ordering issues)
- [x] 2.4 Log plugin errors but continue pipeline (never short-circuit)
- [x] 2.5 Add `#[cfg(test)]` module with 3 tests: priority ordering, error isolation, empty pipeline

## 3. Plugin Config Schema

- [x] 3.1 `PluginConfig` already exists in `gateway-config/src/schema/events.rs` (name, enabled, priority, subscribe_to, config)
- [x] 3.2 `plugins: Vec<PluginConfig>` field already exists in `EventConfig`
- [x] 3.3 Add `#[cfg(test)]` tests: serde roundtrip, default plugins empty, partial JSON

## 4. Built-in Plugins

- [x] 4.1 Create `crates/gateway-events/src/plugins/` module directory
- [x] 4.2 Create `header_injection.rs` — inject headers from config (static, env var, request header, computed)
- [x] 4.3 Create `audit_logger.rs` — log all events with tracing
- [x] 4.4 Create `metrics_exporter.rs` — record event counts via atomic counters
- [x] 4.5 Create `alerting.rs` — log alerts on ErrorOccurred and RateLimitExceeded
- [x] 4.6 Create `provider_health_monitor.rs` — track provider health state changes
- [x] 4.7 Create `cache_warmer.rs` — no-op placeholder (cache warming is future work)
- [x] 4.8 Create `mod.rs` for plugins module with re-exports and `create_builtin_plugins()` factory
- [x] 4.9 Add `#[cfg(test)]` for each plugin (at least 2 tests per plugin)

## 5. Integration

- [x] 5.1 Wire `PluginRegistry` into `AppState` (add field, initialize in startup.rs)
- [x] 5.2 Register built-in plugins in startup.rs
- [ ] 5.3 Add `plugins` section to example config (config/example.yaml)
- [ ] 5.4 Update AGENTS.md in gateway-events with plugin module documentation

## 6. Verification

- [x] 6.1 All workspace tests pass (`cargo test --workspace`) — 388 tests
- [x] 6.2 `cargo clippy --workspace` clean
- [x] 6.3 `cargo fmt --check` clean
