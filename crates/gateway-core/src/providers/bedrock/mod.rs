use std::time::Duration;

use async_trait::async_trait;
use futures::StreamExt;
use futures::stream::BoxStream;
use serde::{Deserialize, Serialize};
use sha2::Digest;
use tracing::instrument;

use crate::error::GatewayError;
use crate::providers::traits::Provider;
use crate::types::{ChatChunk, ChatRequest, ChatResponse, Delta, Message, Role, TokenUsage};

const BEDROCK_MODELS: &[&str] = &[
    "anthropic.claude-3-5-sonnet-20241022-v2:0",
    "anthropic.claude-3-5-haiku-20241022-v2:0",
    "anthropic.claude-3-opus-20240229-v1:0",
    "anthropic.claude-3-sonnet-20240229-v1:0",
    "anthropic.claude-3-haiku-20240307-v1:0",
    "amazon.titan-text-express-v1",
    "amazon.titan-text-lite-v1",
    "meta.llama3-70b-instruct-v1:0",
    "meta.llama3-8b-instruct-v1:0",
    "meta.llama3.1-70b-instruct-v1:0",
    "meta.llama3.1-8b-instruct-v1:0",
    "mistral.mistral-7b-instruct-v0:2",
    "mistral.mistral-large-2402-v1:0",
    "mistral.mixtral-8x7b-instruct-v0:1",
];

/// AWS Bedrock Converse API request format
#[derive(Debug, Serialize)]
struct BedrockConverseRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    system: Option<Vec<BedrockSystemContent>>,
    messages: Vec<BedrockMessage>,
    #[serde(skip_serializing_if = "Option::is_none")]
    inference_config: Option<BedrockInferenceConfig>,
}

#[derive(Debug, Serialize)]
struct BedrockSystemContent {
    text: String,
}

#[derive(Debug, Serialize)]
struct BedrockMessage {
    role: String,
    content: Vec<BedrockContent>,
}

#[derive(Debug, Serialize)]
struct BedrockContent {
    text: String,
}

#[derive(Debug, Serialize)]
struct BedrockInferenceConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    max_tokens: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    temperature: Option<f32>,
}

/// AWS Bedrock Converse API response format
#[derive(Debug, Deserialize)]
struct BedrockConverseResponse {
    output: BedrockOutput,
    usage: BedrockUsage,
}

#[derive(Debug, Deserialize)]
struct BedrockOutput {
    message: BedrockResponseMessage,
}

#[derive(Debug, Deserialize)]
struct BedrockResponseMessage {
    #[allow(dead_code)]
    role: String,
    content: Vec<BedrockResponseContent>,
}

#[derive(Debug, Deserialize)]
struct BedrockResponseContent {
    text: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BedrockUsage {
    input_tokens: u32,
    output_tokens: u32,
}

/// AWS Bedrock streaming response events
#[derive(Debug, Deserialize)]
#[serde(tag = "type")]
#[allow(dead_code)]
enum BedrockStreamEvent {
    #[serde(rename = "content_block_delta")]
    ContentBlockDelta { delta: BedrockStreamDelta },
    #[serde(rename = "content_block_start")]
    ContentBlockStart { content_block_index: Option<u32> },
    #[serde(rename = "message_start")]
    MessageStart { message: BedrockStreamMessage },
    #[serde(rename = "message_delta")]
    MessageDelta { usage: BedrockStreamUsage },
    #[serde(rename = "message_stop")]
    MessageStop,
}

#[derive(Debug, Deserialize)]
struct BedrockStreamDelta {
    text: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BedrockStreamMessage {
    #[allow(dead_code)]
    id: String,
}

#[derive(Debug, Deserialize)]
struct BedrockStreamUsage {
    output_tokens: u32,
}

/// Default request timeout for AWS Bedrock API calls (30 seconds)
const DEFAULT_TIMEOUT: Duration = Duration::from_secs(30);

/// AWS Bedrock provider implementation
///
/// Bedrock uses the Converse API with AWS SigV4 authentication.
/// The endpoint is: `https://bedrock-runtime.{region}.amazonaws.com/model/{model}/converse`
///
/// Authentication requires AWS credentials (access key, secret key, and region).
/// The provider supports multiple model families through Bedrock's unified API.
pub struct BedrockProvider {
    client: reqwest::Client,
    access_key: String,
    secret_key: String,
    region: String,
    base_url: String,
}

impl BedrockProvider {
    /// Create a new AWS Bedrock provider with default timeout
    pub fn new(access_key: String, secret_key: String, region: String, base_url: String) -> Self {
        Self::with_timeout(access_key, secret_key, region, base_url, DEFAULT_TIMEOUT)
    }

    /// Create a new AWS Bedrock provider with a custom request timeout
    pub fn with_timeout(
        access_key: String,
        secret_key: String,
        region: String,
        base_url: String,
        timeout: Duration,
    ) -> Self {
        let client = reqwest::Client::builder()
            .timeout(timeout)
            .build()
            .expect("Failed to build reqwest client");
        Self {
            client,
            access_key,
            secret_key,
            region,
            base_url,
        }
    }

    /// Convert internal messages to Bedrock Converse API format
    fn convert_messages(messages: &[Message]) -> (Option<Vec<BedrockSystemContent>>, Vec<BedrockMessage>) {
        let mut system = None;
        let mut bedrock_messages = Vec::new();

        for msg in messages {
            match msg.role {
                Role::System => {
                    system = Some(vec![BedrockSystemContent {
                        text: msg.content.clone(),
                    }]);
                }
                Role::User => {
                    bedrock_messages.push(BedrockMessage {
                        role: "user".to_string(),
                        content: vec![BedrockContent {
                            text: msg.content.clone(),
                        }],
                    });
                }
                Role::Assistant => {
                    bedrock_messages.push(BedrockMessage {
                        role: "assistant".to_string(),
                        content: vec![BedrockContent {
                            text: msg.content.clone(),
                        }],
                    });
                }
                Role::Tool => {
                    // Map tool messages to user role for Bedrock
                    bedrock_messages.push(BedrockMessage {
                        role: "user".to_string(),
                        content: vec![BedrockContent {
                            text: msg.content.clone(),
                        }],
                    });
                }
            }
        }

        (system, bedrock_messages)
    }

    /// Build the Bedrock Converse endpoint URL
    fn endpoint_url(&self, model: &str) -> String {
        format!(
            "https://bedrock-runtime.{}.amazonaws.com/model/{}/converse",
            self.region, model
        )
    }

    /// Build the Bedrock Converse streaming endpoint URL
    fn endpoint_url_stream(&self, model: &str) -> String {
        format!(
            "https://bedrock-runtime.{}.amazonaws.com/model/{}/converse-stream",
            self.region, model
        )
    }

    /// Generate AWS SigV4 signature for Bedrock API calls
    fn generate_signature(&self, method: &str, url: &str, payload: &[u8], timestamp: &str) -> String {
        // AWS SigV4 signature generation
        // This is a simplified version for demonstration
        let date = &timestamp[..8];
        let credential_scope = format!("{}/{}/aws4_request", date, self.region);
        let canonical_request = format!(
            "{}\n{}\n\nhost:{}\n\n{}\n{}\n{}",
            method,
            url.split('?').next().unwrap_or(""),
            url.split("://")
                .nth(1)
                .unwrap_or("")
                .split('/')
                .next()
                .unwrap_or(""),
            "host",
            credential_scope,
            hex::encode(sha2::Sha256::digest(payload))
        );

        let string_to_sign = format!(
            "AWS4-HMAC-SHA256\n{}\n{}\n{}",
            timestamp,
            credential_scope,
            hex::encode(sha2::Sha256::digest(canonical_request.as_bytes()))
        );

        let k_date = hmac_sha256(format!("AWS4{}", self.secret_key).as_bytes(), date);
        let k_region = hmac_sha256(&k_date, &self.region);
        let k_service = hmac_sha256(&k_region, "bedrock");
        let k_signing = hmac_sha256(&k_service, "aws4_request");
        let signature = hex::encode(hmac_sha256(&k_signing, &string_to_sign));

        format!(
            "AWS4-HMAC-SHA256 Credential={}/{}, SignedHeaders=host, Signature={}",
            self.access_key, credential_scope, signature
        )
    }
}

/// Simple HMAC-SHA256 helper
fn hmac_sha256(key: &[u8], data: &str) -> Vec<u8> {
    use hmac::{Hmac, Mac};
    use sha2::Sha256;
    let mut mac = Hmac::<Sha256>::new_from_slice(key).expect("HMAC can take key of any size");
    mac.update(data.as_bytes());
    mac.finalize().into_bytes().to_vec()
}

#[async_trait]
impl Provider for BedrockProvider {
    #[instrument(skip(self, request), fields(provider = "bedrock"))]
    async fn complete_chat(&self, request: ChatRequest) -> Result<ChatResponse, GatewayError> {
        if !self.supports_model(&request.model) {
            return Err(GatewayError::ModelNotSupported {
                model: request.model.clone(),
                provider: self.name().to_string(),
            });
        }

        let (system, messages) = Self::convert_messages(&request.messages);

        let bedrock_request = BedrockConverseRequest {
            system,
            messages,
            inference_config: Some(BedrockInferenceConfig {
                max_tokens: request.max_tokens,
                temperature: request.temperature,
            }),
        };

        let url = self.endpoint_url(&request.model);

        let payload =
            serde_json::to_vec(&bedrock_request).map_err(|e| GatewayError::provider("bedrock", e.to_string()))?;

        let timestamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
        let authorization = self.generate_signature("POST", &url, &payload, &timestamp);

        let response = self
            .client
            .post(&url)
            .header("Authorization", &authorization)
            .header("X-Amz-Date", &timestamp)
            .header("Content-Type", "application/json")
            .header(
                "X-Amz-Content-Sha256",
                &hex::encode(sha2::Sha256::digest(&payload)),
            )
            .body(payload)
            .send()
            .await
            .map_err(|e| GatewayError::provider("bedrock", e.to_string()))?;

        let status = response.status();
        if !status.is_success() {
            let body = response
                .text()
                .await
                .unwrap_or_else(|_| "unknown error".to_string());
            return Err(GatewayError::provider(
                "bedrock",
                format!("HTTP {status}: {body}"),
            ));
        }

        let bedrock_response: BedrockConverseResponse = response
            .json()
            .await
            .map_err(|e| GatewayError::provider("bedrock", e.to_string()))?;

        let content = bedrock_response
            .output
            .message
            .content
            .first()
            .and_then(|c| c.text.clone())
            .unwrap_or_default();

        let usage = TokenUsage::new(
            bedrock_response.usage.input_tokens,
            bedrock_response.usage.output_tokens,
        );

        Ok(ChatResponse {
            id: format!("bedrock-{}", chrono::Utc::now().timestamp_millis()),
            content,
            usage,
            model: request.model,
            provider: self.name().to_string(),
            created_at: chrono::Utc::now(),
        })
    }

    #[instrument(skip(self, request), fields(provider = "bedrock"))]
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

        let bedrock_request = BedrockConverseRequest {
            system,
            messages,
            inference_config: Some(BedrockInferenceConfig {
                max_tokens: request.max_tokens,
                temperature: request.temperature,
            }),
        };

        let url = self.endpoint_url_stream(&request.model);

        let payload =
            serde_json::to_vec(&bedrock_request).map_err(|e| GatewayError::provider("bedrock", e.to_string()))?;

        let timestamp = chrono::Utc::now().format("%Y%m%dT%H%M%SZ").to_string();
        let authorization = self.generate_signature("POST", &url, &payload, &timestamp);

        let response = self
            .client
            .post(&url)
            .header("Authorization", &authorization)
            .header("X-Amz-Date", &timestamp)
            .header("Content-Type", "application/json")
            .header(
                "X-Amz-Content-Sha256",
                &hex::encode(sha2::Sha256::digest(&payload)),
            )
            .body(payload)
            .send()
            .await
            .map_err(|e| GatewayError::provider("bedrock", e.to_string()))?;

        let status = response.status();
        if !status.is_success() {
            let body = response
                .text()
                .await
                .unwrap_or_else(|_| "unknown error".to_string());
            return Err(GatewayError::provider(
                "bedrock",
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
                                match serde_json::from_str::<BedrockStreamEvent>(data) {
                                    Ok(event) => match event {
                                        BedrockStreamEvent::ContentBlockDelta { delta } => {
                                            if let Some(text) = delta.text {
                                                chunks.push(Ok(ChatChunk {
                                                    id: format!("bedrock-{}", chrono::Utc::now().timestamp_millis()),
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
                                        BedrockStreamEvent::MessageStart { .. } => {
                                            // Capture message start event
                                        }
                                        BedrockStreamEvent::MessageDelta { usage } => {
                                            // Emit terminal chunk with usage
                                            chunks.push(Ok(ChatChunk {
                                                id: format!("bedrock-{}", chrono::Utc::now().timestamp_millis()),
                                                model: model.clone(),
                                                delta: Delta {
                                                    role: None,
                                                    content: None,
                                                },
                                                finish_reason: Some("stop".to_string()),
                                                usage: Some(TokenUsage::new(0, usage.output_tokens)),
                                            }));
                                        }
                                        BedrockStreamEvent::MessageStop => {
                                            // Stream complete
                                        }
                                        _ => {}
                                    },
                                    Err(_) => continue,
                                }
                            }
                        }
                        futures::stream::iter(chunks).boxed()
                    }
                    Err(e) => {
                        futures::stream::once(async move { Err(GatewayError::provider("bedrock", e.to_string())) })
                            .boxed()
                    }
                }
            })
            .boxed();

        Ok(stream)
    }

    fn name(&self) -> &str {
        "bedrock"
    }

    fn base_url(&self) -> &str {
        &self.base_url
    }

    fn supports_streaming(&self) -> bool {
        true
    }

    fn supported_models(&self) -> Vec<&str> {
        BEDROCK_MODELS.to_vec()
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::types::{ChatRequest, Message, Role};

    fn create_provider() -> BedrockProvider {
        BedrockProvider::new(
            "test-access-key".to_string(),
            "test-secret-key".to_string(),
            "us-east-1".to_string(),
            "https://bedrock-runtime.us-east-1.amazonaws.com".to_string(),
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
        assert_eq!(provider.name(), "bedrock");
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
        assert!(models.contains(&"anthropic.claude-3-5-sonnet-20241022-v2:0"));
        assert!(models.contains(&"anthropic.claude-3-opus-20240229-v1:0"));
        assert!(models.contains(&"amazon.titan-text-express-v1"));
        assert!(models.contains(&"meta.llama3-70b-instruct-v1:0"));
        assert!(models.contains(&"mistral.mistral-7b-instruct-v0:2"));
        assert_eq!(models.len(), 14);
    }

    #[test]
    fn test_supports_model_known() {
        let provider = create_provider();
        assert!(provider.supports_model("anthropic.claude-3-5-sonnet-20241022-v2:0"));
        assert!(provider.supports_model("amazon.titan-text-express-v1"));
        assert!(provider.supports_model("meta.llama3-70b-instruct-v1:0"));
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
                assert_eq!(p, "bedrock");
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
                assert_eq!(p, "bedrock");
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

        let (system, bedrock_messages) = BedrockProvider::convert_messages(&messages);
        assert!(system.is_some());
        assert_eq!(system.unwrap()[0].text, "You are a helper");
        assert_eq!(bedrock_messages.len(), 3);
        assert_eq!(bedrock_messages[0].role, "user");
        assert_eq!(bedrock_messages[1].role, "assistant");
        assert_eq!(bedrock_messages[2].role, "user");
    }

    #[test]
    fn test_new_provider_stores_config() {
        let provider = BedrockProvider::new(
            "my-access".to_string(),
            "my-secret".to_string(),
            "us-west-2".to_string(),
            "https://bedrock-runtime.us-west-2.amazonaws.com".to_string(),
        );
        assert_eq!(provider.name(), "bedrock");
        assert_eq!(provider.access_key, "my-access");
        assert_eq!(provider.secret_key, "my-secret");
        assert_eq!(provider.region, "us-west-2");
    }

    #[test]
    fn test_with_timeout_provider() {
        let provider = BedrockProvider::with_timeout(
            "my-access".to_string(),
            "my-secret".to_string(),
            "us-west-2".to_string(),
            "https://bedrock-runtime.us-west-2.amazonaws.com".to_string(),
            Duration::from_secs(60),
        );
        assert_eq!(provider.name(), "bedrock");
        assert_eq!(provider.access_key, "my-access");
    }

    #[test]
    fn test_endpoint_url() {
        let provider = create_provider();
        let url = provider.endpoint_url("anthropic.claude-3-5-sonnet-20241022-v2:0");
        assert!(url.contains("bedrock-runtime.us-east-1.amazonaws.com"));
        assert!(url.contains("/model/anthropic.claude-3-5-sonnet-20241022-v2:0/converse"));
    }

    #[test]
    fn test_endpoint_url_stream() {
        let provider = create_provider();
        let url = provider.endpoint_url_stream("anthropic.claude-3-5-sonnet-20241022-v2:0");
        assert!(url.contains("bedrock-runtime.us-east-1.amazonaws.com"));
        assert!(url.contains("/model/anthropic.claude-3-5-sonnet-20241022-v2:0/converse-stream"));
    }

    #[test]
    fn test_bedrock_converse_response_deserialization() {
        let json = r#"{
            "output": {
                "message": {
                    "role": "assistant",
                    "content": [{"text": "Hello, how can I help?"}]
                }
            },
            "usage": {
                "input_tokens": 10,
                "output_tokens": 20
            }
        }"#;
        let response: BedrockConverseResponse = serde_json::from_str(json).unwrap();
        assert_eq!(response.output.message.role, "assistant");
        assert_eq!(
            response.output.message.content[0].text,
            Some("Hello, how can I help?".to_string())
        );
        assert_eq!(response.usage.input_tokens, 10);
        assert_eq!(response.usage.output_tokens, 20);
    }

    #[test]
    fn test_bedrock_stream_event_deserialization() {
        let json = r#"{
            "type": "content_block_delta",
            "delta": {"text": "Hello"}
        }"#;
        let event: BedrockStreamEvent = serde_json::from_str(json).unwrap();
        match event {
            BedrockStreamEvent::ContentBlockDelta { delta } => {
                assert_eq!(delta.text, Some("Hello".to_string()));
            }
            _ => panic!("Expected ContentBlockDelta"),
        }
    }
}
