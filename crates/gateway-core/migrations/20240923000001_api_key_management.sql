-- API key management schema (api-key-management change)
-- New key_store table for secure API key lifecycle management.
-- Separate from the legacy api_keys table used by the playground-ui.

CREATE TABLE IF NOT EXISTS key_store (
    id TEXT PRIMARY KEY,
    label TEXT UNIQUE NOT NULL,
    key_hash TEXT NOT NULL,
    key_prefix TEXT NOT NULL,
    created_at TEXT NOT NULL,
    revoked_at TEXT,
    metadata TEXT
);

CREATE TABLE IF NOT EXISTS meta (
    key TEXT PRIMARY KEY,
    value TEXT NOT NULL
);
