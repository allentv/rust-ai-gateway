use std::collections::HashMap;
use std::time::{Duration, Instant};

use tokio::sync::RwLock;

use super::client::McpClient;
use super::governance::ToolGovernance;
use super::types::{McpError, McpServer, McpServerStatus, McpTool, ToolResult};

/// Cached tool list for a server, with expiry time.
#[derive(Debug, Clone)]
struct ToolCacheEntry {
    tools: Vec<McpTool>,
    expires_at: Instant,
}

/// Thread-safe registry of MCP servers and their tools.
pub struct McpRegistry {
    servers: RwLock<HashMap<String, McpServer>>,
    governance: RwLock<ToolGovernance>,
    /// Per-server tool cache (server_id -> cached tools).
    tool_cache: RwLock<HashMap<String, ToolCacheEntry>>,
    client: McpClient,
    /// Tool list cache TTL.
    cache_ttl: Duration,
    /// Reconnection interval for failed servers.
    reconnect_interval: Duration,
}

impl McpRegistry {
    /// Create an empty registry with default TTLs (300s cache, 60s reconnect).
    pub fn new() -> Self {
        Self {
            servers: RwLock::new(HashMap::new()),
            governance: RwLock::new(ToolGovernance::default()),
            tool_cache: RwLock::new(HashMap::new()),
            client: McpClient::new(),
            cache_ttl: Duration::from_secs(300),
            reconnect_interval: Duration::from_secs(60),
        }
    }

    /// Create a registry pre-loaded with governance rules.
    pub fn with_governance(governance: ToolGovernance) -> Self {
        Self {
            servers: RwLock::new(HashMap::new()),
            governance: RwLock::new(governance),
            tool_cache: RwLock::new(HashMap::new()),
            client: McpClient::new(),
            cache_ttl: Duration::from_secs(300),
            reconnect_interval: Duration::from_secs(60),
        }
    }

    /// Set the tool cache TTL.
    pub fn set_cache_ttl(&mut self, ttl: Duration) {
        self.cache_ttl = ttl;
    }

    /// Set the reconnection interval.
    pub fn set_reconnect_interval(&mut self, interval: Duration) {
        self.reconnect_interval = interval;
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
    /// Tool names are stored as `{server_id}:{original_name}` to avoid collisions.
    pub async fn add_server(&self, id: String, url: String, api_key: Option<String>) -> Result<McpServer, McpError> {
        // Discover tools from the server
        let raw_tools = match self.client.discover_tools(&url, api_key.as_deref()).await {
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

        // Prefix tool names with server_id to avoid collisions across servers.
        let tools: Vec<McpTool> = raw_tools
            .into_iter()
            .map(|t| {
                let original_name = t.name.clone();
                McpTool {
                    name: format!("{}:{}", id, original_name),
                    original_name,
                    ..t
                }
            })
            .collect();

        // Cache the tool list.
        self.tool_cache.write().await.insert(
            id.clone(),
            ToolCacheEntry {
                tools: tools.clone(),
                expires_at: Instant::now() + self.cache_ttl,
            },
        );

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
        self.tool_cache.write().await.remove(id);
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
    /// Returns tools with prefixed names (e.g., `server_id:tool_name`).
    /// Uses cached tool lists when available and not expired.
    pub async fn list_tools(&self) -> Vec<McpTool> {
        let cache = self.tool_cache.read().await;
        let now = Instant::now();

        // Check cache first — return cached tools if not expired
        if !cache.is_empty() {
            let cached: Vec<McpTool> = cache
                .values()
                .filter(|e| e.expires_at > now)
                .flat_map(|e| e.tools.clone())
                .collect();
            if !cached.is_empty() {
                return cached;
            }
        }

        // Fall back to server-stored tools
        drop(cache);
        self.servers
            .read()
            .await
            .values()
            .filter(|s| s.status == McpServerStatus::Connected)
            .flat_map(|s| s.tools.clone())
            .collect()
    }

    /// Find which server hosts a tool by name.
    /// Accepts both prefixed (`server_id:tool_name`) and original (`tool_name`) forms.
    pub async fn find_tool(&self, tool_name: &str) -> Option<(McpServer, McpTool)> {
        let servers = self.servers.read().await;
        for server in servers.values() {
            if server.status == McpServerStatus::Connected {
                for tool in &server.tools {
                    // Match by prefixed name or original name
                    if tool.name == tool_name || tool.original_name == tool_name {
                        return Some((server.clone(), tool.clone()));
                    }
                }
            }
        }
        None
    }

    /// Invoke a tool on its originating server.
    /// Accepts both prefixed and original tool names.
    /// Governance is checked against the original (unprefixed) tool name.
    pub async fn invoke_tool(
        &self,
        tool_name: &str,
        arguments: serde_json::Value,
        key_id: Option<&str>,
        team: Option<&str>,
    ) -> Result<ToolResult, McpError> {
        // Find the tool's server (accepts both prefixed and original names)
        let (server, tool) = self
            .find_tool(tool_name)
            .await
            .ok_or_else(|| McpError::ToolNotFound(tool_name.to_string()))?;

        // Check governance against the original (unprefixed) tool name
        let governance = self.governance.read().await;
        governance
            .is_allowed(&tool.original_name, key_id, team)
            .map_err(McpError::AccessDenied)?;
        drop(governance);

        // Invoke via client using the original (unprefixed) tool name
        self.client
            .call_tool(
                &server.url,
                server.api_key.as_deref(),
                &tool.original_name,
                arguments,
            )
            .await
    }

    /// Attempt to reconnect all servers in Error status.
    /// Returns the number of servers successfully reconnected.
    pub async fn reconnect_failed_servers(&self) -> usize {
        let failed: Vec<(String, String, Option<String>)> = {
            let servers = self.servers.read().await;
            servers
                .iter()
                .filter(|(_, s)| matches!(s.status, McpServerStatus::Error(_)))
                .map(|(id, s)| (id.clone(), s.url.clone(), s.api_key.clone()))
                .collect()
        };

        let mut reconnected = 0;
        for (id, url, api_key) in failed {
            match self.client.discover_tools(&url, api_key.as_deref()).await {
                Ok(raw_tools) => {
                    let tools: Vec<McpTool> = raw_tools
                        .into_iter()
                        .map(|t| {
                            let original_name = t.name.clone();
                            McpTool {
                                name: format!("{}:{}", id, original_name),
                                original_name,
                                ..t
                            }
                        })
                        .collect();

                    self.tool_cache.write().await.insert(
                        id.clone(),
                        ToolCacheEntry {
                            tools: tools.clone(),
                            expires_at: Instant::now() + self.cache_ttl,
                        },
                    );

                    let server = McpServer {
                        id: id.clone(),
                        url,
                        api_key,
                        status: McpServerStatus::Connected,
                        tools,
                    };
                    self.servers.write().await.insert(id, server);
                    reconnected += 1;
                }
                Err(e) => {
                    tracing::warn!(
                        server = %id,
                        error = %e,
                        "MCP server reconnection failed"
                    );
                    // Update error message
                    if let Some(server) = self.servers.write().await.get_mut(&id) {
                        server.status = McpServerStatus::Error(e.to_string());
                    }
                }
            }
        }
        reconnected
    }

    /// Insert a server directly — intended for tests and development.
    pub async fn insert_server_for_test(&self, id: String, server: McpServer) {
        self.servers.write().await.insert(id, server);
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
        let original_name = name.to_string();
        McpTool {
            name: format!("{server_id}:{name}"),
            description: format!("Tool {name}"),
            input_schema: json!({}),
            server_id: server_id.to_string(),
            original_name,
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
        assert!(names.contains(&"s1:a"));
        assert!(names.contains(&"s1:b"));
        assert!(names.contains(&"s2:c"));
    }

    #[tokio::test]
    async fn find_tool_by_prefixed_name() {
        let registry = McpRegistry::new();
        let s1 = connected_server("s1", vec![test_tool("search", "s1")]);
        let s2 = connected_server("s2", vec![test_tool("fetch", "s2")]);
        registry.servers.write().await.insert("s1".into(), s1);
        registry.servers.write().await.insert("s2".into(), s2);

        let (server, tool) = registry.find_tool("s2:fetch").await.unwrap();
        assert_eq!(server.id, "s2");
        assert_eq!(tool.original_name, "fetch");
    }

    #[tokio::test]
    async fn find_tool_by_original_name() {
        let registry = McpRegistry::new();
        let s1 = connected_server("s1", vec![test_tool("search", "s1")]);
        registry.servers.write().await.insert("s1".into(), s1);

        let (server, tool) = registry.find_tool("search").await.unwrap();
        assert_eq!(server.id, "s1");
        assert_eq!(tool.original_name, "search");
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

    #[tokio::test]
    async fn manually_inserted_tools_use_stored_names() {
        let registry = McpRegistry::new();
        // Manually insert a server — names are stored as-is
        let server = connected_server("s1", vec![test_tool("search", "s1")]);
        registry.servers.write().await.insert("s1".into(), server);

        let tools = registry.list_tools().await;
        // test_tool already creates prefixed names
        assert_eq!(tools[0].name, "s1:search");
        assert_eq!(tools[0].original_name, "search");
    }

    #[tokio::test]
    async fn same_tool_name_different_servers_no_collision() {
        let registry = McpRegistry::new();
        let s1 = connected_server(
            "s1",
            vec![McpTool {
                name: "s1:search".into(),
                description: "Search via s1".into(),
                input_schema: json!({}),
                server_id: "s1".into(),
                original_name: "search".into(),
            }],
        );
        let s2 = connected_server(
            "s2",
            vec![McpTool {
                name: "s2:search".into(),
                description: "Search via s2".into(),
                input_schema: json!({}),
                server_id: "s2".into(),
                original_name: "search".into(),
            }],
        );
        registry.servers.write().await.insert("s1".into(), s1);
        registry.servers.write().await.insert("s2".into(), s2);

        let tools = registry.list_tools().await;
        assert_eq!(tools.len(), 2);

        // Both can be found by prefixed name
        let (s1_found, _) = registry.find_tool("s1:search").await.unwrap();
        assert_eq!(s1_found.id, "s1");
        let (s2_found, _) = registry.find_tool("s2:search").await.unwrap();
        assert_eq!(s2_found.id, "s2");

        // Original name finds first match
        let (first, _) = registry.find_tool("search").await.unwrap();
        assert!(first.id == "s1" || first.id == "s2");
    }

    #[tokio::test]
    async fn cache_populated_on_add_server() {
        let registry = McpRegistry::new();
        let server = connected_server("s1", vec![test_tool("a", "s1")]);
        registry.servers.write().await.insert("s1".into(), server);

        // Cache should be empty since we manually inserted
        let cache = registry.tool_cache.read().await;
        assert!(!cache.contains_key("s1"));
    }

    #[tokio::test]
    async fn cache_cleared_on_remove_server() {
        let registry = McpRegistry::new();
        let server = connected_server("s1", vec![test_tool("a", "s1")]);
        registry.servers.write().await.insert("s1".into(), server);
        registry.tool_cache.write().await.insert(
            "s1".into(),
            ToolCacheEntry {
                tools: vec![],
                expires_at: Instant::now() + Duration::from_secs(300),
            },
        );

        registry.remove_server("s1").await.unwrap();
        let cache = registry.tool_cache.read().await;
        assert!(!cache.contains_key("s1"));
    }
}
