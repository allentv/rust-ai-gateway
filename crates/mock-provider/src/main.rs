use axum::{
    extract::State,
    http::StatusCode,
    response::sse::{Event, Sse},
    response::IntoResponse,
    routing::post,
    Json, Router,
};
use futures::stream::BoxStream;
use serde::{Deserialize, Serialize};
use std::{sync::Arc, time::Duration};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use uuid::Uuid;

// ---------------------------------------------------------------------------
// Request / Response types (OpenAI-compatible)
// ---------------------------------------------------------------------------

#[derive(Debug, Deserialize)]
#[allow(dead_code)]
struct ChatRequest {
    model: String,
    messages: Vec<ChatMessage>,
    #[serde(default)]
    stream: bool,
    #[serde(default)]
    temperature: Option<f64>,
    #[serde(default)]
    max_tokens: Option<u32>,
}

#[derive(Debug, Deserialize, Serialize)]
struct ChatMessage {
    role: String,
    content: String,
}

#[derive(Debug, Serialize)]
struct ChatResponse {
    id: String,
    object: String,
    created: i64,
    model: String,
    choices: Vec<Choice>,
    usage: Usage,
}

#[derive(Debug, Serialize)]
struct Choice {
    index: u32,
    message: ChatMessage,
    finish_reason: Option<String>,
}

#[derive(Debug, Serialize)]
struct Usage {
    prompt_tokens: u32,
    completion_tokens: u32,
    total_tokens: u32,
}

#[derive(Debug, Serialize)]
struct StreamChunk {
    id: String,
    object: String,
    created: i64,
    model: String,
    choices: Vec<StreamChoice>,
}

#[derive(Debug, Serialize)]
struct StreamChoice {
    index: u32,
    delta: Delta,
    finish_reason: Option<String>,
}

#[derive(Debug, Serialize)]
struct Delta {
    #[serde(skip_serializing_if = "Option::is_none")]
    role: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    content: Option<String>,
}

// ---------------------------------------------------------------------------
// Mock provider configuration
// ---------------------------------------------------------------------------

#[derive(Clone)]
struct MockConfig {
    /// Simulated response delay per token (microseconds)
    token_delay_us: u64,
    /// Fixed response text (or random lorem ipsum if empty)
    response_text: String,
    /// Probability of returning 503 (0.0 - 1.0) for failover testing
    failure_rate: f64,
    /// Models this provider claims to support
    supported_models: Vec<String>,
}

impl Default for MockConfig {
    fn default() -> Self {
        Self {
            token_delay_us: 50,
            response_text: "The quick brown fox jumps over the lazy dog. \
             This is a mock response from the benchmark provider."
                .to_string(),
            failure_rate: 0.0,
            supported_models: vec![
                "gpt-4".to_string(),
                "gpt-4o".to_string(),
                "gpt-4o-mini".to_string(),
                "gpt-3.5-turbo".to_string(),
                "claude-3-opus".to_string(),
                "claude-3-sonnet".to_string(),
            ],
        }
    }
}

struct AppState {
    config: MockConfig,
    request_count: std::sync::atomic::AtomicU64,
}

// ---------------------------------------------------------------------------
// Handlers
// ---------------------------------------------------------------------------

async fn health() -> StatusCode {
    StatusCode::OK
}

async fn models(State(state): State<Arc<AppState>>) -> Json<serde_json::Value> {
    let models: Vec<serde_json::Value> = state
        .config
        .supported_models
        .iter()
        .map(|m| {
            serde_json::json!({
                "id": m,
                "object": "model",
                "created": 1700000000,
                "owned_by": "mock-provider"
            })
        })
        .collect();

    Json(serde_json::json!({
        "object": "list",
        "data": models
    }))
}

async fn chat_completions(
    State(state): State<Arc<AppState>>,
    Json(request): Json<ChatRequest>,
) -> axum::response::Response {
    state
        .request_count
        .fetch_add(1, std::sync::atomic::Ordering::Relaxed);

    // Simulate failure rate for failover testing
    if state.config.failure_rate > 0.0 {
        let rand_val: f64 = rand::random();
        if rand_val < state.config.failure_rate {
            return (
                StatusCode::SERVICE_UNAVAILABLE,
                Json(serde_json::json!({
                    "error": {
                        "message": "Mock provider simulated failure",
                        "type": "server_error",
                        "code": "server_overloaded"
                    }
                })),
            )
                .into_response();
        }
    }

    let response_id = format!("chatcmpl-{}", Uuid::new_v4());
    let created = chrono::Utc::now().timestamp();
    let prompt_tokens: u32 = request
        .messages
        .iter()
        .map(|m| m.content.len() as u32 / 4)
        .sum();
    let completion_tokens = state.config.response_text.len() as u32 / 4;

    if request.stream {
        let config = state.config.clone();
        let response_text = config.response_text.clone();
        let model = request.model.clone();
        let tokens: Vec<String> = response_text
            .split_whitespace()
            .map(|w| w.to_string())
            .collect();

        let (tx, rx) = mpsc::channel::<Result<Event, std::io::Error>>(tokens.len() + 2);

        tokio::spawn(async move {
            // Send role delta first
            let role_chunk = StreamChunk {
                id: response_id.clone(),
                object: "chat.completion.chunk".to_string(),
                created,
                model: model.clone(),
                choices: vec![StreamChoice {
                    index: 0,
                    delta: Delta {
                        role: Some("assistant".to_string()),
                        content: None,
                    },
                    finish_reason: None,
                }],
            };
            let _ = tx
                .send(Ok(
                    Event::default().data(serde_json::to_string(&role_chunk).unwrap())
                ))
                .await;

            // Send content tokens
            for (i, token) in tokens.iter().enumerate() {
                if config.token_delay_us > 0 {
                    tokio::time::sleep(Duration::from_micros(config.token_delay_us)).await;
                }

                let chunk = StreamChunk {
                    id: response_id.clone(),
                    object: "chat.completion.chunk".to_string(),
                    created,
                    model: model.clone(),
                    choices: vec![StreamChoice {
                        index: 0,
                        delta: Delta {
                            role: None,
                            content: Some(format!("{} ", token)),
                        },
                        finish_reason: if i == tokens.len() - 1 {
                            Some("stop".to_string())
                        } else {
                            None
                        },
                    }],
                };
                let _ = tx
                    .send(Ok(
                        Event::default().data(serde_json::to_string(&chunk).unwrap())
                    ))
                    .await;
            }

            // Send [DONE]
            let _ = tx.send(Ok(Event::default().data("[DONE]"))).await;
        });

        let stream: BoxStream<'static, Result<Event, std::io::Error>> = Box::pin(ReceiverStream::new(rx));
        Sse::new(stream).into_response()
    } else {
        let response = ChatResponse {
            id: response_id,
            object: "chat.completion".to_string(),
            created,
            model: request.model,
            choices: vec![Choice {
                index: 0,
                message: ChatMessage {
                    role: "assistant".to_string(),
                    content: state.config.response_text.clone(),
                },
                finish_reason: Some("stop".to_string()),
            }],
            usage: Usage {
                prompt_tokens,
                completion_tokens,
                total_tokens: prompt_tokens + completion_tokens,
            },
        };
        Json(response).into_response()
    }
}

// ---------------------------------------------------------------------------
// Main
// ---------------------------------------------------------------------------

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".parse().unwrap()),
        )
        .init();

    let token_delay_us: u64 = std::env::var("MOCK_TOKEN_DELAY_US")
        .unwrap_or_else(|_| "50".to_string())
        .parse()
        .unwrap_or(50);

    let failure_rate: f64 = std::env::var("MOCK_FAILURE_RATE")
        .unwrap_or_else(|_| "0.0".to_string())
        .parse()
        .unwrap_or(0.0);

    let response_text = std::env::var("MOCK_RESPONSE_TEXT").unwrap_or_else(|_| {
        "The quick brown fox jumps over the lazy dog. \
         This is a mock response from the benchmark provider. \
         It simulates a realistic response length for AI gateway benchmarking."
            .to_string()
    });

    let config = MockConfig {
        token_delay_us,
        response_text,
        failure_rate,
        ..Default::default()
    };

    let state = Arc::new(AppState {
        config,
        request_count: std::sync::atomic::AtomicU64::new(0),
    });

    let app = Router::new()
        .route("/v1/chat/completions", post(chat_completions))
        .route("/v1/models", axum::routing::get(models))
        .route("/health", axum::routing::get(health))
        .with_state(state);

    let host = std::env::var("MOCK_HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
    let port = std::env::var("MOCK_PORT").unwrap_or_else(|_| "8081".to_string());
    let addr = format!("{}:{}", host, port);

    tracing::info!("Mock provider listening on {}", addr);

    let listener = tokio::net::TcpListener::bind(&addr).await.unwrap();
    axum::serve(listener, app).await.unwrap();
}
