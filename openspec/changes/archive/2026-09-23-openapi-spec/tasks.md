## 1. Dependencies and Feature Gate

- [x] 1.1 Add `utoipa` to workspace dependencies in root `Cargo.toml` with features: `axum-extras`, `openapi-json`, `url`. Verify: `cargo check` passes.
- [x] 1.2 Add `utoipa` dependency to `gateway-core/Cargo.toml` (optional, behind `openapi` feature) with `ToSchema` derive. Verify: `cargo check --features openapi` passes.
- [x] 1.3 Add `utoipa` dependency to `gateway-api/Cargo.toml` (optional, behind `openapi` feature) with `axum-extras`, `openapi-json`. Add `openapi` to default features. Verify: `cargo check` still passes (default features enabled).

## 2. Type Annotations in gateway-core

- [x] 2.1 Add `#[derive(utoipa::ToSchema)]` to `ChatRequest`, `Message`, and any nested types in `gateway-core/src/types/`. Verify: `cargo check --features gateway-core/openapi` passes.
- [x] 2.2 Add `#[derive(utoipa::ToSchema)]` to response types or document response shapes inline via `#[utoipa::path]` in handlers. Verify: compile check passes.

## 3. Handler Annotations in gateway-api

- [x] 3.1 Add `#[utoipa::path]` annotation to `chat::chat_completion` handler documenting request body (`ChatRequest`), response (200 JSON, 400 error), and SSE streaming response. Verify: `cargo check --features openapi` passes.
- [x] 3.2 Add `#[utoipa::path]` to `health::health_check` handler (GET, 200 JSON). Verify: compile check passes.
- [x] 3.3 Add `#[utoipa::path]` to `readiness::readiness_check` handler (GET, 200/503 JSON). Verify: compile check passes.
- [x] 3.4 Add `#[utoipa::path]` to `models::list_models` handler (GET, 200 JSON list). Verify: compile check passes.
- [x] 3.5 Add `#[utoipa::path]` to `cache::cache_stats` handler (GET, 200 JSON). Verify: compile check passes.
- [x] 3.6 Add `#[utoipa::path]` to `cache::cache_clear` handler (DELETE, 200 JSON). Verify: compile check passes.

## 4. OpenApi Struct and Route

- [x] 4.1 Create `OpenApi` struct in `gateway-api/src/main.rs` (or dedicated `openapi.rs` module) aggregating all annotated paths. Verify: `cargo check --features openapi` passes.
- [x] 4.2 Add `GET /openapi.json` route to `build_router()` that returns the generated spec as `Json<serde_json::Value>`. Feature-gated: only added when `openapi` feature is enabled. Verify: `cargo test --features openapi` passes.
- [x] 4.3 Store the built `utoipa::openapi::OpenApi` in `AppState` and serve from there. Verify: no per-request generation overhead.

## 5. Snapshot Test

- [x] 5.1 Add a test that fetches `GET /openapi.json`, asserts HTTP 200, parses the JSON, and validates it contains path entries for all 6 endpoints. Verify: `cargo test --features openapi` passes.
- [x] 5.2 Add a snapshot test that compares the full spec JSON against a committed baseline file. This catches unintentional spec drift. Verify: `cargo test --features openapi` passes.

## 6. Integration

- [x] 6.1 Verify the gateway starts and `GET /openapi.json` returns a valid spec: `cargo run --features openapi -- --config config/default.yaml` then `curl localhost:3000/openapi.json | jq .info.version`. Verify: version matches `CARGO_PKG_VERSION`.
- [x] 6.2 Run full test suite: `mise run check`. Verify: all tests pass.
