# Design — MCP Gateway

## Architecture

The MCP gateway adds two new modules:

1. **`gateway-core/src/mcp/`** — MCP client and types: server registry, tool discovery, tool invocation, governance.
2. **`gateway-api/src/handlers/mcp.rs`** — HTTP endpoints for MCP tool listing, invocation, server management.

LLM integration hooks into the existing chat handler: tool definitions are injected before proxying, tool calls intercepted in the stream and routed through the MCP client.

## Module Layout

```
gateway-core/src/mcp/
├── mod.rs              # Public re-exports
├── types.rs            # McpTool, ToolCall, ToolResult, McpServer, governance types
├── client.rs           # McpClient: HTTP-based MCP client (tools/list, tools/call)
├── registry.rs         # McpRegistry: thread-safe server + tool registry
└── governance.rs       # ToolGovernance: per-key/per-team allow/deny checks

gateway-api/src/handlers/
└── mcp.rs              # POST /v1/mcp/tools/list, /v1/mcp/tools/call,
                        # GET/POST/DELETE /v1/mcp/servers
```

## Key Types

### `McpTool` (gateway-core)
```rust
pub struct McpTool {
    pub name: String,
    pub description: String,
    pub input_schema: serde_json::Value,
    pub server_id: String,
}
```

### `McpServer` (gateway-core)
```rust
pub struct McpServer {
    pub id: String,
    pub url: String,
    pub status: McpServerStatus,
    pub tools: Vec<McpTool>,
}

pub enum McpServerStatus { Connected, Disconnected, Error(String) }
```

### `McpRegistry` (gateway-core)
```rust
pub struct McpRegistry {
    servers: RwLock<HashMap<String, McpServer>>,
    governance: RwLock<ToolGovernance>,
}
```

### `ToolGovernance` (gateway-core)
```rust
pub struct ToolGovernance {
    /// Per-key tool overrides: key_id → (allow_list, deny_list)
    pub key_rules: HashMap<String, ToolRule>,
    /// Per-team tool overrides: team → (allow_list, deny_list)
    pub team_rules: HashMap<String, ToolRule>,
}

pub struct ToolRule {
    pub allowed: Option<Vec<String>>,  // None = all allowed
    pub denied: Option<Vec<String>>,   // None = none denied
}
```

### `GatewayError` additions
```rust
#[error("MCP error: {0}")]
Mcp(String),

#[error("MCP server '{0}' not found")]
McpServerNotFound(String),

#[error("MCP tool '{0}' not found")]
McpToolNotFound(String),

#[error("Tool access denied: {0}")]
ToolAccessDenied(String),
```

## MCP Client Transport

HTTP+SSE based (not stdio). The client:
1. Sends JSON-RPC 2.0 requests to `POST {server_url}` 
2. Parses `tools/list` and `tools/call` responses
3. Handles errors per JSON-RPC error object

No external MCP SDK dependency — the protocol is simple JSON-RPC over HTTP.

## Config Schema

Add to `GatewayConfig`:
```rust
#[serde(default)]
pub mcp: McpConfig,
```

```yaml
mcp:
  servers:
    my-tools:
      url: "https://mcp-server.example.com"
      api_key: "${MCP_API_KEY}"   # optional auth
    local-tools:
      url: "http://localhost:3001"
  governance:
    keys:
      vk_abc123:
        allowed: ["search", "fetch"]
    teams:
      data-team:
        denied: ["admin_tool"]
```

## Tool Governance Flow

```
Request → Auth middleware (extract key/team)
        → MCP handler
        → ToolGovernance::is_allowed(tool_name, key_id, team)
        → allowed: McpRegistry::invoke(tool_name, args)
        → denied: 403 ToolAccessDenied
```

## LLM Integration Flow

```
LLM Request → Inject MCP tools as `tools` array → Forward to provider
LLM Response → If tool_call present → McpRegistry::invoke → Feed result back to LLM
```

This is deferred to a follow-up task (task 8) — the core MCP API is the priority.

## Observability

- `tracing::info!` on every tool call with tool name, server_id, key_id
- `tracing::warn!` on governance denials
- Prometheus counter: `mcp_tool_calls_total{tool, server, status}`
- OpenTelemetry span per tool call

## Error Handling

MCP errors map to `GatewayError` variants → HTTP status codes:
- Tool not found → 404
- Server not found → 404
- Tool denied → 403
- MCP transport error → 502
- Invalid request → 400

## Testing Strategy

- Unit tests for `ToolGovernance` (allow/deny precedence, empty rules)
- Unit tests for `McpRegistry` (add/remove servers, tool lookup)
- Unit tests for `McpClient` (mock HTTP responses for tools/list, tools/call)
- Integration tests for handlers (mock MCP server, test full request flow)
