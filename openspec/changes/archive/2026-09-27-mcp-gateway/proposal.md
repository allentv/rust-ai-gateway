## Why

AI agents increasingly need tool-use capabilities via the Model Context Protocol (MCP). The gateway should natively support MCP — both as a client connecting to external MCP servers and as a server exposing tools — with per-key and per-team governance to control which tools are available.

## What Changes

- **New MCP client module** in `gateway-core`: connect to external MCP servers, discover tools (`tools/list`), invoke tools (`tools/call`), manage server lifecycle.
- **New MCP server module** in `gateway-api`: expose MCP tools to AI agents with API-key authentication.
- **Tool governance**: allow/deny specific tools per virtual key and per team, enforced at the gateway level.
- **MCP HTTP API endpoints** in `gateway-api`:
  - `POST /v1/mcp/tools/list` — list available tools
  - `POST /v1/mcp/tools/call` — invoke a tool
  - `POST /v1/mcp/servers` — register an MCP server
  - `GET /v1/mcp/servers` — list registered servers
  - `DELETE /v1/mcp/servers/{id}` — remove a server
- **LLM integration**: inject MCP tool definitions into LLM requests, route tool calls through the gateway.
- **Observability**: log MCP tool calls, expose Prometheus metrics, OpenTelemetry tracing spans.
- **Config schema**: `mcp` section in `GatewayConfig` for server definitions and governance rules.

## Capabilities

### New Capabilities
- `mcp-client`: MCP client that connects to external MCP servers, discovers and invokes tools
- `mcp-api`: HTTP endpoints for MCP tool listing, invocation, and server management

### Modified Capabilities
- `http-api`: New MCP endpoints added to the existing API surface
- `authentication`: Tool governance checks integrated into auth middleware
- `configuration`: New `mcp` config section with server definitions and governance rules
