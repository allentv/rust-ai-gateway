# Migrations

This directory contains database migration files for the persistence layer.

## Naming Convention

Migrations are named with a numeric prefix and underscore separator:
```
NNN_description.sql
```

Examples:
- `001_create_schema_migrations.sql`
- `002_create_api_keys.sql`
- `003_add_rate_limits.sql`

The numeric prefix determines execution order. Migrations are applied
in filename order.

## How Migrations Work

1. On startup, the gateway runs all pending migrations from this directory
2. The `schema_migrations` table tracks which migrations have been applied
3. Migrations are idempotent — they use `IF NOT EXISTS` where possible
4. Each migration is a single SQL file with multiple statements

## Adding New Migrations

1. Create a new file with the next numeric prefix
2. Use standard DDL (CREATE TABLE, ALTER TABLE, CREATE INDEX, etc.)
3. Use `IF NOT EXISTS` for idempotency
4. Run `cargo test` to verify the migration works