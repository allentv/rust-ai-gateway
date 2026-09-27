# MCP Gateway

## Purpose
Provide native Model Context Protocol (MCP) support for the AI gateway, enabling AI agents to discover and use tools via the MCP protocol, with tool governance per virtual key and team.

## Status: Implemented

## Requirements

### Requirement: MCP Client Support
- The gateway MUST act as an MCP client, connecting to MCP servers to discover and invoke tools.
- The gateway MUST support MCP tool discovery via the `tools/list` method.
- The gateway MUST support MCP tool invocation via the `tools/call` method.
- The gateway MUST support MCP server registration via configuration.

#### Scenario: MCP tool discovery
- **WHEN** a request is made to discover MCP tools
- **THEN** the gateway returns the list of available MCP tools

#### Scenario: MCP tool invocation
- **WHEN** a request is made to invoke an MCP tool
- **THEN** the gateway invokes the tool and returns the result

### Requirement: MCP Server Support
- The gateway MUST act as an MCP server, exposing tools to AI agents.
- The gateway MUST support MCP server registration via configuration.
- The gateway MUST support MCP server authentication via API keys.

#### Scenario: MCP server registration
- **WHEN** a new MCP server is registered
- **THEN** the gateway adds the server to the registry and makes its tools available

#### Scenario: MCP server authentication
- **WHEN** a request is made to the MCP server
- **THEN** the gateway validates the API key and allows the request

### Requirement: Tool Governance
- The gateway MUST support tool governance per virtual key and team.
- The gateway MUST allow/deny specific tools per virtual key.
- The gateway MUST allow/deny specific tools per team.

#### Scenario: Tool allowed per virtual key
- **WHEN** a virtual key is allowed to use a specific tool
- **THEN** the gateway allows the tool invocation

#### Scenario: Tool denied per virtual key
- **WHEN** a virtual key is denied a specific tool
- **THEN** the gateway returns `403 Forbidden`

#### Scenario: Tool allowed per team
- **WHEN** a team is allowed to use a specific tool
- **THEN** the gateway allows the tool invocation

#### Scenario: Tool denied per team
- **WHEN** a team is denied a specific tool
- **THEN** the gateway returns `403 Forbidden`

### Requirement: MCP Gateway API
- The gateway MUST expose MCP gateway API endpoints for:
  - `POST /v1/mcp/tools/list` — list available tools
  - `POST /v1/mcp/tools/call` — invoke a tool
  - `POST /v1/mcp/servers` — register an MCP server
  - `GET /v1/mcp/servers` — list registered MCP servers
  - `DELETE /v1/mcp/servers/{id}` — remove an MCP server

#### Scenario: List MCP tools
- **WHEN** a request is made to `POST /v1/mcp/tools/list`
- **THEN** the gateway returns the list of available MCP tools

#### Scenario: Call MCP tool
- **WHEN** a request is made to `POST /v1/mcp/tools/call`
- **THEN** the gateway invokes the tool and returns the result

### Requirement: MCP Integration with LLM Routing
- The gateway MUST support MCP tool calls as part of LLM requests.
- The gateway MUST inject MCP tool definitions into LLM requests.
- The gateway MUST route MCP tool calls through the gateway.

#### Scenario: MCP tool in LLM request
- **WHEN** an LLM request includes MCP tool definitions
- **THEN** the gateway injects the tool definitions into the LLM request

#### Scenario: MCP tool call via LLM
- **WHEN** an LLM response includes a tool call
- **THEN** the gateway routes the tool call through the gateway

### Requirement: MCP Observability
- The gateway MUST log all MCP tool calls with metadata.
- The gateway MUST expose Prometheus metrics for MCP tool calls.
- The gateway MUST support OpenTelemetry tracing for MCP tool calls.

#### Scenario: MCP tool call logged
- **WHEN** an MCP tool is invoked
- **THEN** the gateway logs the tool call with metadata

#### Scenario: MCP metrics exposed
- **WHEN** Prometheus scrapes the gateway
- **THEN** the gateway exposes metrics for MCP tool calls

## Non-Goals
- This spec does not cover AI model training or fine-tuning.
- This spec does not cover AI agent orchestration (see A2A spec).
- This spec does not cover Kubernetes operator (see kagent integration spec).