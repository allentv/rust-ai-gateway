use axum::body::Body;
use axum::extract::{Extension, Request};
use axum::http::{self, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use std::sync::Arc;

use gateway_core::types::ChatRequest;

use crate::AppState;

/// Cost meter middleware: record usage and set x-tributary-* headers on non-streaming responses.
/// Placed between cache and handler so fresh responses get headers but cached responses don't.
pub(crate) async fn cost_meter(Extension(state): Extension<Arc<AppState>>, request: Request, next: Next) -> Response {
    use axum::http::header::HeaderValue;

    // Only intercept POST requests with JSON content type.
    if request.method() != http::Method::POST
        || !request
            .headers()
            .get(http::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|ct| ct.starts_with("application/json"))
            .unwrap_or(false)
    {
        return next.run(request).await;
    }

    let (parts, body) = request.into_parts();
    let body_bytes = match axum::body::to_bytes(body, usize::MAX).await {
        Ok(bytes) => bytes,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .body(Body::from("Failed to read request body"))
                .unwrap();
        }
    };

    // Gate on the body being a valid chat request; non-chat requests pass through.
    let chat_request: ChatRequest = match serde_json::from_slice(&body_bytes) {
        Ok(req) => req,
        Err(_) => {
            let request = Request::from_parts(parts, Body::from(body_bytes));
            return next.run(request).await;
        }
    };

    // Streaming responses don't get headers (headers commit before body streams).
    if chat_request.stream {
        let request = Request::from_parts(parts, Body::from(body_bytes));
        return next.run(request).await;
    }

    let request = Request::from_parts(parts, Body::from(body_bytes));

    // Measure latency around the handler (includes provider call).
    let start = std::time::Instant::now();
    let response = next.run(request).await;
    let duration_ms = start.elapsed().as_secs_f64();

    // Non-OK responses: record latency only.
    if response.status() != StatusCode::OK {
        let provider = chat_request.provider.as_deref().unwrap_or("unknown");
        state.instruments.request_duration.record(
            duration_ms,
            &[opentelemetry::KeyValue::new(
                "provider",
                provider.to_string(),
            )],
        );
        if let Some(engine) = &state.alerting {
            engine.observe(gateway_core::alerting::Sample {
                cost_micros: 0,
                is_error: true,
                at: chrono::Utc::now(),
            });
        }
        return response;
    }

    // Successful response: parse body for usage telemetry + optional headers.
    let (mut resp_parts, resp_body) = response.into_parts();
    let resp_bytes = match axum::body::to_bytes(resp_body, usize::MAX).await {
        Ok(bytes) => bytes,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(Body::empty())
                .unwrap();
        }
    };

    if let Ok(body) = serde_json::from_slice::<serde_json::Value>(&resp_bytes) {
        let provider = body
            .get("provider")
            .and_then(|v| v.as_str())
            .or(chat_request.provider.as_deref())
            .unwrap_or("unknown")
            .to_string();
        let model = body
            .get("model")
            .and_then(|v| v.as_str())
            .unwrap_or("unknown")
            .to_string();
        let usage = body.get("usage");
        let prompt_tokens = usage
            .and_then(|u| u.get("prompt_tokens"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0);
        let completion_tokens = usage
            .and_then(|u| u.get("completion_tokens"))
            .and_then(|v| v.as_u64())
            .unwrap_or(0);

        // Record usage telemetry (always, regardless of metering).
        state
            .usage_telemetry
            .record_request(&provider, prompt_tokens, completion_tokens)
            .await;

        // Cost estimate is needed by both metering and alerting — compute once.
        let token_usage = gateway_core::types::TokenUsage {
            prompt_tokens: prompt_tokens as u32,
            completion_tokens: completion_tokens as u32,
            total_tokens: (prompt_tokens + completion_tokens) as u32,
        };
        let cost = gateway_core::pricing::estimate_cost_micros(&model, &token_usage);

        // Record cost/OTel metrics and response headers when metering is enabled.
        if state.cost_meter.is_enabled() {
            state.cost_meter.record_estimated_cost(cost).await;

            state.instruments.token_total.add(
                prompt_tokens,
                &[
                    opentelemetry::KeyValue::new("provider", provider.clone()),
                    opentelemetry::KeyValue::new("token_type", "input"),
                ],
            );
            state.instruments.token_total.add(
                completion_tokens,
                &[
                    opentelemetry::KeyValue::new("provider", provider.clone()),
                    opentelemetry::KeyValue::new("token_type", "output"),
                ],
            );
            state.instruments.cost_micros.add(
                cost,
                &[opentelemetry::KeyValue::new("provider", provider.clone())],
            );
            state.instruments.request_duration.record(
                duration_ms,
                &[opentelemetry::KeyValue::new("provider", provider.clone())],
            );

            let total_tokens = prompt_tokens + completion_tokens;
            resp_parts.headers.insert(
                "x-tributary-usage-input-tokens",
                HeaderValue::from(prompt_tokens),
            );
            resp_parts.headers.insert(
                "x-tributary-usage-output-tokens",
                HeaderValue::from(completion_tokens),
            );
            resp_parts.headers.insert(
                "x-tributary-usage-total-tokens",
                HeaderValue::from(total_tokens),
            );

            if state.cost_meter.has_cost_estimate() {
                resp_parts
                    .headers
                    .insert("x-tributary-cost-micros", HeaderValue::from(cost));
            }
        }

        // Feed the alerting engine (success sample) independently of metering.
        if let Some(engine) = &state.alerting {
            engine.observe(gateway_core::alerting::Sample {
                cost_micros: cost,
                is_error: false,
                at: chrono::Utc::now(),
            });
        }
    }

    Response::from_parts(resp_parts, Body::from(resp_bytes))
}
