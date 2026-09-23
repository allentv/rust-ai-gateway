## Context

The gateway currently validates API keys by comparing the presented bearer token against an in-memory `Vec<String>` loaded from config. This works for single-operator deployments but cannot support key lifecycle management, secure storage, or the virtual key management UI specified in the `web-ui` spec. The `rate-limit-per-key` change (just implemented) keys rate limits on the raw secret value, which should be a key ID instead.

**Prerequisite**: The `persistence-layer` change provides the database abstraction (`StorageBackend` trait), connection pool, and migration framework. This change adds the API key schema, CRUD operations, and auth middleware updates on top of it.

## Goals / Non-Goals

**Goals:**
- Store API keys as SHA-256 hashes in the database (via `persistence-layer`)
- Provide CRUD API endpoints for key management (`/v1/keys`)
- Migrate config-based keys into the database on first startup
- Rate-limit by key ID, not secret value

**Non-Goals:**
- Database setup or backend selection (handled by `persistence-layer`)
- Web UI implementation (already specced in `web-ui`; this change provides the backend API)
- SSO/OIDC integration (separate change, already specced in `authentication`)
- RBAC enforcement on key management endpoints (deferred to SSO change)
- Key usage analytics / audit logging (deferred to `observability` and `event-api` specs)
- Per-key budget limits (deferred to virtual key management in web-ui spec)

## Decisions

### D1: SHA-256 with per-instance salt — not bcrypt

**Decision**: Hash keys with SHA-256, salted with a random 32-byte value generated per instance.

**Rationale**: API keys are bearer tokens, not passwords. The threat model is database compromise — an attacker with the hash cannot use the key without the plaintext (which is only shown once at creation). SHA-256 is fast, which is fine because the salt prevents rainbow tables and the key space is large (`gw_<128-bit random>`). Bcrypt would add ~100ms per auth lookup, which is unacceptable for a high-throughput proxy.

**Trade-off**: If an attacker gets both the database and the salt (stored in the same DB), they can brute-force the key offline. Mitigated by the large key space (2^128) and the fact that the attacker would need to brute-force each key independently.

### D2: Key format `gw_<base64url>` — prefixed for identification

**Decision**: Keys are `gw_` followed by 22 bytes base64url-encoded (≈29 chars after prefix).

**Rationale**: The prefix distinguishes gateway keys from provider API keys (which start with `sk-`, `anthropic-`, etc.) in logs, configs, and client code. 128 bits of randomness provides collision resistance.

### D3: Config keys imported once, then ignored

**Decision**: On startup, if the `api_keys` table is empty and `auth.config` has keys, import them. After import, `auth.api_keys` is ignored.

**Rationale**: Clean migration path. Users with existing configs don't lose their keys. The config field becomes documentation-only after migration. Alternative: keep config keys as a fallback — rejected because dual-source auth creates confusing precedence rules and makes revocation impossible for config keys.

### D4: `ValidatedApiKey` carries key ID, not raw secret

**Decision**: After auth validation, the `ValidatedApiKey` extension contains the key's database ID and label, not the raw bearer token. Rate limiting uses the key ID.

**Rationale**: The raw secret should not propagate through the middleware stack. Key IDs are stable identifiers that survive key rotation (new secret, same ID). The rate limiter already works with string keys — switching from secret to ID is a one-line change in the lookup.

## Risks / Trade-offs

### R1: Migration complexity
Users with existing `auth.api_keys` configs need a smooth migration. The one-time import handles this, but if the import fails (e.g., permissions), the gateway should log a clear error and fall back to open mode rather than refusing to start.

### R2: No key rotation API yet
The spec supports revocation but not rotation (create new, deactivate old). This is acceptable for v1 — rotation can be added as a follow-up without schema changes.
