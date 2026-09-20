## Why

The gateway currently has no persistent storage — all state lives in config files and in-memory structures. Multiple upcoming features need durable storage: API keys (hashes, metadata, revocation), audit logs, RBAC policies, user accounts, and virtual key management. Each feature shouldn't introduce its own database setup; a shared persistence layer gives the project a single database config, connection pool, and migration framework that all features build on.

## What Changes

- **New `storage` config section**: `storage.backend` selects the database type (`sqlite`, `postgres`, `mysql`); `storage.database_url` / `storage.database_path` provides the connection string. SQLite is the default (embedded, zero-config).
- **`StorageBackend` trait**: async trait with methods for schema migration and connection pool creation, following the existing `CacheBackend` pattern. Three built-in implementations via SQLx.
- **Connection pool in `AppState`**: initialized once at startup, shared by all features.
- **Migration framework**: each feature provides its own migration files; the persistence layer runs all pending migrations on startup in dependency order.
- **BREAKING**: new dependency (`sqlx` with `sqlite`/`postgres`/`mysql` features). SQLite builds require `libsqlite3-dev`; PostgreSQL requires `libpq-dev`; MySQL requires `libmysqlclient-dev`. Non-SQLite backends are opt-in via cargo features.

## Capabilities

### New Capabilities

- `persistence-layer`: shared database abstraction for the gateway — pluggable backend (SQLite, PostgreSQL, MySQL), connection pooling, migration framework, and config schema.

### Modified Capabilities

_None._ This is foundational infrastructure; no existing spec requirements change.

## Impact

- New dependency: `sqlx` with `sqlite` (default), `postgres`, and `mysql` (opt-in) features.
- New module: `gateway-core/src/storage/` — trait definition, backend implementations, migration runner.
- `gateway-config/src/schema.rs` — new `StorageConfig` struct.
- `gateway-api/src/main.rs` — initialize storage pool at startup, add to `AppState`.
- `gateway-api/src/lib.rs` — add pool to `AppState`.
- Config: new `storage` section in YAML/TOML/JSON.
- No runtime behavior changes — this is plumbing only.
