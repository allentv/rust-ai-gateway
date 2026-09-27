# MCP API

## Purpose
Expose HTTP endpoints for MCP tool listing, invocation, and server management, with per-key and per-team governance.

## Requirements

### Requirement: Tool listing endpoint
- The gateway MUST expose `POST /v1/mcp/tools/list` to list available tools.
- The response MUST include tool name, description, input schema, and originating server.
- The endpoint MUST respect tool governance rules for the requesting API key.

#### Scenario: List tools with governance
- **WHEN** a key has only some tools allowed
- **THEN** the response contains only the allowed tools

### Requirement: Tool invocation endpoint
- The gateway MUST expose `POST /v1/mcp/tools/call` to invoke a tool.
- The request MUST include `name` and `arguments`.
- The endpoint MUST enforce tool governance (403 for denied tools).
- The endpoint MUST return tool results or error details.

#### Scenario: Call allowed tool
- **WHEN** a key calls an allowed tool
- **THEN** the gateway invokes the tool and returns the result

#### Scenario: Call denied tool
- **WHEN** a key calls a denied tool
- **THEN** the gateway returns 403 Forbidden

### Requirement: Server management endpoints
- The gateway MUST expose `POST /v1/mcp/servers` to register a server at runtime.
- The gateway MUST expose `GET /v1/mcp/servers` to list registered servers.
- The gateway MUST expose `DELETE /v1/mcp/servers/{id}` to remove a server.
- Server management endpoints MUST require admin-level API key.

#### Scenario: Register server
- **WHEN** a valid server URL is provided
- **THEN** the gateway connects to the server, discovers tools, and adds it to the registry

#### Scenario: Remove server
- **WHEN** a server is removed
- **THEN** the gateway disconnects from the server and removes its tools from the registry

### Requirement: Tool governance
- The gateway MUST support `allowed_tools` and `denied_tools` lists per virtual key.
- The gateway MUST support `allowed_tools` and `denied_tools` lists per team.
- Deny lists take precedence over allow lists.
- If no governance is configured, all tools are allowed.

#### Scenario: Key-level allow list
- **WHEN** a key has `allowed_tools: ["search", "fetch"]`
- **THEN** only `search` and `fetch` tools are available to that key

#### Scenario: Team-level deny list
- **WHEN** a team has `denied_tools: ["admin_tool"]`
- **THEN** `admin_tool` is unavailable to all keys in that team

#### Scenario: Deny overrides allow
- **WHEN** a key allows `search` but the team denies `search`
- **THEN** `search` is denied (team deny takes precedence)

### Requirement: LLM integration
- The gateway MUST inject MCP tool definitions into LLM requests as tools/functions.
- The gateway MUST intercept LLM tool-call responses and route them through the MCP gateway.
- Tool call results MUST be returned to the LLM to continue the conversation.

#### Scenario: Tool in LLM request
- **WHEN** an LLM request is proxied through the gateway
- **THEN** MCP tool definitions are injected into the request's tools array

#### Scenario: LLM tool call routed
- **WHEN** an LLM response includes a tool call
- **THEN** the gateway invokes the tool via MCP and feeds the result back to the LLM
