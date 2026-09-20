## ADDED Requirements

### Requirement: Dynamic API key storage
- API keys MUST be stored in the persistence layer (SQLite by default) in addition to config-file keys.
- Config-file keys MUST continue to work (backward compatible) and be treated as read-only admin keys.
- Dynamic keys MUST support metadata: name, prefix (first 8 chars), hashed key, created_at, last_used_at, request_count, token_count.
- The full API key MUST be shown only once at creation time; only the prefix is stored.

#### Scenario: Config-file key accepted
- **WHEN** a request presents a key defined in the config file
- **THEN** the request is authorized

#### Scenario: Dynamic key accepted
- **WHEN** a request presents a key created via the API
- **THEN** the request is authorized

#### Scenario: Revoked key rejected
- **WHEN** a request presents a key that has been revoked
- **THEN** the request is rejected with 401

### Requirement: API key CRUD API
- The gateway MUST expose `POST /v1/keys` to create a key (body: `{"name": "..."}`).
- The gateway MUST expose `GET /v1/keys` to list all keys with metadata.
- The gateway MUST expose `DELETE /v1/keys/:id` to revoke a key.
- Key creation MUST return the full key exactly once; subsequent reads show only the prefix.
- The key CRUD endpoints MUST be protected by admin-level authentication (any valid API key for now; RBAC deferred).

#### Scenario: Create API key
- **WHEN** `POST /v1/keys` is called with a valid name
- **THEN** a new key is created and the full key + metadata are returned

#### Scenario: List API keys
- **WHEN** `GET /v1/keys` is called
- **THEN** all keys are returned with metadata (prefix, not full key)

#### Scenario: Revoke API key
- **WHEN** `DELETE /v1/keys/:id` is called
- **THEN** the key is deleted and rejected for future auth

#### Scenario: Key usage tracking
- **WHEN** a request is authenticated with a dynamic key
- **THEN** the key's request_count is incremented and last_used_at is updated
