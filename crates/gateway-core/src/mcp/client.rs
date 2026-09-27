use std::time::Duration;

use super::types::{McpError, McpTool, ToolResult};

/// Default number of retry attempts for transient failures.
const DEFAULT_MAX_RETRIES: u32 = 3;
/// Base delay for exponential backoff (doubled each retry).
const BASE_RETRY_DELAY: Duration = Duration::from_millis(200);

/// HTTP-based MCP client using JSON-RPC 2.0 protocol.
/// Retries transient transport errors with exponential backoff.
pub struct McpClient {
    http: reqwest::Client,
    max_retries: u32,
}

impl McpClient {
    pub fn new() -> Self {
        Self {
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(30))
                .build()
                .expect("failed to build HTTP client"),
            max_retries: DEFAULT_MAX_RETRIES,
        }
    }

    /// Create a client with custom retry count.
    pub fn with_max_retries(max_retries: u32) -> Self {
        Self {
            max_retries,
            ..Self::new()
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

    /// Send a JSON-RPC 2.0 request with retry logic.
    /// Retries on transient transport errors (connection refused, timeouts).
    /// Does NOT retry on protocol errors or HTTP 4xx (client errors).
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

        let mut last_err = None;

        for attempt in 0..=self.max_retries {
            if attempt > 0 {
                let delay = BASE_RETRY_DELAY * 2u32.pow(attempt - 1);
                tracing::debug!(
                    url = %url,
                    method = %method,
                    attempt = attempt,
                    delay_ms = delay.as_millis() as u64,
                    "Retrying MCP request"
                );
                tokio::time::sleep(delay).await;
            }

            let mut request = self.http.post(url).json(&request_body);

            if let Some(key) = api_key {
                request = request.header("Authorization", format!("Bearer {key}"));
            }

            let response = match request.send().await {
                Ok(r) => r,
                Err(e) => {
                    let is_transient = e.is_connect() || e.is_timeout() || e.is_request();
                    last_err = Some(McpError::Transport(e.to_string()));
                    if is_transient && attempt < self.max_retries {
                        continue;
                    }
                    return Err(McpError::Transport(e.to_string()));
                }
            };

            let status = response.status();
            let body: serde_json::Value = match response.json().await {
                Ok(v) => v,
                Err(e) => {
                    last_err = Some(McpError::Transport(format!(
                        "failed to parse response: {e}"
                    )));
                    continue;
                }
            };

            if !status.is_success() {
                // 4xx errors are not retryable
                if status.is_client_error() {
                    return Err(McpError::Transport(format!("HTTP {status}: {body}")));
                }
                // 5xx errors are retryable
                last_err = Some(McpError::Transport(format!("HTTP {status}: {body}")));
                continue;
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

            return Ok(result.clone());
        }

        Err(last_err.unwrap_or_else(|| McpError::Transport("all retries exhausted".into())))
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

    #[test]
    fn mcp_client_creates() {
        let client = McpClient::new();
        drop(client);
    }

    #[test]
    fn mcp_client_with_retries() {
        let client = McpClient::with_max_retries(5);
        assert_eq!(client.max_retries, 5);
    }
}
