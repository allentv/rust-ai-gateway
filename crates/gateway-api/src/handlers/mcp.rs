use axum::Json;
use axum::extract::{Extension, Path};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::AppState;
use gateway_core::mcp::types::{McpServer, McpTool, ToolCall, ToolResult};

// ── Request / Response types ──

#[derive(Debug, Deserialize)]
pub struct ToolListRequest {
    /// Optional key ID for governance filtering.
    #[serde(default)]
    pub key_id: Option<String>,
    /// Optional team for governance filtering.
    #[serde(default)]
    pub team: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ToolListResponse {
    pub tools: Vec<McpTool>,
}

#[derive(Debug, Deserialize)]
pub struct ToolCallRequest {
    /// Tool name to invoke.
    pub name: String,
    /// Arguments to pass to the tool.
    #[serde(default)]
    pub arguments: serde_json::Value,
    /// Optional key ID for governance filtering.
    #[serde(default)]
    pub key_id: Option<String>,
    /// Optional team for governance filtering.
    #[serde(default)]
    pub team: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RegisterServerRequest {
    /// Server ID (unique name).
    pub id: String,
    /// Server URL.
    pub url: String,
    /// Optional API key for authentication.
    #[serde(default)]
    pub api_key: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ServerListResponse {
    pub servers: Vec<McpServer>,
}

#[derive(Debug, Serialize)]
pub struct MessageResponse {
    pub message: String,
}

// ── Handlers ──

/// POST /v1/mcp/tools/list — list available MCP tools.
pub async fn list_tools(
    Extension(state): Extension<Arc<AppState>>,
    Json(req): Json<ToolListRequest>,
) -> impl IntoResponse {
    let mut tools = state.mcp_registry.list_tools().await;

    // Apply governance filtering if key/team provided
    if req.key_id.is_some() || req.team.is_some() {
        let governance = state.mcp_registry.governance().await;
        tools.retain(|tool| {
            governance
                .is_allowed(&tool.name, req.key_id.as_deref(), req.team.as_deref())
                .is_ok()
        });
    }

    Json(ToolListResponse { tools })
}

/// POST /v1/mcp/tools/call — invoke an MCP tool.
pub async fn call_tool(
    Extension(state): Extension<Arc<AppState>>,
    Json(req): Json<ToolCallRequest>,
) -> Result<(StatusCode, Json<ToolResult>), (StatusCode, Json<serde_json::Value>)> {
    let result = state
        .mcp_registry
        .invoke_tool(
            &req.name,
            req.arguments,
            req.key_id.as_deref(),
            req.team.as_deref(),
        )
        .await
        .map_err(|e| {
            let gw_err: gateway_core::error::GatewayError = e.into();
            let (status, body): (StatusCode, Json<serde_json::Value>) = gw_err.into();
            (status, body)
        })?;

    Ok((StatusCode::OK, Json(result)))
}

/// POST /v1/mcp/servers — register an MCP server.
pub async fn register_server(
    Extension(state): Extension<Arc<AppState>>,
    Json(req): Json<RegisterServerRequest>,
) -> Result<(StatusCode, Json<McpServer>), (StatusCode, Json<serde_json::Value>)> {
    let server = state
        .mcp_registry
        .add_server(req.id, req.url, req.api_key)
        .await
        .map_err(|e| {
            let gw_err: gateway_core::error::GatewayError = e.into();
            let (status, body): (StatusCode, Json<serde_json::Value>) = gw_err.into();
            (status, body)
        })?;

    Ok((StatusCode::CREATED, Json(server)))
}

/// GET /v1/mcp/servers — list registered MCP servers.
pub async fn list_servers(Extension(state): Extension<Arc<AppState>>) -> impl IntoResponse {
    let servers = state.mcp_registry.list_servers().await;
    Json(ServerListResponse { servers })
}

/// DELETE /v1/mcp/servers/:id — remove an MCP server.
pub async fn remove_server(
    Extension(state): Extension<Arc<AppState>>,
    Path(id): Path<String>,
) -> Result<(StatusCode, Json<MessageResponse>), (StatusCode, Json<serde_json::Value>)> {
    state.mcp_registry.remove_server(&id).await.map_err(|e| {
        let gw_err: gateway_core::error::GatewayError = e.into();
        let (status, body): (StatusCode, Json<serde_json::Value>) = gw_err.into();
        (status, body)
    })?;

    Ok((
        StatusCode::OK,
        Json(MessageResponse {
            message: format!("Server '{id}' removed"),
        }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gateway_core::mcp::types::{McpServer, McpServerStatus, McpTool};
    use gateway_core::mcp::{McpRegistry, ToolGovernance};
    use serde_json::json;

    fn test_state() -> Arc<AppState> {
        let registry = McpRegistry::new();
        // Pre-populate a server with tools
        let server = McpServer {
            id: "s1".into(),
            url: "https://s1.example.com".into(),
            api_key: None,
            status: McpServerStatus::Connected,
            tools: vec![
                McpTool {
                    name: "search".into(),
                    description: "Search".into(),
                    input_schema: json!({}),
                    server_id: "s1".into(),
                },
                McpTool {
                    name: "fetch".into(),
                    description: "Fetch".into(),
                    input_schema: json!({}),
                    server_id: "s1".into(),
                },
            ],
        };
        // We need to block_on for the registry
        let rt = tokio::runtime::Handle::current();
        rt.block_on(async {
            registry.servers().write().await.insert("s1".into(), server);
        });

        Arc::new(AppState {
            mcp_registry: Arc::new(registry),
            // ... other fields would be needed for a full AppState
        })
    }

    #[tokio::test]
    async fn list_tools_returns_all() {
        // Test that list_tools returns tools from connected servers
        let registry = McpRegistry::new();
        let server = McpServer {
            id: "s1".into(),
            url: "https://s1.example.com".into(),
            api_key: None,
            status: McpServerStatus::Connected,
            tools: vec![McpTool {
                name: "search".into(),
                description: "Search".into(),
                input_schema: json!({}),
                server_id: "s1".into(),
            }],
        };
        registry.servers().write().await.insert("s1".into(), server);

        let tools = registry.list_tools().await;
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].name, "search");
    }
}
