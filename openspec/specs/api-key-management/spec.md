# api-key-management Specification

## Purpose
Manage API key lifecycle — secure storage, creation, listing, revocation, and migration from config-based keys — so keys are never stored plaintext and can be managed at runtime without restarts.

## Requirements

### Requirement: Secure key storage
- API keys MUST be stored as SHA-256 hashes with a per-instance random salt in the gateway's database (via the `persistence-layer`).
- The plaintext secret MUST NEVER be stored after initial creation.
- Each stored key MUST have: a unique ID, a human-readable label, the key hash, a key prefix (first 8 chars of the secret for identification), creation timestamp, and optional revocation timestamp.
- A `meta` table MUST store the instance salt (generated once on first startup).

#### Scenario: Key stored hashed
- **WHEN** a new API key is created
- **THEN** the database stores only the SHA-256 hash (with salt) and the key prefix; the plaintext secret is returned to the caller once and never stored

#### Scenario: Salt generated on first startup
- **WHEN** the gateway starts for the first time with no existing database
- **THEN** a random salt is generated and stored in the `meta` table

#### Scenario: Rejected key does not leak
- **WHEN** an invalid key is presented
- **THEN** the error response does not reveal whether the key prefix exists

### Requirement: Key creation API
- The gateway MUST expose `POST /v1/keys` to create a new API key.
- The request body MUST accept: `label` (required, human-readable name), `rate_limit` (optional, per-key rate limit), `metadata` (optional, arbitrary JSON).
- The response MUST return the full secret key exactly once (format: `gw_<base64url>`).
- The response MUST include: `id`, `label`, `key_prefix`, `created_at`, `rate_limit`.
- The endpoint MUST require admin authentication.

#### Scenario: Create key
- **WHEN** an admin sends `POST /v1/keys` with `{"label": "production"}`
- **THEN** the response contains the full secret, the key is stored hashed, and the key is usable immediately

#### Scenario: Duplicate label rejected
- **WHEN** a key creation request uses a label that already exists (and is not revoked)
- **THEN** the request is rejected with `409 Conflict`

#### Scenario: Non-admin rejected
- **WHEN** a non-admin user sends `POST /v1/keys`
- **THEN** the request is rejected with `403 Forbidden`

### Requirement: Key listing API
- The gateway MUST expose `GET /v1/keys` to list all keys.
- The response MUST include: `id`, `label`, `key_prefix`, `created_at`, `revoked_at` (null if active), `rate_limit`, `metadata`.
- The response MUST NEVER include the secret or the hash.
- The endpoint MUST require admin authentication.

#### Scenario: List keys
- **WHEN** an admin sends `GET /v1/keys`
- **THEN** the response is an array of key objects with no secrets

#### Scenario: Revoked keys shown
- **WHEN** an admin lists keys
- **THEN** revoked keys are included with `revoked_at` set

### Requirement: Key revocation API
- The gateway MUST expose `DELETE /v1/keys/:id` to revoke a key.
- Revocation MUST be a soft delete (set `revoked_at` timestamp; key remains in database).
- Revoked keys MUST be rejected by the auth middleware immediately.
- The endpoint MUST require admin authentication.

#### Scenario: Revoke active key
- **WHEN** an admin sends `DELETE /v1/keys/:id` for an active key
- **THEN** the key is marked revoked and future requests using it are rejected with `401`

#### Scenario: Revoke already-revoked key
- **WHEN** an admin revokes an already-revoked key
- **THEN** the request returns `404 Not Found`

#### Scenario: Revoke non-existent key
- **WHEN** an admin revokes a key ID that does not exist
- **THEN** the request returns `404 Not Found`

### Requirement: Config-based key migration
- On startup, if the `api_keys` table is empty but the config file contains `auth.api_keys`, the gateway MUST import those keys into the database.
- Imported keys MUST be hashed and stored with a label derived from the key prefix (e.g., `migrated-gw-abc123`).
- After import, the `auth.api_keys` config field MUST be ignored at runtime (database is source of truth).
- A log message MUST confirm the number of keys imported.

#### Scenario: First startup with config keys
- **WHEN** the gateway starts with an empty database and `auth.api_keys: ["sk-abc", "sk-def"]`
- **THEN** both keys are imported into the database and a log message reports "imported 2 API keys from config"

#### Scenario: Subsequent startup ignores config keys
- **WHEN** the gateway starts with keys already in the database
- **THEN** config keys are not imported again

#### Scenario: Config keys absent
- **WHEN** the gateway starts with an empty database and no `auth.api_keys`
- **THEN** no migration occurs and the gateway operates in open mode (or requires keys to be created via API)

### Requirement: Key identification for rate limiting
- The auth middleware MUST identify requests by key ID (label), not by the raw secret value.
- Rate limits MUST be applied per key ID.
- The rate limiter MUST use the per-key quota from the key's stored configuration, falling back to the global `auth.rate_limit` if no per-key quota is set.

#### Scenario: Rate limit keyed by ID
- **WHEN** two different secrets map to the same key ID (impossible by design, but contractually)
- **THEN** they share the same rate-limit bucket

#### Scenario: Per-key quota overrides global
- **WHEN** a key has a custom `rate_limit` and the global `auth.rate_limit` is also set
- **THEN** the per-key quota takes precedence for that key
