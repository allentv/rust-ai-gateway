use axum::Json;
use axum::extract::Extension;
use axum::http::StatusCode;
use axum::response::sse::{Event, Sse};
use axum::response::{IntoResponse, Response};
use futures::StreamExt;
use gateway_core::error::GatewayError;
use gateway_core::types::{ChatRequest, ChatResponse};
use serde_json::{Value, json};
use std::convert::Infallible;
use std::sync::Arc;

use crate::AppState;

/// Handle chat completion requests (both streaming and non-streaming)
#[cfg_attr(
    feature = "openapi",
    utoipa::path(
        post,
        path = "/v1/chat/completions",
        request_body = ChatRequest,
        responses(
            (status = 200, description = "Chat completion response", body = ChatResponse),
            (status = 400, description = "Invalid request"),
            (status = 401, description = "Authentication required"),
            (status = 429, description = "Rate limit exceeded"),
            (status = 500, description = "Internal server error"),
        ),
        tag = "chat"
    )
)]
pub async fn chat_completion(
    Extension(state): Extension<Arc<AppState>>,
    Json(request): Json<ChatRequest>,
) -> Result<Response, (StatusCode, Json<Value>)> {
    tracing::info!(
        model = %request.model,
        messages = request.messages.len(),
        stream = request.stream,
        "Received chat completion request"
    );

    // Validate that the request has messages
    if request.messages.is_empty() {
        return Err(GatewayError::Serialization("Messages cannot be empty".to_string()).into());
    }

    if request.stream {
        handle_streaming(state, request).await
    } else {
        handle_non_streaming(state, request).await
    }
}

/// Handle non-streaming chat completion requests
async fn handle_non_streaming(
    state: Arc<AppState>,
    request: ChatRequest,
) -> Result<Response, (StatusCode, Json<Value>)> {
    let provider = request.provider.as_deref().unwrap_or("unknown").to_string();

    let response = match state.router.route(request).await {
        Ok(resp) => resp,
        Err(err) => {
            state.instruments.error_count.add(
                1,
                &[
                    opentelemetry::KeyValue::new("provider", provider),
                    opentelemetry::KeyValue::new("error_type", err.error_type()),
                ],
            );
            return Err(err.into());
        }
    };

    let body = json!({
        "id": response.id,
        "object": "chat.completion",
        "created": response.created_at.timestamp(),
        "model": response.model,
        "choices": [{
            "index": 0,
            "message": {
                "role": "assistant",
                "content": response.content,
            },
            "finish_reason": "stop",
        }],
        "usage": {
            "prompt_tokens": response.usage.prompt_tokens,
            "completion_tokens": response.usage.completion_tokens,
            "total_tokens": response.usage.total_tokens,
        },
    });

    Ok(Json(body).into_response())
}

/// Handle streaming chat completion requests via SSE
async fn handle_streaming(state: Arc<AppState>, request: ChatRequest) -> Result<Response, (StatusCode, Json<Value>)> {
    let stream = state.router.route_stream(request).await?;

    let cost_meter = state.cost_meter.clone();
    let instruments = state.instruments.clone();
    let usage_telemetry = state.usage_telemetry.clone();
    let sse_stream = stream
        .then(move |result| {
            let cost_meter = cost_meter.clone();
            let instruments = instruments.clone();
            let usage_telemetry = usage_telemetry.clone();
            async move {
                match result {
                    Ok(chunk) => {
                        // Record streamed usage in cost meter when terminal chunk carries usage
                        if let Some(usage) = &chunk.usage
                            && cost_meter.is_enabled()
                        {
                            // Use model name as provider heuristic; the cost meter
                            // aggregates per-provider but streaming doesn't carry the
                            // provider name in the chunk. The non-streaming path uses
                            // the request extension; here we record under "streaming".
                            cost_meter.record_request("streaming", usage).await;
                            let cost = gateway_core::pricing::estimate_cost_micros(&chunk.model, usage);
                            cost_meter.record_estimated_cost(cost).await;

                            // Record usage telemetry (anonymized, aggregated).
                            usage_telemetry
                                .record_request(
                                    "streaming",
                                    usage.prompt_tokens as u64,
                                    usage.completion_tokens as u64,
                                )
                                .await;

                            // Record OTel token and cost metrics for streaming.
                            instruments.token_total.add(
                                usage.prompt_tokens as u64,
                                &[
                                    opentelemetry::KeyValue::new("provider", "streaming"),
                                    opentelemetry::KeyValue::new("token_type", "input"),
                                ],
                            );
                            instruments.token_total.add(
                                usage.completion_tokens as u64,
                                &[
                                    opentelemetry::KeyValue::new("provider", "streaming"),
                                    opentelemetry::KeyValue::new("token_type", "output"),
                                ],
                            );
                            instruments.cost_micros.add(
                                cost,
                                &[opentelemetry::KeyValue::new("provider", "streaming")],
                            );
                        }

                        let mut data = json!({
                            "id": chunk.id,
                            "object": "chat.completion.chunk",
                            "created": chrono::Utc::now().timestamp(),
                            "model": chunk.model,
                            "choices": [{
                                "index": 0,
                                "delta": {
                                    "role": chunk.delta.role,
                                    "content": chunk.delta.content,
                                },
                                "finish_reason": chunk.finish_reason,
                            }],
                        });
                        // Forward provider usage on the terminal chunk
                        if let Some(usage) = &chunk.usage {
                            data["usage"] = json!({
                                "prompt_tokens": usage.prompt_tokens,
                                "completion_tokens": usage.completion_tokens,
                                "total_tokens": usage.total_tokens,
                            });
                        }
                        Ok::<_, Infallible>(Event::default().data(data.to_string()))
                    }
                    Err(e) => {
                        tracing::error!("Stream error: {}", e);
                        // Record error in usage telemetry.
                        usage_telemetry.record_error("streaming").await;
                        // Record error in OTel metrics.
                        instruments.error_count.add(
                            1,
                            &[
                                opentelemetry::KeyValue::new("provider", "streaming"),
                                opentelemetry::KeyValue::new("error_type", e.error_type()),
                            ],
                        );
                        let data = json!({
                            "error": {
                                "message": e.to_string(),
                            }
                        });
                        Ok::<_, Infallible>(Event::default().data(data.to_string()))
                    }
                }
            }
        })
        .chain(futures::stream::once(async {
            Ok::<_, Infallible>(Event::default().data("[DONE]"))
        }));

    Ok(Sse::new(sse_stream).into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    use gateway_core::types::{ChatChunk, Delta, TokenUsage};

    #[test]
    fn test_stream_chunk_json_includes_usage_when_present() {
        let chunk = ChatChunk {
            id: "chatcmpl-123".to_string(),
            model: "gpt-4o".to_string(),
            delta: Delta {
                role: None,
                content: None,
            },
            finish_reason: Some("stop".to_string()),
            usage: Some(TokenUsage {
                prompt_tokens: 10,
                completion_tokens: 20,
                total_tokens: 30,
            }),
        };

        let mut data = json!({
            "id": chunk.id,
            "object": "chat.completion.chunk",
            "created": chrono::Utc::now().timestamp(),
            "model": chunk.model,
            "choices": [{
                "index": 0,
                "delta": {
                    "role": chunk.delta.role,
                    "content": chunk.delta.content,
                },
                "finish_reason": chunk.finish_reason,
            }],
        });
        if let Some(usage) = &chunk.usage {
            data["usage"] = json!({
                "prompt_tokens": usage.prompt_tokens,
                "completion_tokens": usage.completion_tokens,
                "total_tokens": usage.total_tokens,
            });
        }

        let parsed: Value = serde_json::from_str(&data.to_string()).unwrap();
        assert!(parsed.get("usage").is_some());
        let usage = parsed.get("usage").unwrap();
        assert_eq!(usage.get("prompt_tokens").unwrap(), 10);
        assert_eq!(usage.get("completion_tokens").unwrap(), 20);
        assert_eq!(usage.get("total_tokens").unwrap(), 30);
    }

    #[test]
    fn test_stream_chunk_json_omits_usage_when_none() {
        let chunk = ChatChunk {
            id: "chatcmpl-123".to_string(),
            model: "gpt-4o".to_string(),
            delta: Delta {
                role: Some("assistant".to_string()),
                content: Some("Hello".to_string()),
            },
            finish_reason: None,
            usage: None,
        };

        let mut data = json!({
            "id": chunk.id,
            "object": "chat.completion.chunk",
            "created": chrono::Utc::now().timestamp(),
            "model": chunk.model,
            "choices": [{
                "index": 0,
                "delta": {
                    "role": chunk.delta.role,
                    "content": chunk.delta.content,
                },
                "finish_reason": chunk.finish_reason,
            }],
        });
        if let Some(usage) = &chunk.usage {
            data["usage"] = json!({
                "prompt_tokens": usage.prompt_tokens,
                "completion_tokens": usage.completion_tokens,
                "total_tokens": usage.total_tokens,
            });
        }

        let parsed: Value = serde_json::from_str(&data.to_string()).unwrap();
        assert!(parsed.get("usage").is_none());
    }
}
