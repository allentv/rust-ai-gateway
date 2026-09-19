# Tasks

## 1. Dependencies

- [ ] 1.1 Enable `http-proto` feature on `opentelemetry-otlp` in the workspace `Cargo.toml`; verify `cargo build -p gateway-core` succeeds and the feature appears in `cargo tree -p gateway-core`

## 2. Config schema

- [ ] 2.1 Add `protocol` (String, default `"grpc"`) and `headers` (map, default empty) to `TelemetryConfig` in `crates/gateway-config/src/schema.rs` plus the `Default` impl; verify `cargo test -p gateway-config` passes and new tests cover defaults applied when fields are absent and round-trip of both fields

## 3. Export pipeline

- [ ] 3.1 Wire `protocol` and `headers` into `crates/gateway-core/src/telemetry/mod.rs`: grpc keeps the current transport, http switches to the OTLP/HTTP exporter (same endpoint), headers applied to trace and metrics exporters; unknown protocol returns `TelemetryError`; verify telemetry tests pass and new tests cover an invalid protocol error and no-op handles still returned when disabled
- [ ] 3.2 Confirm telemetry init logs no config or header values (no credential leakage); verify with a test capturing tracing output during init and asserting header values never appear

## 4. Config and docs

- [ ] 4.1 Update `config/example.yaml` and `config/default.yaml` telemetry sections with `protocol` and `headers` (including a `${ENV_VAR}` bearer-token example); verify the example config loads cleanly through the config loader
- [ ] 4.2 Update `crates/gateway-config/src/AGENTS.md` telemetry field list (`protocol`, `headers`) and remove any stale `telemetry-storage`/RustFS references in repo docs; verify with a grep for `protocol|headers|RustFS`

## 5. Spec sync and integration verification

- [ ] 5.1 Run `openspec sync-specs` to apply the `telemetry-export` delta to `openspec/specs/telemetry-storage/spec.md`; verify `openspec validate` passes and the main spec shows the re-scoped OTLP-export requirements
- [ ] 5.2 Run `mise run check` (fmt + lint + full test suite) and `cargo test --workspace`; verify no failures