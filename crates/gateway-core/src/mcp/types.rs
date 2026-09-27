use serde::{Deserialize, Serialize};
use std::fmt;

/// An MCP tool discovered from a server.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpTool {
    /// Tool name — prefixed as `{server_id}:{original_name}` in the registry.
    pub name: String,
    /// Human-readable description.
    pub description: String,
    /// JSON Schema for the tool's input parameters.
    pub input_schema: serde_json::Value,
    /// ID of the server this tool belongs to.
    pub server_id: String,
    /// The raw tool name from the MCP server, before any prefixing.
    #[serde(default)]
    pub original_name: String,
}

impl McpTool {
    /// Returns the prefixed tool name as `server_id:original_name`.
    pub fn prefixed_name(&self) -> String {
        format!("{}:{}", self.server_id, self.original_name)
    }
}

impl fmt::Display for McpTool {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (server: {})", self.original_name, self.server_id)
    }
}

/// Status of an MCP server connection.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum McpServerStatus {
    /// Connected and tools discovered.
    Connected,
    /// Disconnected or not yet connected.
    Disconnected,
    /// Last connection attempt failed.
    Error(String),
}

impl fmt::Display for McpServerStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Connected => write!(f, "connected"),
            Self::Disconnected => write!(f, "disconnected"),
            Self::Error(msg) => write!(f, "error: {msg}"),
        }
    }
}

/// A registered MCP server.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpServer {
    /// Unique server identifier.
    pub id: String,
    /// Server URL.
    pub url: String,
    /// Optional API key for authentication.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    /// Current connection status.
    pub status: McpServerStatus,
    /// Tools discovered from this server.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tools: Vec<McpTool>,
}

/// Request to invoke an MCP tool.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    /// Name of the tool to invoke.
    pub name: String,
    /// Arguments to pass to the tool.
    #[serde(default)]
    pub arguments: serde_json::Value,
}

/// Result of an MCP tool invocation.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolResult {
    /// Whether the call succeeded.
    pub success: bool,
    /// The tool output (on success) or error message (on failure).
    pub content: serde_json::Value,
    /// MIME type of the content, if known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
}

/// A tool governance rule (allow/deny lists).
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ToolRule {
    /// Tools explicitly allowed. None = all tools allowed (subject to deny list).
    pub allowed: Option<Vec<String>>,
    /// Tools explicitly denied. Takes precedence over allowed list.
    pub denied: Option<Vec<String>>,
}

/// Error type for MCP operations.
#[derive(Debug, thiserror::Error)]
pub enum McpError {
    #[error("MCP server '{0}' not found")]
    ServerNotFound(String),

    #[error("MCP tool '{0}' not found")]
    ToolNotFound(String),

    #[error("Tool access denied: {0}")]
    AccessDenied(String),

    #[error("MCP transport error: {0}")]
    Transport(String),

    #[error("MCP protocol error: {0}")]
    Protocol(String),

    #[error("MCP server '{server}' returned error: {message}")]
    ServerError { server: String, message: String },
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn mcp_tool_display() {
        let tool = McpTool {
            name: "s1:search".into(),
            description: "Search the web".into(),
            input_schema: json!({}),
            server_id: "s1".into(),
            original_name: "search".into(),
        };
        assert_eq!(tool.to_string(), "search (server: s1)");
    }

    #[test]
    fn mcp_tool_prefixed_name() {
        let tool = McpTool {
            name: "s1:search".into(),
            description: "Search the web".into(),
            input_schema: json!({}),
            server_id: "s1".into(),
            original_name: "search".into(),
        };
        assert_eq!(tool.prefixed_name(), "s1:search");
    }

    #[test]
    fn mcp_server_status_display() {
        assert_eq!(McpServerStatus::Connected.to_string(), "connected");
        assert_eq!(McpServerStatus::Disconnected.to_string(), "disconnected");
        assert_eq!(
            McpServerStatus::Error("timeout".into()).to_string(),
            "error: timeout"
        );
    }

    #[test]
    fn tool_result_serialization_roundtrip() {
        let result = ToolResult {
            success: true,
            content: json!({"output": "hello"}),
            content_type: Some("application/json".into()),
        };
        let json = serde_json::to_string(&result).unwrap();
        let parsed: ToolResult = serde_json::from_str(&json).unwrap();
        assert!(parsed.success);
        assert_eq!(parsed.content["output"], "hello");
    }

    #[test]
    fn tool_rule_defaults() {
        let rule = ToolRule::default();
        assert!(rule.allowed.is_none());
        assert!(rule.denied.is_none());
    }

    #[test]
    fn mcp_error_display() {
        let err = McpError::ToolNotFound("search".into());
        assert_eq!(err.to_string(), "MCP tool 'search' not found");

        let err = McpError::AccessDenied("admin".into());
        assert_eq!(err.to_string(), "Tool access denied: admin");

        let err = McpError::ServerError {
            server: "s1".into(),
            message: "internal".into(),
        };
        assert_eq!(err.to_string(), "MCP server 's1' returned error: internal");
    }

    #[test]
    fn mcp_server_serialization_skips_empty_fields() {
        let server = McpServer {
            id: "s1".into(),
            url: "https://example.com".into(),
            api_key: None,
            status: McpServerStatus::Connected,
            tools: vec![],
        };
        let json = serde_json::to_value(&server).unwrap();
        assert!(json.get("api_key").is_none());
        assert!(json.get("tools").is_none());
    }
}
