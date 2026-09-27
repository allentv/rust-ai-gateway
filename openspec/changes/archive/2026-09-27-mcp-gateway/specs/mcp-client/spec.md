# MCP Client

## Purpose
Connect to external MCP servers to discover and invoke tools, enabling AI agents to use tools provided by third-party MCP servers through the gateway.

## Requirements

### Requirement: MCP server connection
- The gateway MUST connect to MCP servers via HTTP/SSE transport.
- The gateway MUST manage connection lifecycle (connect, reconnect, disconnect).
- The gateway MUST support multiple concurrent server connections.

#### Scenario: Connect to MCP server
- **WHEN** an MCP server is registered with a valid URL
- **THEN** the gateway establishes a connection and discovers available tools

#### Scenario: Server unavailable
- **WHEN** an MCP server is unreachable
- **THEN** the gateway logs a warning and marks the server as unavailable, continuing to serve other servers

### Requirement: Tool discovery
- The gateway MUST discover tools from connected MCP servers via `tools/list`.
- The gateway MUST cache tool lists with configurable TTL.
- The gateway MUST merge tools from multiple servers into a unified tool registry.

#### Scenario: Discover tools from single server
- **WHEN** a single MCP server is connected
- **THEN** the gateway returns the tool list from that server

#### Scenario: Merge tools from multiple servers
- **WHEN** multiple MCP servers are connected
- **THEN** the gateway returns a merged tool list with server-prefixed tool names to avoid collisions

### Requirement: Tool invocation
- The gateway MUST invoke MCP tools via `tools/call`.
- The gateway MUST route tool calls to the correct server based on tool name.
- The gateway MUST return tool results in the standard MCP response format.

#### Scenario: Invoke tool successfully
- **WHEN** a valid tool call is made
- **THEN** the gateway routes the call to the originating server and returns the result

#### Scenario: Tool not found
- **WHEN** a tool call references a non-existent tool
- **THEN** the gateway returns a clear error indicating the tool was not found

### Requirement: Server registry
- The gateway MUST maintain a registry of MCP servers with their status and tool lists.
- The gateway MUST expose server status (connected, disconnected, error).

#### Scenario: List registered servers
- **WHEN** a request lists MCP servers
- **THEN** the gateway returns each server's ID, URL, status, and tool count
