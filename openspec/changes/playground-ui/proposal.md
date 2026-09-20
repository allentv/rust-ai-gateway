## Why

Customer demos next week require a visual way to interact with the gateway and let customer org users authenticate with their own API keys. Today the only interface is `curl` against the HTTP API, and keys are static in config — no way for customers to self-serve.

## What Changes

- **Embedded web playground**: A single-page chat UI served at `/ui` from the gateway binary. Model selector, streaming output, usage/cost display. No auth on the UI itself (gateway auth protects the API).
- **Simple user management**: Username + email + default password. Users stored in SQLite. Login page at `/ui/login`. Session via cookie or bearer token. No SSO/OIDC — just local accounts for customer demo.
- **API key CRUD REST API**: `POST /v1/keys`, `GET /v1/keys`, `DELETE /v1/keys/:id`. Keys stored in the existing SQLite persistence layer. Metadata: name, prefix, created_at, last_used_at, request_count, token_count.
- **Key management panel in playground**: List keys, create new ones, revoke existing. Shows key prefix + metadata (full key shown once at creation).
- **Auth middleware update**: Load keys from database at startup (and periodically refresh), not just from config file. Config-file keys remain supported as bootstrap/admin keys.

## Capabilities

### New Capabilities
- `playground-ui`: Embedded web playground for chat interaction and API key management.
- `user-management`: Simple local user accounts (username, email, default password) with login flow. No SSO.

### Modified Capabilities
- `authentication`: Extend to support dynamic database-backed keys alongside config-file keys. Add key CRUD operations. Add user login/session for the web UI.
- `http-api`: Add `/v1/keys`, `/v1/users` endpoints and `/ui` static file serving route.

## Scope

- In scope: Chat playground, user management (local accounts, login), key CRUD API, key management UI, embedded static serving, SQLite storage.
- Out of scope: SSO/OIDC (already spec'd separately), team management, RBAC, audit logs, virtual keys (separate from API keys), usage dashboards, cost dashboards.
