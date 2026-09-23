## Prerequisites

- [x] `persistence-layer` change must be implemented first (provides `StorageBackend` trait, connection pool, migration framework)

## 1. Key Store Module

- [x] 1.1 Create `gateway-core/src/key_store.rs` module with `KeyStore` struct wrapping the database pool from `persistence-layer`; verify the module compiles
- [x] 1.2 Create SQLx migration `NNN_create_api_keys.sql` with `api_keys` table (id TEXT PRIMARY KEY, label TEXT UNIQUE NOT NULL, key_hash TEXT NOT NULL, key_prefix TEXT NOT NULL, created_at TEXT NOT NULL, revoked_at TEXT, metadata TEXT) and `meta` table (key TEXT PRIMARY KEY, value TEXT NOT NULL); verify migration file exists in the migrations directory
- [x] 1.3 Implement `KeyStore::new(pool)` that stores the pool and loads the instance salt from the `meta` table (generating it if first startup); verify with a test
- [x] 1.4 Implement `KeyStore::hash_key(&self, key: &str) -> String` using SHA-256 with the instance salt; verify with a test that hashing the same key twice produces the same hash
- [x] 1.5 Implement `KeyStore::create_key(&self, label, rate_limit, metadata) -> Result<ApiKey>` that generates a `gw_<random>` secret, hashes it, stores it, and returns the full key object (including secret); verify with a test
- [x] 1.6 Implement `KeyStore::validate_key(&self, key: &str) -> Result<Option<ApiKey>>` that hashes the presented key and looks up the hash, returning `None` for revoked or missing keys; verify with tests for valid, revoked, and invalid cases
- [x] 1.7 Implement `KeyStore::list_keys(&self) -> Result<Vec<ApiKeySummary>>` that returns all keys without hashes or secrets; verify with a test
- [x] 1.8 Implement `KeyStore::get_key(&self, id: &str) -> Result<Option<ApiKeySummary>>` for single-key lookup; verify with a test
- [x] 1.9 Implement `KeyStore::revoke_key(&self, id: &str) -> Result<()>` that sets `revoked_at` and returns error for non-existent or already-revoked keys; verify with tests for all three cases

## 2. Key Management API

- [x] 2.1 Create `gateway-api/src/handlers/keys.rs` handler module with `create_key`, `list_keys`, `get_key`, `revoke_key` axum handlers; verify handlers compile
- [x] 2.2 Add `POST /v1/keys` route to `build_router`; verify the route appears in the router
- [x] 2.3 Add `GET /v1/keys` route; verify the route appears in the router
- [x] 2.4 Add `GET /v1/keys/:id` route; verify the route appears in the router
- [x] 2.5 Add `DELETE /v1/keys/:id` route; verify the route appears in the router
- [x] 2.6 Add `KeyStore` (as `Arc<KeyStore>`) to `AppState` in `lib.rs` and construct it in `main.rs` using the pool from `persistence-layer`; verify `cargo check --workspace` succeeds

## 3. Auth Middleware Update

- [x] 3.1 Change `ValidatedApiKey` to carry `key_id: String` and `label: String` instead of the raw secret; update all references in `middleware/mod.rs`, `auth_layer.rs`, and `main.rs`; verify `cargo check --workspace` succeeds
- [x] 3.2 Update the `auth` middleware function in `main.rs` to call `state.key_store.validate_key(key)` instead of `state.auth.validate_api_key(key)`, inserting `ValidatedApiKey { key_id, label }` on success; verify the middleware compiles
- [x] 3.3 Update the Tower `AuthMiddleware` service in `auth_layer.rs` to accept a `KeyStore` reference and perform hash-and-lookup; verify compilation
- [ ] 3.4 Add test: valid key in database is accepted and `ValidatedApiKey` contains the key ID; verify test passes
- [ ] 3.5 Add test: revoked key is rejected with 401; verify test passes
- [ ] 3.6 Add test: invalid key (not in database) is rejected with 401; verify test passes
- [ ] 3.7 Add test: open mode (empty database, no config keys) accepts any key; verify test passes

## 4. Rate-Limit Keying Update

- [x] 4.1 Update `check_key_rate_limit` in `main.rs` to read `key_id` from `ValidatedApiKey` instead of the raw secret; verify the middleware compiles
- [x] 4.2 Update `KeyRateLimiter::check_rate_limit` signature to accept `key_id: &str` (no change in behavior, just naming clarity); verify `cargo check --workspace` succeeds
- [ ] 4.3 Add test: rate limit is applied per key ID, two different keys with different IDs get independent buckets; verify test passes

## 5. Config Migration

- [x] 5.1 Implement `KeyStore::import_config_keys(&self, config_keys: &[String]) -> Result<usize>` that hashes each key, stores it with a `migrated-<prefix>` label, and returns the count imported; verify with a test
- [x] 5.2 In `main.rs` startup, after `KeyStore::new()`, check if the database is empty and `config.auth.api_keys` is non-empty, then call `import_config_keys` and log the count; verify with a test
- [ ] 5.3 Add test: subsequent startup with existing database keys does not re-import config keys; verify test passes

## 6. Verification

- [x] 6.1 Run `mise run check` (fmt + clippy + full test suite) and confirm all pass
- [x] 6.2 Manual smoke test: start gateway with `auth.api_keys: ["test-key"]` in config, verify import log message, then use the key to hit `/v1/chat/completions` and verify it works
- [x] 6.3 Manual smoke test: `POST /v1/keys` with `{"label": "test"}`, verify response contains the secret, then use the new key to hit `/v1/chat/completions`
- [x] 6.4 Manual smoke test: `DELETE /v1/keys/:id`, verify the key is rejected with 401 on subsequent requests
