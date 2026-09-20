use axum::{
    body::{to_bytes, Body},
    extract::Request,
    http::{header::CONTENT_TYPE, HeaderValue, Method},
    response::Response,
};
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use tower::{Layer, Service};

use crate::types::{ChatRequest, ChatResponse};

use super::{CostMeter, ProviderName};

/// Tower layer that records usage and estimated cost for chat requests.
pub struct CostMeterLayer {
    meter: Arc<CostMeter>,
}

impl CostMeterLayer {
    /// Create a new cost meter layer wrapping the given meter.
    pub fn new(meter: Arc<CostMeter>) -> Self {
        Self { meter }
    }
}

impl<S> Layer<S> for CostMeterLayer {
    type Service = CostMeterMiddleware<S>;

    fn layer(&self, inner: S) -> Self::Service {
        CostMeterMiddleware {
            meter: self.meter.clone(),
            service: inner,
        }
    }
}

/// Tower service that meters chat completions after they complete.
pub struct CostMeterMiddleware<S> {
    meter: Arc<CostMeter>,
    service: S,
}

impl<S: Clone> Clone for CostMeterMiddleware<S> {
    fn clone(&self) -> Self {
        Self {
            meter: self.meter.clone(),
            service: self.service.clone(),
        }
    }
}

fn is_json_request(request: &Request) -> bool {
    request
        .headers()
        .get(CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(|ct| ct.starts_with("application/json"))
        .unwrap_or(false)
}

impl<S> Service<Request> for CostMeterMiddleware<S>
where
    S: Service<Request, Response = Response> + Clone + Send + 'static,
    S::Future: Send + 'static,
    S::Error: Into<axum::BoxError> + 'static,
{
    type Response = Response;
    type Error = axum::Error;
    type Future = Pin<Box<dyn std::future::Future<Output = Result<Response, Self::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.service.poll_ready(cx).map_err(axum::Error::new)
    }

    fn call(&mut self, request: Request) -> Self::Future {
        if request.method() == Method::POST && is_json_request(&request) {
            let meter = self.meter.clone();
            let mut service = self.service.clone();
            let extension_provider = request
                .extensions()
                .get::<ProviderName>()
                .map(|name| name.0.clone());

            Box::pin(async move {
                let (parts, body) = request.into_parts();
                let body_bytes = match to_bytes(body, usize::MAX).await {
                    Ok(bytes) => bytes,
                    Err(err) => return Err(err),
                };

                // Gate on the body being a valid chat request; non-chat
                // requests pass through un-metered.
                let _: ChatRequest = match serde_json::from_slice(&body_bytes) {
                    Ok(req) => req,
                    Err(_) => {
                        // Not a chat request; pass through untouched.
                        let req = Request::from_parts(parts, Body::from(body_bytes));
                        let response = service.call(req).await.map_err(axum::Error::new)?;
                        return Ok(response);
                    }
                };

                let req = Request::from_parts(parts, Body::from(body_bytes));
                let response = service.call(req).await.map_err(axum::Error::new)?;

                let (mut resp_parts, resp_body) = response.into_parts();
                let resp_bytes = match to_bytes(resp_body, usize::MAX).await {
                    Ok(bytes) => bytes,
                    Err(err) => return Err(err),
                };

                if let Ok(chat_response) = serde_json::from_slice::<ChatResponse>(&resp_bytes) {
                    let provider = extension_provider.clone().unwrap_or(chat_response.provider);
                    meter.record_request(&provider, &chat_response.usage).await;
                    if meter.is_enabled() {
                        let cost = crate::pricing::estimate_cost_micros(&chat_response.model, &chat_response.usage);
                        meter.record_estimated_cost(cost).await;

                        // Set usage headers on non-streaming responses
                        resp_parts.headers.insert(
                            "x-tributary-usage-input-tokens",
                            HeaderValue::from(chat_response.usage.prompt_tokens),
                        );
                        resp_parts.headers.insert(
                            "x-tributary-usage-output-tokens",
                            HeaderValue::from(chat_response.usage.completion_tokens),
                        );
                        resp_parts.headers.insert(
                            "x-tributary-usage-total-tokens",
                            HeaderValue::from(chat_response.usage.total_tokens),
                        );

                        // Set cost header if CostEstimate metric is enabled
                        if meter.has_cost_estimate() {
                            resp_parts
                                .headers
                                .insert("x-tributary-cost-micros", HeaderValue::from(cost));
                        }
                    }
                }

                Ok(Response::from_parts(resp_parts, Body::from(resp_bytes)))
            })
        } else {
            let future = self.service.call(request);
            Box::pin(async move { future.await.map_err(axum::Error::new) })
        }
    }
}
