# Proposal: MCP API & Client Spec Implementation

## What

Implement the remaining requirements from the `mcp-api` and `mcp-client` specs that were not covered by the archived `mcp-gateway` change.

## Why

The `mcp-gateway` change implemented core MCP support (client, registry, governance, API handlers) but left several spec requirements unimplemented:

- **mcp-client**: Tool list caching with TTL, server-prefixed tool names to avoid collisions, reconnection/retry logic
- **mcp-api**: Admin API key enforcement for server management endpoints

## Scope

### In scope
- Tool list caching with configurable TTL in `McpConfig`
- Server-prefixed tool names (`server_id:tool_name`) to prevent cross-server collisions
- Exponential backoff retry in `McpClient` for transient transport errors
- Server reconnection via `McpRegistry::reconnect_failed_servers()`
- Admin API key enforcement on POST/DELETE `/v1/mcp/servers`
- Governance checks using original (unprefixed) tool names

### Out of scope
- LLM tool-call routing (intercepting tool-call responses and routing through MCP) — requires streaming response interception, separate feature
- SSE transport (current implementation uses HTTP JSON-RPC 2.0)
