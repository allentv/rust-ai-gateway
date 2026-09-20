## ADDED Requirements

### Requirement: OpenAPI specification endpoint
- The gateway MUST expose `GET /openapi.json` returning a valid OpenAPI 3.1 JSON document.
- The specification MUST describe all gateway endpoints, their HTTP methods, paths, request parameters, request body schemas, response schemas, and error response schemas.
- The specification MUST be generated from source annotations on request/response types and route handlers — it MUST NOT be hand-maintained.
- The specification MUST include the `info.version` field matching the gateway crate version at build time.
- The specification MUST be available without authentication (public endpoint).

#### Scenario: Fetch OpenAPI spec
- **WHEN** a GET /openapi.json request is made
- **THEN** the endpoint returns 200 with a valid OpenAPI 3.1 JSON document

#### Scenario: Spec covers all endpoints
- **WHEN** a client parses the OpenAPI spec from GET /openapi.json
- **THEN** the spec contains path entries for every gateway endpoint (chat completions, models, health, readiness, cache stats, cache clear)

#### Scenario: Spec version matches build
- **WHEN** the gateway binary is built with version `1.2.3`
- **THEN** the `info.version` field in the OpenAPI spec is `1.2.3`

### Requirement: OpenAPI spec accuracy
- The `requestBody` schemas in the OpenAPI spec MUST match the actual JSON structures accepted by each endpoint.
- The `responses` schemas in the OpenAPI spec MUST match the actual JSON structures returned by each endpoint.
- When a new endpoint or request/response shape is added to the gateway, the OpenAPI spec MUST reflect it without additional manual steps beyond annotating the new types.

#### Scenario: Request schema matches implementation
- **WHEN** a client sends a request that validates against the OpenAPI spec
- **THEN** the gateway accepts it (does not reject it for schema reasons)

#### Scenario: New endpoint auto-included
- **WHEN** a new endpoint is added to the router with proper type annotations
- **THEN** the OpenAPI spec served at GET /openapi.json includes that endpoint automatically
