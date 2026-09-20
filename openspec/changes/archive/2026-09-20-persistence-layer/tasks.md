## 1. Config Schema

- [x] 1.1 Add `StorageConfig` struct to `gateway-config/src/schema.rs` with fields: `backend` (String, default `"sqlite"`), `database_url` (Option<String>), `database_path` (String, default `"gateway.db"`), `max_connections` (u32, default 5); verify `cargo check -p gateway-config` succeeds
- [x] 1.2 Add `storage: StorageConfig` field to `GatewayConfig` with `#[serde(default)]`; verify config loading still works for existing configs (no `storage` section → defaults applied)

## 2. Storage Trait and Backends

- [x] 2.1 Create `gateway-core/src/storage/mod.rs` module with `StorageBackend` async trait (methods: `run_migrations`, `pool` returning `SqlitePool`/`PgPool`/`AnyPool`); verify module compiles
- [x] 2.2 Implement `SqliteBackend` — opens/creates SQLite file, sets WAL mode, runs migrations via `sqlx::migrate!`; verify with a test that creates a temporary database and runs migrations
- [x] 2.3 Implement `PostgresBackend` — connects via URL, runs migrations; verify with a test (requires `postgres` feature and a running instance, or mock)
- [x] 2.4 Implement `MysqlBackend` — connects via URL, runs migrations; verify with a test (requires `mysql` feature and a running instance, or mock)
- [x] 2.5 Add `StorageFactory::create(config: &StorageConfig) -> Result<Box<dyn StorageBackend>>` that selects backend from config; verify with a test that unknown backend returns error

## 3. Cargo Dependencies

- [x] 3.1 Add `sqlx` dependency to `gateway-core/Cargo.toml` with features: `runtime-tokio`, `sqlite` (default), `postgres` (optional), `mysql` (optional); verify `cargo check -p gateway-core` succeeds
- [x] 3.2 Add `sqlx` to workspace `Cargo.toml` if needed; verify workspace compiles

## 4. AppState Integration

- [x] 4.1 Add `storage_pool` field (as `Arc<dyn Any + Send + Sync>` or concrete pool type) to `AppState` in `gateway-api/src/lib.rs`; verify compilation
- [x] 4.2 In `gateway-api/src/main.rs`, initialize storage pool from `config.storage` after config load, before router build; verify pool is created and logged
- [x] 4.3 Add `StorageConfig` to `AppState` in test helpers (`handlers/tests/mod.rs`); verify test compilation

## 5. Migration Framework

- [x] 5.1 Create a placeholder migration directory convention (`gateway-core/migrations/`) with a README explaining the naming convention (`NNN_description.sql`); verify directory exists
- [x] 5.2 Implement migration runner that discovers and applies pending migrations in filename order; verify with a test using a temporary SQLite database

## 6. Verification

- [x] 6.1 Run `mise run check` (fmt + clippy + full test suite) and confirm all pass
- [x] 6.2 Manual smoke test: start gateway with no `storage` section in config, verify SQLite database `gateway.db` is created automatically
- [x] 6.3 Manual smoke test: start gateway with `storage.backend: "sqlite"` and `storage.database_path: "/tmp/test.db"`, verify database created at specified path
- [x] 6.4 Manual smoke test: start gateway with PostgreSQL backend, verify migrations run successfully
- [x] 6.5 Manual smoke test: start gateway with MySQL backend, verify migrations run successfully
