use std::time::Duration;

use super::*;
use crate::types::{ChatRequest, Message, Role};

fn create_provider() -> AnthropicProvider {
    AnthropicProvider::new(
        "test-api-key".to_string(),
        "https://api.anthropic.com/v1".to_string(),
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
    }
}

#[test]
fn test_provider_name() {
    let provider = create_provider();
    assert_eq!(provider.name(), "anthropic");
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
    assert!(models.contains(&"claude-sonnet-4-20250514"));
    assert!(models.contains(&"claude-3-5-sonnet-20241022"));
    assert!(models.contains(&"claude-3-5-haiku-20241022"));
    assert!(models.contains(&"claude-3-opus-20240229"));
    assert!(models.contains(&"claude-3-sonnet-20240229"));
    assert!(models.contains(&"claude-3-haiku-20240307"));
    assert_eq!(models.len(), 6);
}

#[test]
fn test_supports_model_known() {
    let provider = create_provider();
    assert!(provider.supports_model("claude-3-5-sonnet-20241022"));
    assert!(provider.supports_model("claude-3-opus-20240229"));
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
            assert_eq!(p, "anthropic");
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
            assert_eq!(p, "anthropic");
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

    let (system, converted) = AnthropicProvider::convert_messages(&messages);
    assert_eq!(system, Some("You are a helper".to_string()));
    assert_eq!(converted.len(), 3);
    assert_eq!(converted[0].role, "user");
    assert_eq!(converted[0].content, "Hi");
    assert_eq!(converted[1].role, "assistant");
    assert_eq!(converted[1].content, "Hello!");
    assert_eq!(converted[2].role, "user");
    assert_eq!(converted[2].content, "tool result");
}

#[test]
fn test_new_provider_stores_config() {
    let provider = AnthropicProvider::new(
        "my-key".to_string(),
        "https://custom.api.com/v1".to_string(),
    );
    assert_eq!(provider.name(), "anthropic");
    assert_eq!(provider.api_key, "my-key");
    assert_eq!(provider.base_url, "https://custom.api.com/v1");
}

#[test]
fn test_with_timeout_provider() {
    let provider = AnthropicProvider::with_timeout(
        "my-key".to_string(),
        "https://custom.api.com/v1".to_string(),
        Duration::from_secs(60),
    );
    assert_eq!(provider.name(), "anthropic");
    assert_eq!(provider.api_key, "my-key");
    assert_eq!(provider.base_url, "https://custom.api.com/v1");
}

#[test]
fn test_message_start_with_usage_deserialization() {
    let json = r#"{
        "type": "message_start",
        "message": {
            "id": "msg_123",
            "usage": {
                "input_tokens": 10,
                "output_tokens": 0
            }
        }
    }"#;
    let event: AnthropicStreamEvent = serde_json::from_str(json).unwrap();
    match event {
        AnthropicStreamEvent::MessageStart { message } => {
            assert!(message.usage.is_some());
            let usage = message.usage.unwrap();
            assert_eq!(usage.input_tokens, 10);
            assert_eq!(usage.output_tokens, 0);
        }
        _ => panic!("Expected MessageStart"),
    }
}

#[test]
fn test_message_delta_usage_deserialization() {
    let json = r#"{
        "type": "message_delta",
        "usage": {
            "output_tokens": 25
        }
    }"#;
    let event: AnthropicStreamEvent = serde_json::from_str(json).unwrap();
    match event {
        AnthropicStreamEvent::MessageDelta { usage } => {
            assert_eq!(usage.output_tokens, 25);
        }
        _ => panic!("Expected MessageDelta"),
    }
}

#[test]
fn test_message_start_without_usage_deserialization() {
    let json = r#"{
        "type": "message_start",
        "message": {
            "id": "msg_123"
        }
    }"#;
    let event: AnthropicStreamEvent = serde_json::from_str(json).unwrap();
    match event {
        AnthropicStreamEvent::MessageStart { message } => {
            assert!(message.usage.is_none());
        }
        _ => panic!("Expected MessageStart"),
    }
}

#[test]
fn test_stream_usage_accumulation_via_atomic() {
    use std::sync::atomic::{AtomicU32, Ordering};

    // Simulate the accumulation logic from stream_chat
    let input_tokens = AtomicU32::new(0);
    let output_tokens = AtomicU32::new(0);

    // Simulate message_start with input_tokens
    input_tokens.store(10, Ordering::Relaxed);

    // Simulate message_delta with output_tokens
    output_tokens.store(25, Ordering::Relaxed);

    let inp = input_tokens.load(Ordering::Relaxed);
    let out = output_tokens.load(Ordering::Relaxed);
    let usage = if inp > 0 || out > 0 {
        Some(TokenUsage::new(inp, out))
    } else {
        None
    };

    assert!(usage.is_some());
    let u = usage.unwrap();
    assert_eq!(u.prompt_tokens, 10);
    assert_eq!(u.completion_tokens, 25);
    assert_eq!(u.total_tokens, 35);
}
