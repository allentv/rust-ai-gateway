use super::types::{McpError, McpTool, ToolResult};

/// HTTP-based MCP client using JSON-RPC 2.0 protocol.
pub struct McpClient {
    http: reqwest::Client,
}

impl McpClient {
    pub fn new() -> Self {
        Self {
            http: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(30))
                .build()
                .expect("failed to build HTTP client"),
        }
    }

    /// Discover tools from an MCP server via `tools/list`.
    pub async fn discover_tools(&self, url: &str, api_key: Option<&str>) -> Result<Vec<McpTool>, McpError> {
        let response = self
            .json_rpc_request(url, api_key, "tools/list", serde_json::json!({}))
            .await?;

        let tools_value = response
            .get("tools")
            .ok_or_else(|| McpError::Protocol("missing 'tools' in response".into()))?;

        let tools: Vec<McpTool> = serde_json::from_value(tools_value.clone())
            .map_err(|e| McpError::Protocol(format!("failed to parse tools: {e}")))?;

        Ok(tools)
    }

    /// Invoke an MCP tool via `tools/call`.
    pub async fn call_tool(
        &self,
        url: &str,
        api_key: Option<&str>,
        tool_name: &str,
        arguments: serde_json::Value,
    ) -> Result<ToolResult, McpError> {
        let params = serde_json::json!({
            "name": tool_name,
            "arguments": arguments,
        });

        let response = self
            .json_rpc_request(url, api_key, "tools/call", params)
            .await?;

        // Parse the result from the response
        let is_error = response
            .get("isError")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        let content = response
            .get("content")
            .cloned()
            .unwrap_or(serde_json::Value::Null);

        Ok(ToolResult {
            success: !is_error,
            content,
            content_type: response
                .get("contentType")
                .and_then(|v| v.as_str())
                .map(String::from),
        })
    }

    /// Send a JSON-RPC 2.0 request and parse the result.
    async fn json_rpc_request(
        &self,
        url: &str,
        api_key: Option<&str>,
        method: &str,
        params: serde_json::Value,
    ) -> Result<serde_json::Value, McpError> {
        let request_body = serde_json::json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": method,
            "params": params,
        });

        let mut request = self.http.post(url).json(&request_body);

        if let Some(key) = api_key {
            request = request.header("Authorization", format!("Bearer {key}"));
        }

        let response = request
            .send()
            .await
            .map_err(|e| McpError::Transport(e.to_string()))?;

        let status = response.status();
        let body: serde_json::Value = response
            .json()
            .await
            .map_err(|e| McpError::Transport(format!("failed to parse response: {e}")))?;

        if !status.is_success() {
            return Err(McpError::Transport(format!("HTTP {status}: {body}")));
        }

        // Check for JSON-RPC error
        if let Some(error) = body.get("error") {
            let message = error
                .get("message")
                .and_then(|v| v.as_str())
                .unwrap_or("unknown error");
            return Err(McpError::Protocol(message.to_string()));
        }

        let result = body
            .get("result")
            .ok_or_else(|| McpError::Protocol("missing 'result' in response".into()))?;

        Ok(result.clone())
    }
}

impl Default for McpClient {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn mcp_client_creates() {
        let client = McpClient::new();
        // Just verify it doesn't panic
        drop(client);
    }
}
