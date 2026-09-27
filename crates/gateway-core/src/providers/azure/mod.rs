use std::time::Duration;

use async_trait::async_trait;
use futures::StreamExt;
use futures::stream::BoxStream;
use serde::{Deserialize, Serialize};
use tracing::instrument;

use crate::error::GatewayError;
use crate::providers::traits::Provider;
use crate::types::{ChatChunk, ChatRequest, ChatResponse, Delta, Message, Role, TokenUsage};

const AZURE_MODELS: &[&str] = &[
    "gpt-4o",
    "gpt-4o-mini",
    "gpt-4-turbo",
    "gpt-4",
    "gpt-3.5-turbo",
];

/// Azure OpenAI API request format (same as OpenAI's)
#[derive(Debug, Serialize)]
struct AzureOpenAiRequest {
    model: String,
    messages: Vec<AzureOpenAiMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    stream: bool,
}

#[derive(Debug, Serialize)]
struct AzureOpenAiMessage {
    role: String,
    content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<String>,
}

/// Azure OpenAI API response format (same as OpenAI's)
#[derive(Debug, Deserialize)]
struct AzureOpenAiResponse {
    id: String,
    choices: Vec<AzureOpenAiChoice>,
    model: String,
    usage: Option<AzureOpenAiUsage>,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct AzureOpenAiChoice {
    message: AzureOpenAiResponseMessage,
    finish_reason: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AzureOpenAiResponseMessage {
    content: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AzureOpenAiUsage {
    prompt_tokens: u32,
    completion_tokens: u32,
    total_tokens: u32,
}

/// Azure OpenAI streaming response
#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct AzureOpenAiStreamChunk {
    id: String,
    choices: Vec<AzureOpenAiStreamChoice>,
    model: String,
    usage: Option<AzureOpenAiUsage>,
}

#[derive(Debug, Deserialize)]
struct AzureOpenAiStreamChoice {
    delta: AzureOpenAiStreamDelta,
    finish_reason: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AzureOpenAiStreamDelta {
    role: Option<String>,
    content: Option<String>,
}

/// Default request timeout for Azure OpenAI API calls (30 seconds)
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// Azure OpenAI provider implementation
///
/// Azure OpenAI uses the same wire format as OpenAI but with different
/// authentication (API key or Azure AD) and endpoint structure.
/// The endpoint is: `https://{resource}.openai.azure.com/openai/deployments/{deployment}/chat/completions?api-version={version}`
pub struct AzureOpenAiProvider {
    client: reqwest::Client,
    api_key: String,
    base_url: String,
    deployment: String,
    api_version: String,
}

impl AzureOpenAiProvider {
    /// Create a new Azure OpenAI provider with default timeout
    pub fn new(api_key: String, base_url: String, deployment: String, api_version: String) -> Self {
        Self::with_timeout(api_key, base_url, deployment, api_version, DEFAULT_TIMEOUT)
    }

    /// Create a new Azure OpenAI provider with a custom request timeout
    pub fn with_timeout(
        api_key: String,
        base_url: String,
        deployment: String,
        api_version: String,
        timeout: Duration,
    ) -> Self {
        let client = reqwest::Client::builder()
            .timeout(timeout)
            .build()
            .expect("Failed to build reqwest client");
        Self {
            client,
            api_key,
            base_url,
            deployment,
            api_version,
        }
    }

    fn convert_messages(messages: &[Message]) -> Vec<AzureOpenAiMessage> {
        messages
            .iter()
            .map(|m| AzureOpenAiMessage {
                role: match m.role {
                    Role::System => "system".to_string(),
                    Role::User => "user".to_string(),
                    Role::Assistant => "assistant".to_string(),
                    Role::Tool => "tool".to_string(),
                },
                content: m.content.clone(),
                name: m.name.clone(),
            })
            .collect()
    }

    fn map_role(role: Option<String>) -> Option<String> {
        role.filter(|r| !r.is_empty())
    }

    /// Build the Azure OpenAI endpoint URL
    fn endpoint_url(&self, _stream: bool) -> String {
        let url = format!(
            "{}/openai/deployments/{}/chat/completions",
            self.base_url, self.deployment
        );
        let sep = if url.contains('?') { '&' } else { '?' };
        format!("{}{}api-version={}", url, sep, self.api_version)
    }
}

#[async_trait]
impl Provider for AzureOpenAiProvider {
    #[instrument(skip(self, request), fields(provider = "azure"))]
    async fn complete_chat(&self, request: ChatRequest) -> Result<ChatResponse, GatewayError> {
        if !self.supports_model(&request.model) {
            return Err(GatewayError::ModelNotSupported {
                model: request.model.clone(),
                provider: self.name().to_string(),
            });
        }

        let azure_request = AzureOpenAiRequest {
            model: request.model.clone(),
            messages: Self::convert_messages(&request.messages),
            max_tokens: request.max_tokens,
            temperature: request.temperature,
            stream: false,
        };

        let url = self.endpoint_url(false);

        let response = self
            .client
            .post(&url)
            .header("api-key", &self.api_key)
            .header("Content-Type", "application/json")
            .json(&azure_request)
            .send()
            .await
            .map_err(|e| GatewayError::provider("azure", e.to_string()))?;

        let status = response.status();
        if !status.is_success() {
            let body = response
                .text()
                .await
                .unwrap_or_else(|_| "unknown error".to_string());
            return Err(GatewayError::provider(
                "azure",
                format!("HTTP {status}: {body}"),
            ));
        }

        let azure_response: AzureOpenAiResponse = response
            .json()
            .await
            .map_err(|e| GatewayError::provider("azure", e.to_string()))?;

        let content = azure_response
            .choices
            .first()
            .and_then(|c| c.message.content.clone())
            .unwrap_or_default();

        let usage = azure_response
            .usage
            .map(|u| TokenUsage {
                prompt_tokens: u.prompt_tokens,
                completion_tokens: u.completion_tokens,
                total_tokens: u.total_tokens,
            })
            .unwrap_or_else(|| TokenUsage::new(0, 0));

        Ok(ChatResponse {
            id: azure_response.id,
            content,
            usage,
            model: azure_response.model,
            provider: self.name().to_string(),
            created_at: chrono::Utc::now(),
        })
    }

    #[instrument(skip(self, request), fields(provider = "azure"))]
    async fn stream_chat(
        &self,
        request: ChatRequest,
    ) -> Result<BoxStream<'static, Result<ChatChunk, GatewayError>>, GatewayError> {
        if !self.supports_model(&request.model) {
            return Err(GatewayError::ModelNotSupported {
                model: request.model.clone(),
                provider: self.name().to_string(),
            });
        }

        let azure_request = AzureOpenAiRequest {
            model: request.model.clone(),
            messages: Self::convert_messages(&request.messages),
            max_tokens: request.max_tokens,
            temperature: request.temperature,
            stream: true,
        };

        let url = self.endpoint_url(true);

        let response = self
            .client
            .post(&url)
            .header("api-key", &self.api_key)
            .header("Content-Type", "application/json")
            .json(&azure_request)
            .send()
            .await
            .map_err(|e| GatewayError::provider("azure", e.to_string()))?;

        let status = response.status();
        if !status.is_success() {
            let body = response
                .text()
                .await
                .unwrap_or_else(|_| "unknown error".to_string());
            return Err(GatewayError::provider(
                "azure",
                format!("HTTP {status}: {body}"),
            ));
        }

        let stream = response
            .bytes_stream()
            .flat_map(|result| match result {
                Ok(bytes) => {
                    let text = String::from_utf8_lossy(&bytes);
                    let mut chunks = Vec::new();
                    for line in text.lines() {
                        let line = line.trim();
                        if line.is_empty() || line.starts_with(':') {
                            continue;
                        }
                        if let Some(data) = line.strip_prefix("data: ") {
                            if data == "[DONE]" {
                                continue;
                            }
                            match serde_json::from_str::<AzureOpenAiStreamChunk>(data) {
                                Ok(chunk) => {
                                    let usage = chunk.usage.map(|u| TokenUsage {
                                        prompt_tokens: u.prompt_tokens,
                                        completion_tokens: u.completion_tokens,
                                        total_tokens: u.total_tokens,
                                    });
                                    for choice in chunk.choices {
                                        chunks.push(Ok(ChatChunk {
                                            id: chunk.id.clone(),
                                            model: chunk.model.clone(),
                                            delta: Delta {
                                                role: Self::map_role(choice.delta.role),
                                                content: choice.delta.content,
                                            },
                                            finish_reason: choice.finish_reason,
                                            usage: usage.clone(),
                                        }));
                                    }
                                }
                                Err(_) => continue,
                            }
                        }
                    }
                    futures::stream::iter(chunks).boxed()
                }
                Err(e) => {
                    futures::stream::once(async move { Err(GatewayError::provider("azure", e.to_string())) }).boxed()
                }
            })
            .boxed();

        Ok(stream)
    }

    fn name(&self) -> &str {
        "azure"
    }

    fn base_url(&self) -> &str {
        &self.base_url
    }

    fn supports_streaming(&self) -> bool {
        true
    }

    fn supported_models(&self) -> Vec<&str> {
        AZURE_MODELS.to_vec()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::types::{ChatRequest, Message, Role};

    fn create_provider() -> AzureOpenAiProvider {
        AzureOpenAiProvider::new(
            "test-api-key".to_string(),
            "https://myresource.openai.azure.com".to_string(),
            "gpt-4o".to_string(),
            "2024-02-15-preview".to_string(),
        )
    }

    fn create_request(model: &str) -> ChatRequest {
        ChatRequest {
            messages: vec![Message {
                role: Role::User,
                content: "Hello".to_string(),
                name: None,
            }],
            model: model.to_string(),
            max_tokens: None,
            temperature: None,
            stream: false,
            provider: None,
            tools: None,
            tool_calls: None,
        }
    }

    #[test]
    fn test_provider_name() {
        let provider = create_provider();
        assert_eq!(provider.name(), "azure");
    }

    #[test]
    fn test_supports_streaming() {
        let provider = create_provider();
        assert!(provider.supports_streaming());
    }

    #[test]
    fn test_supported_models() {
        let provider = create_provider();
        let models = provider.supported_models();
        assert!(models.contains(&"gpt-4o"));
        assert!(models.contains(&"gpt-4o-mini"));
        assert!(models.contains(&"gpt-4-turbo"));
        assert!(models.contains(&"gpt-4"));
        assert!(models.contains(&"gpt-3.5-turbo"));
        assert_eq!(models.len(), 5);
    }

    #[test]
    fn test_supports_model_known() {
        let provider = create_provider();
        assert!(provider.supports_model("gpt-4o"));
        assert!(provider.supports_model("gpt-4"));
        assert!(provider.supports_model("gpt-3.5-turbo"));
    }

    #[test]
    fn test_supports_model_unknown() {
        let provider = create_provider();
        assert!(!provider.supports_model("claude-3-opus"));
        assert!(!provider.supports_model("nonexistent-model"));
    }

    #[test]
    fn test_complete_chat_unsupported_model() {
        let provider = create_provider();
        let request = create_request("unsupported-model");

        let rt = tokio::runtime::Runtime::new().unwrap();
        let result = rt.block_on(provider.complete_chat(request));

        assert!(result.is_err());
        match result.unwrap_err() {
            GatewayError::ModelNotSupported { model, provider: p } => {
                assert_eq!(model, "unsupported-model");
                assert_eq!(p, "azure");
            }
            other => panic!("Expected ModelNotSupported, got: {:?}", other),
        }
    }

    #[test]
    fn test_stream_chat_unsupported_model() {
        let provider = create_provider();
        let request = create_request("unsupported-model");

        let rt = tokio::runtime::Runtime::new().unwrap();
        let result = rt.block_on(provider.stream_chat(request));

        match result {
            Err(GatewayError::ModelNotSupported { model, provider: p }) => {
                assert_eq!(model, "unsupported-model");
                assert_eq!(p, "azure");
            }
            _other => panic!("Expected ModelNotSupported, got stream result"),
        }
    }

    #[test]
    fn test_convert_messages() {
        let messages = vec![
            Message {
                role: Role::System,
                content: "You are a helper".to_string(),
                name: None,
            },
            Message {
                role: Role::User,
                content: "Hi".to_string(),
                name: Some("user1".to_string()),
            },
            Message {
                role: Role::Assistant,
                content: "Hello!".to_string(),
                name: None,
            },
            Message {
                role: Role::Tool,
                content: "tool result".to_string(),
                name: None,
            },
        ];

        let converted = AzureOpenAiProvider::convert_messages(&messages);
        assert_eq!(converted.len(), 4);
        assert_eq!(converted[0].role, "system");
        assert_eq!(converted[1].role, "user");
        assert_eq!(converted[1].name, Some("user1".to_string()));
        assert_eq!(converted[2].role, "assistant");
        assert_eq!(converted[3].role, "tool");
    }

    #[test]
    fn test_map_role() {
        assert_eq!(
            AzureOpenAiProvider::map_role(Some("assistant".to_string())),
            Some("assistant".to_string())
        );
        assert_eq!(AzureOpenAiProvider::map_role(None), None);
        assert_eq!(AzureOpenAiProvider::map_role(Some("".to_string())), None);
    }

    #[test]
    fn test_new_provider_stores_config() {
        let provider = AzureOpenAiProvider::new(
            "my-key".to_string(),
            "https://myresource.openai.azure.com".to_string(),
            "gpt-4o".to_string(),
            "2024-02-15-preview".to_string(),
        );
        assert_eq!(provider.name(), "azure");
        assert_eq!(provider.api_key, "my-key");
        assert_eq!(provider.base_url, "https://myresource.openai.azure.com");
        assert_eq!(provider.deployment, "gpt-4o");
        assert_eq!(provider.api_version, "2024-02-15-preview");
    }

    #[test]
    fn test_with_timeout_provider() {
        let provider = AzureOpenAiProvider::with_timeout(
            "my-key".to_string(),
            "https://myresource.openai.azure.com".to_string(),
            "gpt-4o".to_string(),
            "2024-02-15-preview".to_string(),
            Duration::from_secs(60),
        );
        assert_eq!(provider.name(), "azure");
        assert_eq!(provider.api_key, "my-key");
    }

    #[test]
    fn test_endpoint_url_non_streaming() {
        let provider = create_provider();
        let url = provider.endpoint_url(false);
        assert!(url.contains("/openai/deployments/gpt-4o/chat/completions"));
        assert!(url.contains("api-version=2024-02-15-preview"));
        assert!(!url.contains("stream"));
    }

    #[test]
    fn test_endpoint_url_streaming() {
        let provider = create_provider();
        let url = provider.endpoint_url(true);
        assert!(url.contains("/openai/deployments/gpt-4o/chat/completions"));
        assert!(url.contains("api-version=2024-02-15-preview"));
    }

    #[test]
    fn test_stream_chunk_deserialization() {
        let json = r#"{
            "id": "chatcmpl-123",
            "choices": [{
                "delta": {"role": "assistant", "content": "Hello"},
                "finish_reason": null
            }],
            "model": "gpt-4o"
        }"#;
        let chunk: AzureOpenAiStreamChunk = serde_json::from_str(json).unwrap();
        assert_eq!(chunk.id, "chatcmpl-123");
        assert_eq!(chunk.model, "gpt-4o");
        assert!(chunk.usage.is_none());
        assert_eq!(chunk.choices.len(), 1);
        assert_eq!(chunk.choices[0].delta.content, Some("Hello".to_string()));
    }

    #[test]
    fn test_stream_chunk_with_usage_deserialization() {
        let json = r#"{
            "id": "chatcmpl-123",
            "choices": [],
            "model": "gpt-4o",
            "usage": {
                "prompt_tokens": 10,
                "completion_tokens": 20,
                "total_tokens": 30
            }
        }"#;
        let chunk: AzureOpenAiStreamChunk = serde_json::from_str(json).unwrap();
        assert!(chunk.usage.is_some());
        let usage = chunk.usage.unwrap();
        assert_eq!(usage.prompt_tokens, 10);
        assert_eq!(usage.completion_tokens, 20);
        assert_eq!(usage.total_tokens, 30);
    }
}
