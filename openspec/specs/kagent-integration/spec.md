# kagent Integration

## Purpose
Provide integration with kagent.dev, the Kubernetes-native agent runtime, enabling the AI gateway to deploy and manage AI agents on Kubernetes with declarative CRDs, GitOps, and RBAC.

## Requirements

### Requirement: kagent CRD Support
- The gateway MUST support kagent CRDs (Custom Resource Definitions) for defining AI agents.
- The gateway MUST support kagent CRD types: `Agent`, `AgentTool`, `AgentPolicy`.
- The gateway MUST validate kagent CRDs before applying them.

#### Scenario: kagent Agent CRD
- **WHEN** a kagent `Agent` CRD is applied
- **THEN** the gateway validates and applies the agent configuration

#### Scenario: kagent AgentTool CRD
- **WHEN** a kagent `AgentTool` CRD is applied
- **THEN** the gateway validates and applies the tool configuration

#### Scenario: kagent AgentPolicy CRD
- **WHEN** a kagent `AgentPolicy` CRD is applied
- **THEN** the gateway validates and applies the policy configuration

### Requirement: kagent Runtime Integration
- The gateway MUST integrate with kagent runtime for deploying AI agents on Kubernetes.
- The gateway MUST support kagent's Agent Substrate runtime for fast startup and efficient resource usage.
- The gateway MUST support kagent's BYO framework integration (LangGraph, CrewAI, Google ADK).

#### Scenario: kagent runtime deployment
- **WHEN** a kagent agent is deployed
- **THEN** the gateway uses kagent runtime to deploy the agent

#### Scenario: BYO framework integration
- **WHEN** a kagent agent uses a BYO framework
- **THEN** the gateway integrates with the framework

### Requirement: kagent MCP Integration
- The gateway MUST integrate with kagent's MCP (Model Context Protocol) support.
- The gateway MUST support kagent's MCP tool servers (OpenClaw, NemoClaw, kmcp).
- The gateway MUST support kagent's MCP gateway for tool governance.

#### Scenario: kagent MCP tool server
- **WHEN** a kagent agent uses an MCP tool server
- **THEN** the gateway routes the tool calls through the MCP gateway

#### Scenario: kagent MCP gateway
- **WHEN** a kagent agent uses the MCP gateway
- **THEN** the gateway enforces tool governance per virtual key and team

### Requirement: kagent A2A Integration
- The gateway MUST integrate with kagent's A2A (Agent-to-Agent) support.
- The gateway MUST support kagent's A2A agent discovery and invocation.
- The gateway MUST support kagent's A2A governance.

#### Scenario: kagent A2A agent discovery
- **WHEN** a kagent agent discovers other A2A agents
- **THEN** the gateway routes the discovery request through the A2A gateway

#### Scenario: kagent A2A agent invocation
- **WHEN** a kagent agent invokes another A2A agent
- **THEN** the gateway routes the invocation through the A2A gateway

### Requirement: kagent Observability
- The gateway MUST integrate with kagent's observability features.
- The gateway MUST support kagent's OpenTelemetry tracing and Prometheus metrics.
- The gateway MUST support kagent's structured logging.

#### Scenario: kagent observability integration
- **WHEN** a kagent agent is deployed
- **THEN** the gateway integrates with kagent's observability features

### Requirement: kagent GitOps Integration
- The gateway MUST support kagent's GitOps workflow for managing AI agents.
- The gateway MUST support kagent's declarative CRDs for GitOps.
- The gateway MUST support kagent's kubectl and Helm integration.

#### Scenario: kagent GitOps deployment
- **WHEN** a kagent agent is deployed via GitOps
- **THEN** the gateway applies the agent configuration from Git

#### Scenario: kagent kubectl integration
- **WHEN** a kagent agent is managed via kubectl
- **THEN** the gateway applies the agent configuration from kubectl

### Requirement: kagent Security
- The gateway MUST integrate with kagent's security features.
- The gateway MUST support kagent's RBAC and security hardening.
- The gateway MUST support kagent's sandbox and security isolation.

#### Scenario: kagent security integration
- **WHEN** a kagent agent is deployed
- **THEN** the gateway integrates with kagent's security features

## Non-Goals
- This spec does not cover AI model training or fine-tuning.
- This spec does not cover AI agent orchestration beyond kagent integration.
- This spec does not cover web UI (see web-ui spec).