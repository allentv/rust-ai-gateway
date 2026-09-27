# Tasks — MCP API & Client Spec Implementation

## 1. MCP Types (`gateway-core`)

- [x] 1.1 Add `original_name: String` field to `McpTool` with `#[serde(default)]` for backward compat. Add `prefixed_name()` method. Update `Display` impl to show `original_name`. Verify: serde roundtrip, prefixed_name tests.

## 2. Config Schema (`gateway-config`)

- [x] 2.1 Add `cache_ttl_secs: Option<u64>`, `reconnect_interval_secs: Option<u64>`, `admin_keys: Vec<String>` to `McpConfig`. Add helper methods `cache_ttl()`, `reconnect_interval()`, `is_admin_key()`. Verify: serde roundtrip tests, default value tests.

## 3. MCP Client (`gateway-core`)

- [x] 3.1 Add exponential backoff retry logic to `McpClient::json_rpc_request`. Retry on transient transport errors (connect, timeout, 5xx). Do NOT retry on protocol errors or 4xx. Verify: unit tests for retry behavior.

## 4. MCP Registry (`gateway-core`)

- [x] 4.1 Prefix tool names with `server_id:` in `add_server()` to avoid collisions across servers. Store `original_name` from raw server response. Verify: collision prevention tests.

- [x] 4.2 Update `find_tool()` to accept both prefixed (`server_id:tool_name`) and original (`tool_name`) forms. Verify: find by prefixed name, find by original name.

- [x] 4.3 Update `invoke_tool()` to use `original_name` for governance checks and tool invocation. Verify: governance checks original name, not prefixed.

- [x] 4.4 Add `ToolCacheEntry` struct with TTL. Integrate cache into `list_tools()` — return cached tools when not expired, fall back to server-stored tools. Cache populated on `add_server()`, cleared on `remove_server()`. Verify: cache behavior tests.

- [x] 4.5 Add `reconnect_failed_servers()` method — retry all Error-status servers, update status on success/failure. Verify: reconnection tests.

## 5. MCP API Handlers (`gateway-api`)

- [x] 5.1 Add `require_admin_key` middleware — extract raw API key from Authorization header, check against `McpConfig.admin_keys`. Return 401 if missing, 403 if not admin. Verify: admin auth tests.

- [x] 5.2 Apply admin middleware to server management endpoints (POST/DELETE `/v1/mcp/servers`) via axum nested router. Verify: routes compile, middleware applied correctly.

- [x] 5.3 Update `list_tools` handler to filter by `original_name` for governance (not prefixed name). Verify: governance filtering tests.

## 6. Verification

- [x] 6.1 `cargo test --workspace` — 470 tests pass (3 Redis-dependent ignored)
- [x] 6.2 `cargo clippy --workspace -- -D warnings` — clean
- [x] 6.3 `cargo fmt --check` — clean
