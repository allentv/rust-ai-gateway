# A2A Gateway

## Purpose
Provide native Agent-to-Agent (A2A) protocol support for the AI gateway, enabling agents to discover and communicate with each other via the A2A protocol, with governance and observability.

## Requirements

### Requirement: A2A Client Support
- The gateway MUST act as an A2A client, connecting to A2A agents to discover and invoke them.
- The gateway MUST support A2A agent discovery via the `agent/list` method.
- The gateway MUST support A2A agent invocation via the `task/send` method.
- The gateway MUST support A2A agent registration via configuration.

#### Scenario: A2A agent discovery
- **WHEN** a request is made to discover A2A agents
- **THEN** the gateway returns the list of available A2A agents

#### Scenario: A2A agent invocation
- **WHEN** a request is made to invoke an A2A agent
- **THEN** the gateway invokes the agent and returns the result

### Requirement: A2A Server Support
- The gateway MUST act as an A2A server, exposing agents to other agents.
- The gateway MUST support A2A agent registration via configuration.
- The gateway MUST support A2A agent authentication via API keys.

#### Scenario: A2A agent registration
- **WHEN** a new A2A agent is registered
- **THEN** the gateway adds the agent to the registry and makes it available

#### Scenario: A2A agent authentication
- **WHEN** a request is made to the A2A agent
- **THEN** the gateway validates the API key and allows the request

### Requirement: A2A Agent Cards
- The gateway MUST support A2A agent cards describing agent capabilities.
- The gateway MUST expose agent cards at `/.well-known/agent.json`.
- Agent cards MUST include: name, description, skills, default content type, parameters, and authentication.

#### Scenario: Agent card exposure
- **WHEN** a request is made to `/.well-known/agent.json`
- **THEN** the gateway returns the agent card

#### Scenario: Agent card validation
- **WHEN** an agent card is registered
- **THEN** the gateway validates the agent card structure

### Requirement: A2A Governance
- The gateway MUST support A2A governance per virtual key and team.
- The gateway MUST allow/deny specific agents per virtual key.
- The gateway MUST allow/deny specific agents per team.

#### Scenario: Agent allowed per virtual key
- **WHEN** a virtual key is allowed to use a specific agent
- **THEN** the gateway allows the agent invocation

#### Scenario: Agent denied per virtual key
- **WHEN** a virtual key is denied a specific agent
- **THEN** the gateway returns `403 Forbidden`

#### Scenario: Agent allowed per team
- **WHEN** a team is allowed to use a specific agent
- **THEN** the gateway allows the agent invocation

#### Scenario: Agent denied per team
- **WHEN** a team is denied a specific agent
- **THEN** the gateway returns `403 Forbidden`

### Requirement: A2A Gateway API
- The gateway MUST expose A2A gateway API endpoints for:
  - `POST /v1/a2a/agents/list` — list available agents
  - `POST /v1/a2a/agents/invoke` — invoke an agent
  - `POST /v1/a2a/agents/register` — register an agent
  - `GET /v1/a2a/agents` — list registered agents
  - `DELETE /v1/a2a/agents/{id}` — remove an agent

#### Scenario: List A2A agents
- **WHEN** a request is made to `POST /v1/a2a/agents/list`
- **THEN** the gateway returns the list of available A2A agents

#### Scenario: Invoke A2A agent
- **WHEN** a request is made to `POST /v1/a2a/agents/invoke`
- **THEN** the gateway invokes the agent and returns the result

### Requirement: A2A Integration with MCP
- The gateway MUST support A2A agents that use MCP tools.
- The gateway MUST route A2A agent tool calls through the MCP gateway.
- The gateway MUST support A2A agents that are MCP servers.

#### Scenario: A2A agent with MCP tools
- **WHEN** an A2A agent uses MCP tools
- **THEN** the gateway routes the tool calls through the MCP gateway

#### Scenario: A2A agent as MCP server
- **WHEN** an A2A agent is also an MCP server
- **THEN** the gateway exposes the agent as an MCP server

### Requirement: A2A Observability
- The gateway MUST log all A2A agent calls with metadata.
- The gateway MUST expose Prometheus metrics for A2A agent calls.
- The gateway MUST support OpenTelemetry tracing for A2A agent calls.

#### Scenario: A2A agent call logged
- **WHEN** an A2A agent is invoked
- **THEN** the gateway logs the agent call with metadata

#### Scenario: A2A metrics exposed
- **WHEN** Prometheus scrapes the gateway
- **THEN** the gateway exposes metrics for A2A agent calls

## Non-Goals
- This spec does not cover AI model training or fine-tuning.
- This spec does not cover AI agent orchestration beyond A2A protocol.
- This spec does not cover Kubernetes operator (see kagent integration spec).