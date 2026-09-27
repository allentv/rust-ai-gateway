# Tasks — MCP Gateway

## 1. Config schema (`gateway-config`)

- [ ] 1.1 Add `McpConfig`, `McpServerConfig`, and `McpGovernanceConfig` structs to `gateway-config/src/schema/`. Add `mcp: McpConfig` field to `GatewayConfig` with `#[serde(default)]`. Verify: serde roundtrip tests (default config, config with servers, config with governance).

- [ ] 1.2 Add validation: server URLs must be valid, governance key/team IDs must be non-empty. Verify: `validate()` rejects invalid URLs and empty IDs.

## 2. MCP types (`gateway-core`)

- [ ] 2.1 Create `gateway-core/src/mcp/` module with `mod.rs` and `types.rs`. Define `McpTool`, `McpServer`, `McpServerStatus`, `ToolCall`, `ToolResult`, `ToolRule`, `ToolGovernance` structs. Verify: basic construction and Display tests.

## 3. Tool governance (`gateway-core`)

- [ ] 3.1 Create `governance.rs` with `ToolGovernance::is_allowed(tool_name, key_id, team) → bool`. Implement precedence: team deny > team allow > key deny > key allow > default (all allowed). Verify: unit tests for all precedence combinations.

## 4. MCP registry (`gateway-core`)

- [ ] 4.1 Create `registry.rs` with `McpRegistry` backed by `RwLock<HashMap<String, McpServer>>`. Methods: `add_server`, `remove_server`, `list_servers`, `find_tool`, `list_tools`. Verify: unit tests for add/remove/find/list.

## 5. MCP client (`gateway-core`)

- [ ] 5.1 Create `client.rs` with `McpClient` — HTTP JSON-RPC 2.0 client. Methods: `discover_tools(url, api_key) → Vec<McpTool>`, `call_tool(url, api_key, name, args) → ToolResult`. Use `reqwest::Client` for HTTP. Verify: unit tests with mock HTTP server (use `wiremock` or hand-rolled test double).

- [ ] 5.2 Add `McpError` variant to `GatewayError` in `gateway-core/src/error/mod.rs` with appropriate `status_code()` mapping (502 for transport, 404 for not found, 403 for denied). Verify: error mapping tests.

## 6. MCP API handlers (`gateway-api`)

- [ ] 6.1 Create `handlers/mcp.rs` with endpoints:
  - `POST /v1/mcp/tools/list` — list tools (respect governance)
  - `POST /v1/mcp/tools/call` — invoke tool (enforce governance)
  - `POST /v1/mcp/servers` — register server (admin only)
  - `GET /v1/mcp/servers` — list servers
  - `DELETE /v1/mcp/servers/:id` — remove server (admin only)
  Verify: unit tests for each endpoint (mock registry, governance).

- [ ] 6.2 Register MCP routes in `router.rs` under `/v1/mcp/*`. Add `mcp_registry: Arc<McpRegistry>` to `AppState`. Initialize registry in `startup.rs`. Verify: `cargo test -p gateway-api` passes.

## 7. Observability

- [ ] 7.1 Add `tracing::info!` on tool calls (tool name, server, key). Add `tracing::warn!` on governance denials. Add `mcp_tool_calls_total` counter to `GatewayInstruments`. Verify: instrument recording in unit tests.

## 8. LLM integration (deferred)

- [ ] 8.1 Inject MCP tool definitions into LLM requests (chat handler). Intercept tool-call responses and route through MCP registry. Feed results back. Verify: end-to-end test with mock MCP server and mock LLM provider.

## 9. Documentation

- [ ] 9.1 Update `config/example.yaml` with `mcp` section. Update spec status to Implemented. Verify: `cargo clippy --workspace -- -D warnings` and `cargo test --workspace` green.

## 10. Sign-off

- [ ] 10.1 `mise run check` (fmt + clippy + tests) green across workspace.
- [ ] 10.2 Smoke test: start gateway, register MCP server via API, list tools, call a tool, verify governance deny returns 403.
