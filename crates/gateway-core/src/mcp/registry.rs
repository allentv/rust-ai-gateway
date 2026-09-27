use std::collections::HashMap;
use std::sync::Arc;

use tokio::sync::RwLock;

use super::client::McpClient;
use super::governance::ToolGovernance;
use super::types::{McpError, McpServer, McpServerStatus, McpTool, ToolCall, ToolResult};

/// Thread-safe registry of MCP servers and their tools.
pub struct McpRegistry {
    servers: RwLock<HashMap<String, McpServer>>,
    governance: RwLock<ToolGovernance>,
    client: McpClient,
}

impl McpRegistry {
    /// Create an empty registry.
    pub fn new() -> Self {
        Self {
            servers: RwLock::new(HashMap::new()),
            governance: RwLock::new(ToolGovernance::default()),
            client: McpClient::new(),
        }
    }

    /// Create a registry pre-loaded with governance rules.
    pub fn with_governance(governance: ToolGovernance) -> Self {
        Self {
            servers: RwLock::new(HashMap::new()),
            governance: RwLock::new(governance),
            client: McpClient::new(),
        }
    }

    /// Replace the governance rules (e.g., on config reload).
    pub async fn set_governance(&self, governance: ToolGovernance) {
        *self.governance.write().await = governance;
    }

    /// Get a reference to the current governance rules.
    pub async fn governance(&self) -> ToolGovernance {
        self.governance.read().await.clone()
    }

    /// Register a server and discover its tools.
    pub async fn add_server(&self, id: String, url: String, api_key: Option<String>) -> Result<McpServer, McpError> {
        // Discover tools from the server
        let tools = match self.client.discover_tools(&url, api_key.as_deref()).await {
            Ok(tools) => tools,
            Err(e) => {
                let server = McpServer {
                    id: id.clone(),
                    url,
                    api_key,
                    status: McpServerStatus::Error(e.to_string()),
                    tools: vec![],
                };
                self.servers.write().await.insert(id, server.clone());
                return Ok(server);
            }
        };

        let server = McpServer {
            id: id.clone(),
            url,
            api_key,
            status: McpServerStatus::Connected,
            tools,
        };

        self.servers.write().await.insert(id, server.clone());
        Ok(server)
    }

    /// Remove a server and its tools.
    pub async fn remove_server(&self, id: &str) -> Result<McpServer, McpError> {
        self.servers
            .write()
            .await
            .remove(id)
            .ok_or_else(|| McpError::ServerNotFound(id.to_string()))
    }

    /// List all registered servers.
    pub async fn list_servers(&self) -> Vec<McpServer> {
        self.servers.read().await.values().cloned().collect()
    }

    /// Get a server by ID.
    pub async fn get_server(&self, id: &str) -> Option<McpServer> {
        self.servers.read().await.get(id).cloned()
    }

    /// List all tools across all connected servers.
    pub async fn list_tools(&self) -> Vec<McpTool> {
        self.servers
            .read()
            .await
            .values()
            .filter(|s| s.status == McpServerStatus::Connected)
            .flat_map(|s| s.tools.clone())
            .collect()
    }

    /// Find which server hosts a tool by name.
    pub async fn find_tool(&self, tool_name: &str) -> Option<(McpServer, McpTool)> {
        for server in self.servers.read().await.values() {
            if server.status == McpServerStatus::Connected {
                for tool in &server.tools {
                    if tool.name == tool_name {
                        return Some((server.clone(), tool.clone()));
                    }
                }
            }
        }
        None
    }

    /// Invoke a tool on its originating server.
    pub async fn invoke_tool(
        &self,
        tool_name: &str,
        arguments: serde_json::Value,
        key_id: Option<&str>,
        team: Option<&str>,
    ) -> Result<ToolResult, McpError> {
        // Check governance
        let governance = self.governance.read().await;
        governance
            .is_allowed(tool_name, key_id, team)
            .map_err(McpError::AccessDenied)?;
        drop(governance);

        // Find the tool's server
        let (server, _tool) = self
            .find_tool(tool_name)
            .await
            .ok_or_else(|| McpError::ToolNotFound(tool_name.to_string()))?;

        // Invoke via client
        self.client
            .call_tool(&server.url, server.api_key.as_deref(), tool_name, arguments)
            .await
    }
}

impl Default for McpRegistry {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn connected_server(id: &str, tools: Vec<McpTool>) -> McpServer {
        McpServer {
            id: id.to_string(),
            url: format!("https://{id}.example.com"),
            api_key: None,
            status: McpServerStatus::Connected,
            tools,
        }
    }

    fn test_tool(name: &str, server_id: &str) -> McpTool {
        McpTool {
            name: name.to_string(),
            description: format!("Tool {name}"),
            input_schema: json!({}),
            server_id: server_id.to_string(),
        }
    }

    #[tokio::test]
    async fn add_and_list_servers() {
        let registry = McpRegistry::new();
        let mut server = connected_server("s1", vec![test_tool("search", "s1")]);
        // Manually insert (bypassing client)
        registry
            .servers
            .write()
            .await
            .insert("s1".into(), server.clone());
        server.api_key = None; // Normalize for comparison

        let servers = registry.list_servers().await;
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].id, "s1");
    }

    #[tokio::test]
    async fn remove_server() {
        let registry = McpRegistry::new();
        let server = connected_server("s1", vec![]);
        registry.servers.write().await.insert("s1".into(), server);

        let removed = registry.remove_server("s1").await.unwrap();
        assert_eq!(removed.id, "s1");
        assert!(registry.list_servers().await.is_empty());
    }

    #[tokio::test]
    async fn remove_nonexistent_server_errors() {
        let registry = McpRegistry::new();
        assert!(registry.remove_server("nope").await.is_err());
    }

    #[tokio::test]
    async fn list_tools_across_servers() {
        let registry = McpRegistry::new();
        let s1 = connected_server("s1", vec![test_tool("a", "s1"), test_tool("b", "s1")]);
        let s2 = connected_server("s2", vec![test_tool("c", "s2")]);
        registry.servers.write().await.insert("s1".into(), s1);
        registry.servers.write().await.insert("s2".into(), s2);

        let tools = registry.list_tools().await;
        assert_eq!(tools.len(), 3);
        let names: Vec<_> = tools.iter().map(|t| t.name.as_str()).collect();
        assert!(names.contains(&"a"));
        assert!(names.contains(&"b"));
        assert!(names.contains(&"c"));
    }

    #[tokio::test]
    async fn find_tool_returns_correct_server() {
        let registry = McpRegistry::new();
        let s1 = connected_server("s1", vec![test_tool("search", "s1")]);
        let s2 = connected_server("s2", vec![test_tool("fetch", "s2")]);
        registry.servers.write().await.insert("s1".into(), s1);
        registry.servers.write().await.insert("s2".into(), s2);

        let (server, tool) = registry.find_tool("fetch").await.unwrap();
        assert_eq!(server.id, "s2");
        assert_eq!(tool.name, "fetch");
    }

    #[tokio::test]
    async fn find_tool_not_found() {
        let registry = McpRegistry::new();
        assert!(registry.find_tool("nope").await.is_none());
    }

    #[tokio::test]
    async fn disconnected_server_excluded_from_tools() {
        let registry = McpRegistry::new();
        let server = McpServer {
            id: "s1".into(),
            url: "https://s1.example.com".into(),
            api_key: None,
            status: McpServerStatus::Error("timeout".into()),
            tools: vec![test_tool("a", "s1")],
        };
        registry.servers.write().await.insert("s1".into(), server);
        assert!(registry.list_tools().await.is_empty());
    }

    #[tokio::test]
    async fn set_governance_replaces_rules() {
        let registry = McpRegistry::new();
        let mut keys = HashMap::new();
        keys.insert(
            "k1".into(),
            crate::mcp::types::ToolRule {
                allowed: Some(vec!["search".into()]),
                denied: None,
            },
        );
        registry
            .set_governance(ToolGovernance::from_config(keys, HashMap::new()))
            .await;
        let gov = registry.governance().await;
        assert!(gov.key_rules.contains_key("k1"));
    }
}
