## Context

The gateway has 6 HTTP endpoints defined in `build_router()` (`main.rs`) with handler functions in `handlers/`. Request/response types (`ChatRequest`, `ChatResponse`, model metadata) already derive `Serialize`/`Deserialize`. No OpenAPI tooling is currently in the dependency tree.

## Goals / Non-Goals

**Goals:**
- Derive OpenAPI 3.1 spec from Rust type annotations — single source of truth.
- Serve the spec at `GET /openapi.json` on the axum router.
- Zero runtime cost when the feature is disabled (cargo feature gate).
- Cover all 6 current endpoints with accurate request/response schemas.

**Non-Goals:**
- Swagger UI or interactive explorer (consumed by the `web-ui` spec, not this change).
- Hand-written spec maintenance or spec file committed to the repo.
- OpenAPI 3.0 compatibility (3.1 is the target; it supports JSON Schema directly).

## Decisions

### Use `utoipa` for spec generation

**Decision:** Add `utoipa` with `axum-extras` and `openapi-json` features.

**Rationale:**
- First-class axum support — `#[derive(OpenApi)]` on the router, `#[utoipa::path]` on handlers.
- Derives schemas from existing `Serialize` types via `ToSchema` derive — minimal annotation overhead.
- Supports SSE streaming response documentation.
- Generates a `serde_json::Value` at runtime that can be served as JSON.
- Actively maintained, widely used in the axum ecosystem.

**Alternatives considered:**
- `aide` — lighter but less mature, weaker SSE streaming support, smaller community.
- Hand-written OpenAPI JSON file — violates the "single source of truth" constraint; drifts from implementation.
- `paperclip` — axum support is less mature than `utoipa`.

### Feature gate: `openapi`

**Decision:** Gate behind `cargo feature = ["openapi"]` in `gateway-api`.

**Rationale:**
- The spec generation adds compile-time overhead (derive macros) and a small runtime cost (JSON serialization at startup).
- Users who don't need the spec endpoint pay nothing.
- Default config enables the feature; it can be disabled for minimal builds.

### Endpoint annotation approach

**Decision:** Add `#[utoipa::path]` annotations directly on each handler function and `#[derive(utoapi::ToSchema)]` on request/response types in `gateway-core`.

**Rationale:**
- Keeps annotations co-located with the code they describe.
- `ToSchema` on types in `gateway-core` means downstream consumers (CLI, web-ui) can also use the schemas.
- The `OpenApi` struct in `gateway-api/src/main.rs` or a dedicated `openapi.rs` module aggregates all annotated paths.

### Serving the spec

**Decision:** A dedicated handler `GET /openapi.json` that returns the pre-built `serde_json::Value` from `utoipa`.

**Rationale:**
- Built once at router construction time, served from `AppState` — no per-request cost.
- Standard path for OpenAPI consumers (code generators, Swagger UI, Redoc).

## Risks / Trade-offs

- **Compile-time overhead:** `utoipa` derive macros add to build time. Mitigated by feature gate.
- **Type annotation drift:** If someone adds a new handler but forgets `#[utoipa::path]`, the spec will be incomplete. Mitigated by a CI check (spec snapshot test) that compares the generated spec against a committed baseline.
- **SSE streaming documentation:** `utoipa`'s streaming support requires manual schema definition for SSE events. The streaming response schema will be documented with a clear description rather than trying to model every chunk variant.
