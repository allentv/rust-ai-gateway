use axum::{body::Body, extract::Request, http::StatusCode, response::Response};
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use tower::{Layer, Service};
use tracing::warn;

use super::{ProviderName, ProviderRateLimiter};

/// Tower layer enforcing per-provider request rate limits.
pub struct RateLimitLayer {
    limiter: Arc<ProviderRateLimiter>,
}

impl RateLimitLayer {
    /// Create a new rate limit layer wrapping the given limiter.
    pub fn new(limiter: Arc<ProviderRateLimiter>) -> Self {
        Self { limiter }
    }
}

impl<S> Layer<S> for RateLimitLayer {
    type Service = RateLimitMiddleware<S>;

    fn layer(&self, inner: S) -> Self::Service {
        RateLimitMiddleware {
            limiter: self.limiter.clone(),
            service: inner,
        }
    }
}

/// Tower service that rejects limit-exceeding requests with 429 Too Many Requests.
pub struct RateLimitMiddleware<S> {
    limiter: Arc<ProviderRateLimiter>,
    service: S,
}

impl<S: Clone> Clone for RateLimitMiddleware<S> {
    fn clone(&self) -> Self {
        Self {
            limiter: self.limiter.clone(),
            service: self.service.clone(),
        }
    }
}

impl<S> Service<Request> for RateLimitMiddleware<S>
where
    S: Service<Request, Response = Response> + Send + 'static,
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
        let provider = request
            .extensions()
            .get::<ProviderName>()
            .map(|name| name.0.clone())
            .unwrap_or_else(|| "unknown".to_string());
        let limiter = self.limiter.clone();
        let future = self.service.call(request);

        Box::pin(async move {
            let response = future.await.map_err(axum::Error::new)?;
            match limiter.check_rate_limit(&provider).await {
                Ok(()) => Ok(response),
                Err(err) => {
                    warn!("Rate limit exceeded for provider '{}': {}", provider, err);
                    let body = Body::from(
                        serde_json::json!({
                            "error": {
                                "type": "rate_limit_exceeded",
                                "message": err.to_string(),
                            }
                        })
                        .to_string(),
                    );
                    let response = Response::builder()
                        .status(StatusCode::TOO_MANY_REQUESTS)
                        .header("Retry-After", "60")
                        .body(body)
                        .unwrap();
                    Ok(response)
                }
            }
        })
    }
}
