use std::time::Duration;

use async_trait::async_trait;
use futures::StreamExt;
use futures::stream::BoxStream;
use serde::{Deserialize, Serialize};
use tracing::instrument;

use crate::error::GatewayError;
use crate::providers::traits::Provider;
use crate::types::{ChatChunk, ChatRequest, ChatResponse, Delta, Message, Role, TokenUsage};

const VERTEX_MODELS: &[&str] = &[
    "gemini-2.0-flash",
    "gemini-2.0-pro",
    "gemini-1.5-flash",
    "gemini-1.5-pro",
];

/// Google Vertex AI API request format for generateContent
#[derive(Debug, Serialize)]
struct VertexGenerateContentRequest {
    contents: Vec<VertexContent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    system_instruction: Option<VertexContent>,
    #[serde(skip_serializing_if = "Option::is_none")]
    generation_config: Option<VertexGenerationConfig>,
}

#[derive(Debug, Serialize)]
struct VertexContent {
    role: String,
    parts: Vec<VertexPart>,
}

#[derive(Debug, Serialize)]
struct VertexPart {
    text: String,
}

#[derive(Debug, Serialize)]
struct VertexGenerationConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    max_output_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
}

/// Google Vertex AI API response format for generateContent
#[derive(Debug, Deserialize)]
struct VertexGenerateContentResponse {
    candidates: Vec<VertexCandidate>,
    usage_metadata: Option<VertexUsageMetadata>,
}

#[derive(Debug, Deserialize)]
struct VertexCandidate {
    content: VertexResponseContent,
    finish_reason: Option<String>,
}

#[derive(Debug, Deserialize)]
struct VertexResponseContent {
    parts: Vec<VertexResponsePart>,
}

#[derive(Debug, Deserialize)]
struct VertexResponsePart {
    text: Option<String>,
}

#[derive(Debug, Deserialize)]
struct VertexUsageMetadata {
    prompt_token_count: Option<u32>,
    candidates_token_count: Option<u32>,
    total_token_count: Option<u32>,
}

/// Google Vertex AI streaming response
#[derive(Debug, Deserialize)]
struct VertexStreamChunk {
    candidates: Vec<VertexCandidate>,
    usage_metadata: Option<VertexUsageMetadata>,
}

/// Default request timeout for Google Vertex AI API calls (30 seconds)
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// Google Vertex AI provider implementation
///
/// Vertex AI uses a different API format than OpenAI. The endpoint is:
/// `https://{location}-aiplatform.googleapis.com/v1/projects/{project}/locations/{location}/publishers/google/models/{model}:generateContent`
///
/// Authentication uses an API key (for simple use cases) or service account (for production).
pub struct VertexAiProvider {
    client: reqwest::Client,
    api_key: String,
    base_url: String,
    project: String,
    location: String,
}

impl VertexAiProvider {
    /// Create a new Vertex AI provider with default timeout
    pub fn new(api_key: String, base_url: String, project: String, location: String) -> Self {
        Self::with_timeout(api_key, base_url, project, location, DEFAULT_TIMEOUT)
    }

    /// Create a new Vertex AI provider with a custom request timeout
    pub fn with_timeout(
        api_key: String,
        base_url: String,
        project: String,
        location: String,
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
            project,
            location,
        }
    }

    /// Convert internal messages to Vertex AI format
    fn convert_messages(messages: &[Message]) -> (Option<VertexContent>, Vec<VertexContent>) {
        let mut system_instruction = None;
        let mut contents = Vec::new();

        for msg in messages {
            match msg.role {
                Role::System => {
                    system_instruction = Some(VertexContent {
                        role: "user".to_string(),
                        parts: vec![VertexPart {
                            text: msg.content.clone(),
                        }],
                    });
                }
                Role::User => {
                    contents.push(VertexContent {
                        role: "user".to_string(),
                        parts: vec![VertexPart {
                            text: msg.content.clone(),
                        }],
                    });
                }
                Role::Assistant => {
                    contents.push(VertexContent {
                        role: "model".to_string(),
                        parts: vec![VertexPart {
                            text: msg.content.clone(),
                        }],
                    });
                }
                Role::Tool => {
                    // Map tool messages to user role for Vertex AI
                    contents.push(VertexContent {
                        role: "user".to_string(),
                        parts: vec![VertexPart {
                            text: msg.content.clone(),
                        }],
                    });
                }
            }
        }

        (system_instruction, contents)
    }

    /// Build the Vertex AI endpoint URL for a model
    fn endpoint_url(&self, model: &str, stream: bool) -> String {
        let action = if stream {
            "streamGenerateContent?alt=sse"
        } else {
            "generateContent"
        };
        format!(
            "https://{}-aiplatform.googleapis.com/v1/projects/{}/locations/{}/publishers/google/models/{}:{}",
            self.location, self.project, self.location, model, action
        )
    }
}

#[async_trait]
impl Provider for VertexAiProvider {
    #[instrument(skip(self, request), fields(provider = "vertex"))]
    async fn complete_chat(&self, request: ChatRequest) -> Result<ChatResponse, GatewayError> {
        if !self.supports_model(&request.model) {
            return Err(GatewayError::ModelNotSupported {
                model: request.model.clone(),
                provider: self.name().to_string(),
            });
        }

        let (system_instruction, contents) = Self::convert_messages(&request.messages);

        let vertex_request = VertexGenerateContentRequest {
            contents,
            system_instruction,
            generation_config: Some(VertexGenerationConfig {
                max_output_tokens: request.max_tokens,
                temperature: request.temperature,
            }),
        };

        let url = self.endpoint_url(&request.model, false);

        let response = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&vertex_request)
            .send()
            .await
            .map_err(|e| GatewayError::provider("vertex", e.to_string()))?;

        let status = response.status();
        if !status.is_success() {
            let body = response
                .text()
                .await
                .unwrap_or_else(|_| "unknown error".to_string());
            return Err(GatewayError::provider(
                "vertex",
                format!("HTTP {status}: {body}"),
            ));
        }

        let vertex_response: VertexGenerateContentResponse = response
            .json()
            .await
            .map_err(|e| GatewayError::provider("vertex", e.to_string()))?;

        let content = vertex_response
            .candidates
            .first()
            .and_then(|c| c.content.parts.first())
            .and_then(|p| p.text.clone())
            .unwrap_or_default();

        let usage = vertex_response
            .usage_metadata
            .map(|u| TokenUsage {
                prompt_tokens: u.prompt_token_count.unwrap_or(0),
                completion_tokens: u.candidates_token_count.unwrap_or(0),
                total_tokens: u.total_token_count.unwrap_or(0),
            })
            .unwrap_or_else(|| TokenUsage::new(0, 0));

        Ok(ChatResponse {
            id: format!("vertex-{}", chrono::Utc::now().timestamp_millis()),
            content,
            usage,
            model: request.model,
            provider: self.name().to_string(),
            created_at: chrono::Utc::now(),
        })
    }

    #[instrument(skip(self, request), fields(provider = "vertex"))]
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

        let (system_instruction, contents) = Self::convert_messages(&request.messages);

        let vertex_request = VertexGenerateContentRequest {
            contents,
            system_instruction,
            generation_config: Some(VertexGenerationConfig {
                max_output_tokens: request.max_tokens,
                temperature: request.temperature,
            }),
        };

        let url = self.endpoint_url(&request.model, true);

        let response = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("Content-Type", "application/json")
            .json(&vertex_request)
            .send()
            .await
            .map_err(|e| GatewayError::provider("vertex", e.to_string()))?;

        let status = response.status();
        if !status.is_success() {
            let body = response
                .text()
                .await
                .unwrap_or_else(|_| "unknown error".to_string());
            return Err(GatewayError::provider(
                "vertex",
                format!("HTTP {status}: {body}"),
            ));
        }

        let model = request.model.clone();

        let stream = response
            .bytes_stream()
            .flat_map(move |result| {
                let model = model.clone();
                match result {
                    Ok(bytes) => {
                        let text = String::from_utf8_lossy(&bytes);
                        let mut chunks = Vec::new();
                        for line in text.lines() {
                            let line = line.trim();
                            if line.is_empty() || line.starts_with(':') {
                                continue;
                            }
                            if let Some(data) = line.strip_prefix("data: ") {
                                match serde_json::from_str::<VertexStreamChunk>(data) {
                                    Ok(chunk) => {
                                        let usage = chunk.usage_metadata.map(|u| TokenUsage {
                                            prompt_tokens: u.prompt_token_count.unwrap_or(0),
                                            completion_tokens: u.candidates_token_count.unwrap_or(0),
                                            total_tokens: u.total_token_count.unwrap_or(0),
                                        });
                                        for candidate in chunk.candidates {
                                            for part in candidate.content.parts {
                                                if let Some(text) = part.text {
                                                    chunks.push(Ok(ChatChunk {
                                                        id: format!("vertex-{}", chrono::Utc::now().timestamp_millis()),
                                                        model: model.clone(),
                                                        delta: Delta {
                                                            role: None,
                                                            content: Some(text),
                                                        },
                                                        finish_reason: candidate.finish_reason.clone(),
                                                        usage: usage.clone(),
                                                    }));
                                                }
                                            }
                                        }
                                    }
                                    Err(_) => continue,
                                }
                            }
                        }
                        futures::stream::iter(chunks).boxed()
                    }
                    Err(e) => {
                        futures::stream::once(async move { Err(GatewayError::provider("vertex", e.to_string())) })
                            .boxed()
                    }
                }
            })
            .boxed();

        Ok(stream)
    }

    fn name(&self) -> &str {
        "vertex"
    }

    fn base_url(&self) -> &str {
        &self.base_url
    }

    fn supports_streaming(&self) -> bool {
        true
    }

    fn supported_models(&self) -> Vec<&str> {
        VERTEX_MODELS.to_vec()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::types::{ChatRequest, Message, Role};

    fn create_provider() -> VertexAiProvider {
        VertexAiProvider::new(
            "test-api-key".to_string(),
            "https://us-central1-aiplatform.googleapis.com".to_string(),
            "my-project".to_string(),
            "us-central1".to_string(),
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
        assert_eq!(provider.name(), "vertex");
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
        assert!(models.contains(&"gemini-2.0-flash"));
        assert!(models.contains(&"gemini-2.0-pro"));
        assert!(models.contains(&"gemini-1.5-flash"));
        assert!(models.contains(&"gemini-1.5-pro"));
        assert_eq!(models.len(), 4);
    }

    #[test]
    fn test_supports_model_known() {
        let provider = create_provider();
        assert!(provider.supports_model("gemini-2.0-flash"));
        assert!(provider.supports_model("gemini-1.5-pro"));
    }

    #[test]
    fn test_supports_model_unknown() {
        let provider = create_provider();
        assert!(!provider.supports_model("gpt-4o"));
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
                assert_eq!(p, "vertex");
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
                assert_eq!(p, "vertex");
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
                name: None,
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

        let (system, contents) = VertexAiProvider::convert_messages(&messages);
        assert!(system.is_some());
        assert_eq!(system.unwrap().parts[0].text, "You are a helper");
        assert_eq!(contents.len(), 3);
        assert_eq!(contents[0].role, "user");
        assert_eq!(contents[1].role, "model");
        assert_eq!(contents[2].role, "user");
    }

    #[test]
    fn test_new_provider_stores_config() {
        let provider = VertexAiProvider::new(
            "my-key".to_string(),
            "https://us-central1-aiplatform.googleapis.com".to_string(),
            "my-project".to_string(),
            "us-central1".to_string(),
        );
        assert_eq!(provider.name(), "vertex");
        assert_eq!(provider.api_key, "my-key");
        assert_eq!(provider.project, "my-project");
        assert_eq!(provider.location, "us-central1");
    }

    #[test]
    fn test_with_timeout_provider() {
        let provider = VertexAiProvider::with_timeout(
            "my-key".to_string(),
            "https://us-central1-aiplatform.googleapis.com".to_string(),
            "my-project".to_string(),
            "us-central1".to_string(),
            Duration::from_secs(60),
        );
        assert_eq!(provider.name(), "vertex");
        assert_eq!(provider.api_key, "my-key");
    }

    #[test]
    fn test_endpoint_url_non_streaming() {
        let provider = create_provider();
        let url = provider.endpoint_url("gemini-2.0-flash", false);
        assert!(url.contains("projects/my-project"));
        assert!(url.contains("locations/us-central1"));
        assert!(url.contains("publishers/google/models/gemini-2.0-flash:generateContent"));
        assert!(!url.contains("stream"));
    }

    #[test]
    fn test_endpoint_url_streaming() {
        let provider = create_provider();
        let url = provider.endpoint_url("gemini-2.0-flash", true);
        assert!(url.contains("streamGenerateContent?alt=sse"));
    }

    #[test]
    fn test_vertex_response_deserialization() {
        let json = r#"{
            "candidates": [{
                "content": {
                    "parts": [{"text": "Hello, how can I help?"}]
                },
                "finish_reason": "STOP"
            }],
            "usage_metadata": {
                "prompt_token_count": 10,
                "candidates_token_count": 20,
                "total_token_count": 30
            }
        }"#;
        let response: VertexGenerateContentResponse = serde_json::from_str(json).unwrap();
        assert_eq!(response.candidates.len(), 1);
        assert_eq!(
            response.candidates[0].content.parts[0].text,
            Some("Hello, how can I help?".to_string())
        );
        let usage = response.usage_metadata.unwrap();
        assert_eq!(usage.prompt_token_count, Some(10));
        assert_eq!(usage.candidates_token_count, Some(20));
        assert_eq!(usage.total_token_count, Some(30));
    }

    #[test]
    fn test_vertex_stream_chunk_deserialization() {
        let json = r#"{
            "candidates": [{
                "content": {
                    "parts": [{"text": "Hello"}]
                },
                "finish_reason": null
            }]
        }"#;
        let chunk: VertexStreamChunk = serde_json::from_str(json).unwrap();
        assert_eq!(chunk.candidates.len(), 1);
        assert!(chunk.usage_metadata.is_none());
    }
}
