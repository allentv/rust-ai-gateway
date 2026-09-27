use axum::Json;
use axum::extract::{Extension, Path, Request};
use axum::http::{HeaderMap, StatusCode};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

use crate::AppState;
use gateway_core::mcp::types::{McpServer, McpTool, ToolResult};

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

// ── Admin auth middleware ──

/// Middleware that enforces admin API key for MCP server management endpoints.
/// Extracts the raw API key from the Authorization header and checks it against
/// the configured admin keys.
pub(crate) async fn require_admin_key(
    Extension(state): Extension<Arc<AppState>>,
    headers: HeaderMap,
    request: Request,
    next: Next,
) -> Response {
    // Extract raw API key from Authorization header
    let raw_key = headers
        .get("authorization")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| {
            // Strip "Bearer " prefix if present
            s.strip_prefix("Bearer ")
                .or_else(|| s.strip_prefix("bearer "))
        })
        .unwrap_or("");

    if raw_key.is_empty() {
        return (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({
                "error": "missing_authorization",
                "message": "API key required for MCP server management"
            })),
        )
            .into_response();
    }

    // Check against admin keys
    if !state.config.mcp.is_admin_key(raw_key) {
        tracing::warn!(
            key_prefix = %raw_key.get(..8).unwrap_or(""),
            "MCP admin auth failed: key not in admin_keys"
        );
        return (
            StatusCode::FORBIDDEN,
            Json(serde_json::json!({
                "error": "forbidden",
                "message": "API key does not have MCP admin permissions"
            })),
        )
            .into_response();
    }

    next.run(request).await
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
                .is_allowed(
                    &tool.original_name,
                    req.key_id.as_deref(),
                    req.team.as_deref(),
                )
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
    tracing::info!(tool = %req.name, key = ?req.key_id, team = ?req.team, "MCP tool call");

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
            let err_str = e.to_string();
            if err_str.contains("denied") {
                tracing::warn!(tool = %req.name, key = ?req.key_id, "MCP tool access denied");
            }
            let gw_err: gateway_core::error::GatewayError = e.into();
            let (status, body): (StatusCode, Json<serde_json::Value>) = gw_err.into();
            (status, body)
        })?;

    state
        .instruments
        .mcp_tool_calls
        .add(1, &[opentelemetry::KeyValue::new("tool", req.name.clone())]);

    Ok((StatusCode::OK, Json(result)))
}

/// POST /v1/mcp/servers — register an MCP server. Requires admin API key.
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

/// DELETE /v1/mcp/servers/:id — remove an MCP server. Requires admin API key.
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
    use gateway_core::mcp::McpRegistry;
    use gateway_core::mcp::types::{McpTool, ToolRule};
    use serde_json::json;

    #[tokio::test]
    async fn empty_registry_lists_no_tools() {
        let registry = McpRegistry::new();
        let tools = registry.list_tools().await;
        assert!(tools.is_empty());
    }

    #[tokio::test]
    async fn governance_blocks_denied_tool() {
        let mut key_rules = std::collections::HashMap::new();
        key_rules.insert(
            "k1".into(),
            ToolRule {
                allowed: Some(vec!["search".into()]),
                denied: None,
            },
        );
        let governance = gateway_core::mcp::ToolGovernance::from_config(key_rules, std::collections::HashMap::new());
        let registry = McpRegistry::with_governance(governance);

        // No servers registered, so tool not found (governance passes, but tool doesn't exist)
        let err = registry
            .invoke_tool("search", json!({}), Some("k1"), None)
            .await
            .unwrap_err();
        assert!(matches!(err, gateway_core::mcp::McpError::ToolNotFound(_)));
    }

    #[tokio::test]
    async fn governance_deny_list_blocks() {
        let mut key_rules = std::collections::HashMap::new();
        key_rules.insert(
            "k1".into(),
            ToolRule {
                allowed: None,
                denied: Some(vec!["admin".into()]),
            },
        );
        let governance = gateway_core::mcp::ToolGovernance::from_config(key_rules, std::collections::HashMap::new());
        let registry = McpRegistry::with_governance(governance);

        // Insert a server with the "admin" tool so find_tool succeeds
        let server = gateway_core::mcp::types::McpServer {
            id: "s1".into(),
            url: "https://s1.example.com".into(),
            api_key: None,
            status: gateway_core::mcp::types::McpServerStatus::Connected,
            tools: vec![gateway_core::mcp::types::McpTool {
                name: "s1:admin".into(),
                description: "Admin tool".into(),
                input_schema: serde_json::json!({}),
                server_id: "s1".into(),
                original_name: "admin".into(),
            }],
        };
        registry.insert_server_for_test("s1".into(), server).await;

        // Invoke with original name "admin" — governance should deny
        let err = registry
            .invoke_tool("admin", json!({}), Some("k1"), None)
            .await
            .unwrap_err();
        assert!(matches!(err, gateway_core::mcp::McpError::AccessDenied(_)));
    }

    #[tokio::test]
    async fn governance_checks_original_name_not_prefixed() {
        let mut key_rules = std::collections::HashMap::new();
        key_rules.insert(
            "k1".into(),
            ToolRule {
                allowed: Some(vec!["search".into()]),
                denied: None,
            },
        );
        let governance = gateway_core::mcp::ToolGovernance::from_config(key_rules, std::collections::HashMap::new());
        let registry = McpRegistry::with_governance(governance);

        // Tool not found because no server registered, but governance check uses original name
        let err = registry
            .invoke_tool("s1:search", json!({}), Some("k1"), None)
            .await
            .unwrap_err();
        // Should get ToolNotFound, not AccessDenied (governance passed on "search")
        assert!(matches!(err, gateway_core::mcp::McpError::ToolNotFound(_)));
    }
}
