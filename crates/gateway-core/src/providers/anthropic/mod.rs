use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use futures::StreamExt;
use futures::stream::BoxStream;
use serde::{Deserialize, Serialize};
use tracing::instrument;

use crate::error::GatewayError;
use crate::providers::traits::Provider;
use crate::types::{ChatChunk, ChatRequest, ChatResponse, Delta, Message, Role, TokenUsage};

const ANTHROPIC_MODELS: &[&str] = &[
    "claude-sonnet-4-20250514",
    "claude-3-5-sonnet-20241022",
    "claude-3-5-haiku-20241022",
    "claude-3-opus-20240229",
    "claude-3-sonnet-20240229",
    "claude-3-haiku-20240307",
];

/// Anthropic API request format
#[derive(Debug, Serialize)]
struct AnthropicRequest {
    model: String,
    messages: Vec<AnthropicMessage>,
    max_tokens: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
    system: Option<String>,
    stream: bool,
}

#[derive(Debug, Serialize)]
struct AnthropicMessage {
    role: String,
    content: String,
}

/// Anthropic API response format
#[derive(Debug, Deserialize)]
struct AnthropicResponse {
    id: String,
    content: Vec<AnthropicContent>,
    model: String,
    usage: Option<AnthropicUsage>,
}

#[derive(Debug, Deserialize)]
struct AnthropicContent {
    text: Option<String>,
}

#[derive(Debug, Deserialize)]
struct AnthropicUsage {
    input_tokens: u32,
    output_tokens: u32,
}

/// Anthropic streaming response events
#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
#[allow(dead_code)]
enum AnthropicStreamEvent {
    #[serde(rename = "content_block_delta")]
    ContentBlockDelta { delta: AnthropicDelta },
    #[serde(rename = "message_stop")]
    MessageStop,
    #[serde(rename = "message_start")]
    MessageStart { message: AnthropicStreamMessage },
    #[serde(rename = "message_delta")]
    MessageDelta { usage: AnthropicStreamUsage },
    #[serde(rename = "content_block_start")]
    ContentBlockStart { index: usize },
}

#[derive(Debug, Deserialize)]
struct AnthropicDelta {
    text: Option<String>,
}

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct AnthropicStreamMessage {
    id: String,
    #[serde(default)]
    usage: Option<AnthropicUsage>,
}

#[derive(Debug, Deserialize)]
struct AnthropicStreamUsage {
    output_tokens: u32,
}

/// Default request timeout for Anthropic API calls (30 seconds)
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// Anthropic provider implementation
pub struct AnthropicProvider {
    client: reqwest::Client,
    api_key: String,
    base_url: String,
}

impl AnthropicProvider {
    /// Create a new Anthropic provider with default timeout
    pub fn new(api_key: String, base_url: String) -> Self {
        Self::with_timeout(api_key, base_url, DEFAULT_TIMEOUT)
    }

    /// Create a new Anthropic provider with a custom request timeout
    pub fn with_timeout(api_key: String, base_url: String, timeout: Duration) -> Self {
        let client = reqwest::Client::builder()
            .timeout(timeout)
            .build()
            .expect("Failed to build reqwest client");
        Self {
            client,
            api_key,
            base_url,
        }
    }

    fn convert_messages(messages: &[Message]) -> (Option<String>, Vec<AnthropicMessage>) {
        let mut system = None;
        let mut api_messages = Vec::new();

        for msg in messages {
            match msg.role {
                Role::System => {
                    system = Some(msg.content.clone());
                }
                Role::User => {
                    api_messages.push(AnthropicMessage {
                        role: "user".to_string(),
                        content: msg.content.clone(),
                    });
                }
                Role::Assistant => {
                    api_messages.push(AnthropicMessage {
                        role: "assistant".to_string(),
                        content: msg.content.clone(),
                    });
                }
                Role::Tool => {
                    // Anthropic doesn't support tool messages in the same way
                    api_messages.push(AnthropicMessage {
                        role: "user".to_string(),
                        content: msg.content.clone(),
                    });
                }
            }
        }

        (system, api_messages)
    }
}

#[async_trait]
impl Provider for AnthropicProvider {
    #[instrument(skip(self, request), fields(provider = "anthropic"))]
    async fn complete_chat(&self, request: ChatRequest) -> Result<ChatResponse, GatewayError> {
        if !self.supports_model(&request.model) {
            return Err(GatewayError::ModelNotSupported {
                model: request.model.clone(),
                provider: self.name().to_string(),
            });
        }

        let (system, messages) = Self::convert_messages(&request.messages);

        let anthropic_request = AnthropicRequest {
            model: request.model.clone(),
            messages,
            max_tokens: request.max_tokens.unwrap_or(4096),
            temperature: request.temperature,
            system,
            stream: false,
        };

        let url = format!("{}/messages", self.base_url);

        let response = self
            .client
            .post(&url)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .header("Content-Type", "application/json")
            .json(&anthropic_request)
            .send()
            .await
            .map_err(|e| GatewayError::provider("anthropic", e.to_string()))?;

        let status = response.status();
        if !status.is_success() {
            let body = response
                .text()
                .await
                .unwrap_or_else(|_| "unknown error".to_string());
            return Err(GatewayError::provider(
                "anthropic",
                format!("HTTP {status}: {body}"),
            ));
        }

        let anthropic_response: AnthropicResponse = response
            .json()
            .await
            .map_err(|e| GatewayError::provider("anthropic", e.to_string()))?;

        let content = anthropic_response
            .content
            .first()
            .and_then(|c| c.text.clone())
            .unwrap_or_default();

        let usage = anthropic_response
            .usage
            .map(|u| TokenUsage::new(u.input_tokens, u.output_tokens))
            .unwrap_or_else(|| TokenUsage::new(0, 0));

        Ok(ChatResponse {
            id: anthropic_response.id,
            content,
            usage,
            model: anthropic_response.model,
            provider: self.name().to_string(),
            created_at: chrono::Utc::now(),
        })
    }

    #[instrument(skip(self, request), fields(provider = "anthropic"))]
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

        let (system, messages) = Self::convert_messages(&request.messages);

        let anthropic_request = AnthropicRequest {
            model: request.model.clone(),
            messages,
            max_tokens: request.max_tokens.unwrap_or(4096),
            temperature: request.temperature,
            system,
            stream: true,
        };

        let url = format!("{}/messages", self.base_url);

        let response = self
            .client
            .post(&url)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
            .header("Content-Type", "application/json")
            .json(&anthropic_request)
            .send()
            .await
            .map_err(|e| GatewayError::provider("anthropic", e.to_string()))?;

        let status = response.status();
        if !status.is_success() {
            let body = response
                .text()
                .await
                .unwrap_or_else(|_| "unknown error".to_string());
            return Err(GatewayError::provider(
                "anthropic",
                format!("HTTP {status}: {body}"),
            ));
        }

        let message_id = String::new();
        let model = request.model.clone();

        // Accumulate usage across stream events:
        // input_tokens from message_start, output_tokens from message_delta
        use std::sync::atomic::{AtomicU32, Ordering};
        let input_tokens = Arc::new(AtomicU32::new(0));
        let output_tokens = Arc::new(AtomicU32::new(0));

        let stream = response
            .bytes_stream()
            .flat_map({
                let input_tokens = input_tokens.clone();
                let output_tokens = output_tokens.clone();
                move |result| {
                    let id = message_id.clone();
                    let model = model.clone();
                    match result {
                        Ok(bytes) => {
                            let text = String::from_utf8_lossy(&bytes);
                            let mut chunks = Vec::new();
                            for line in text.lines() {
                                let line = line.trim();
                                if line.is_empty() || !line.starts_with("data: ") {
                                    continue;
                                }
                                let data = &line[6..];
                                match serde_json::from_str::<AnthropicStreamEvent>(data) {
                                    Ok(event) => match event {
                                        AnthropicStreamEvent::ContentBlockDelta { delta } => {
                                            if let Some(text) = delta.text {
                                                chunks.push(Ok(ChatChunk {
                                                    id: id.clone(),
                                                    model: model.clone(),
                                                    delta: Delta {
                                                        role: None,
                                                        content: Some(text),
                                                    },
                                                    finish_reason: None,
                                                    usage: None,
                                                }));
                                            }
                                        }
                                        AnthropicStreamEvent::MessageStart { message } => {
                                            // Capture input_tokens from message_start
                                            if let Some(usage) = message.usage {
                                                input_tokens.store(usage.input_tokens, Ordering::Relaxed);
                                            }
                                        }
                                        AnthropicStreamEvent::MessageDelta { usage } => {
                                            // Capture output_tokens from message_delta
                                            output_tokens.store(usage.output_tokens, Ordering::Relaxed);
                                        }
                                        AnthropicStreamEvent::MessageStop => {
                                            // Emit terminal chunk with accumulated usage
                                            let inp = input_tokens.load(Ordering::Relaxed);
                                            let out = output_tokens.load(Ordering::Relaxed);
                                            let usage = if inp > 0 || out > 0 {
                                                Some(TokenUsage::new(inp, out))
                                            } else {
                                                None
                                            };
                                            chunks.push(Ok(ChatChunk {
                                                id: id.clone(),
                                                model: model.clone(),
                                                delta: Delta {
                                                    role: None,
                                                    content: None,
                                                },
                                                finish_reason: Some("stop".to_string()),
                                                usage,
                                            }));
                                        }
                                        _ => {}
                                    },
                                    Err(_) => continue,
                                }
                            }
                            futures::stream::iter(chunks).boxed()
                        }
                        Err(e) => {
                            futures::stream::once(
                                async move { Err(GatewayError::provider("anthropic", e.to_string())) },
                            )
                            .boxed()
                        }
                    }
                }
            })
            .boxed();

        Ok(stream)
    }

    fn name(&self) -> &str {
        "anthropic"
    }

    fn base_url(&self) -> &str {
        &self.base_url
    }

    fn supported_models(&self) -> Vec<&str> {
        ANTHROPIC_MODELS.to_vec()
    }
}

#[cfg(test)]
mod tests;
