## Why

The gateway exposes 6 HTTP endpoints but has no machine-readable API specification. Enterprise customers evaluating or deploying the gateway need a formal contract for client SDK generation, compliance reviews, and contract testing. The `web-ui` spec already references an interactive API explorer, which requires an OpenAPI spec as its data source. Without one, developer onboarding and integration workflows are manual and error-prone.

## What Changes

- Add `utoipa` (or equivalent) to derive an OpenAPI 3.1 spec from existing Rust types and route annotations.
- Expose `GET /openapi.json` serving the generated spec.
- Annotate all 6 existing endpoint handlers and their request/response types with OpenAPI metadata.
- Add a `utoipa`-gated cargo feature (`openapi`) so the spec generation has no cost when disabled.
- The `web-ui` spec's API documentation requirement can now consume this spec at runtime.

## Capabilities

### Modified Capabilities

- `http-api`: Add requirement for OpenAPI specification endpoint and source-annotation-driven generation.

### New Capabilities

None — this extends an existing spec.
