## Why

API keys are currently stored as plaintext strings in the YAML config file (`auth.api_keys: ["sk-abc..."]`). This means anyone with filesystem access can read every key, there's no audit trail for key creation/revocation, keys can't be managed at runtime without a restart, and the raw secret values flow through the auth and rate-limit middleware as identifiers. The existing `web-ui` spec already specifies virtual key management (create, edit, revoke, budget limits, team assignment), but the backend has no key management API or secure storage — making that spec unimplementable.

**Prerequisite**: This change depends on `persistence-layer` for the database abstraction, connection pool, and migration framework.

## What Changes

- **API key schema**: `api_keys` table with id, label, key_hash, key_prefix, created_at, revoked_at, metadata. `meta` table for instance salt.
- **Key hashing**: SHA-256 with per-instance random salt. Keys are never stored plaintext. The salt is generated on first startup and stored in the `meta` table.
- **Key format**: `gw_<random>` — prefixed to distinguish from provider API keys. Generated cryptographically, displayed once on creation.
- **Key management API** (new endpoints):
  - `POST /v1/keys` — create a key (returns the secret; shown once)
  - `GET /v1/keys` — list keys (labels, creation dates, revocation status; never exposes secrets)
  - `GET /v1/keys/:id` — get key details
  - `DELETE /v1/keys/:id` — revoke a key (soft delete: sets `revoked_at`)
- **Auth middleware update**: hash incoming bearer token, look up by hash in the `api_keys` table. Reject revoked keys. Config-based keys (`auth.api_keys`) become a migration seed — imported into the database on first startup if the DB is empty.
- **Rate-limit keying by key ID**: the `ValidatedApiKey` extension now carries the key ID (label), not the raw secret. Rate limits apply per key ID.
- **BREAKING**: config-based `auth.api_keys` are no longer checked directly at runtime after migration. They are imported once into the database, then the database is the source of truth.

## Capabilities

### New Capabilities

- `api-key-management`: database-backed API key lifecycle — secure storage (hashed), creation, listing, revocation, and migration from config-based keys.

### Modified Capabilities

- `authentication`: modify the "API key validation" requirement to look up keys in the database (hash + query) instead of comparing against an in-memory config list. Config-based keys become a one-time migration seed.

## Impact

- New module: `gateway-core/src/key_store.rs` — schema, CRUD operations, hashing.
- `gateway-api/src/main.rs` — initialize key store at startup, pass to `AppState`.
- `gateway-api/src/lib.rs` — add `KeyStore` to `AppState`.
- `gateway-api/src/handlers/` — new `keys.rs` handler module for the management API.
- `gateway-core/src/middleware/auth_layer.rs` and `main.rs` auth function — hash-and-lookup instead of list membership.
- `gateway-core/src/middleware/mod.rs` — `ValidatedApiKey` carries key ID, not raw secret.
- `gateway-core/src/middleware/rate_limit_layer.rs` — rate-limit keyed on key ID.
- Config: `auth.api_keys` field preserved for migration seed; no new config fields (uses `storage` from `persistence-layer`).
- Tests: key store CRUD tests, auth middleware hash-lookup tests, migration tests.
