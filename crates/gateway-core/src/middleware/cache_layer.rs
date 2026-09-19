use axum::{
    body::{to_bytes, Body},
    extract::Request,
    http::{header::CONTENT_TYPE, Method, StatusCode},
    response::Response,
};
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use tower::{Layer, Service};
use tracing::debug;

use crate::types::ChatRequest;

use super::ChatCache;

/// Tower layer that short-circuits cached chat responses.
pub struct CacheLayer {
    cache: Arc<ChatCache>,
}

impl Clone for CacheLayer {
    fn clone(&self) -> Self {
        Self {
            cache: self.cache.clone(),
        }
    }
}

impl CacheLayer {
    /// Create a new cache layer wrapping the given cache.
    pub fn new(cache: Arc<ChatCache>) -> Self {
        Self { cache }
    }
}

impl<S> Layer<S> for CacheLayer {
    type Service = CacheMiddleware<S>;

    fn layer(&self, inner: S) -> Self::Service {
        CacheMiddleware {
            cache: self.cache.clone(),
            service: inner,
        }
    }
}

/// Tower service that serves cached responses and populates the cache.
pub struct CacheMiddleware<S> {
    cache: Arc<ChatCache>,
    service: S,
}

impl<S: Clone> Clone for CacheMiddleware<S> {
    fn clone(&self) -> Self {
        Self {
            cache: self.cache.clone(),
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

impl<S> Service<Request> for CacheMiddleware<S>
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
            let cache = self.cache.clone();
            let mut service = self.service.clone();

            Box::pin(async move {
                let (parts, body) = request.into_parts();
                let body_bytes = match to_bytes(body, usize::MAX).await {
                    Ok(bytes) => bytes,
                    Err(err) => return Err(err),
                };

                let chat_request: ChatRequest = match serde_json::from_slice(&body_bytes) {
                    Ok(req) => req,
                    Err(_) => {
                        // Not a chat request; pass through untouched.
                        let req = Request::from_parts(parts, Body::from(body_bytes));
                        let response = service.call(req).await.map_err(axum::Error::new)?;
                        return Ok(response);
                    }
                };

                // Streaming requests are never stored in the cache.
                let store = !chat_request.stream;

                if let Some(cached) = cache.get(&chat_request).await {
                    debug!("Cache hit, serving cached response");
                    let response = Response::builder()
                        .status(StatusCode::OK)
                        .header("content-type", "application/json")
                        .body(Body::from(cached))
                        .unwrap();
                    return Ok(response);
                }

                let req = Request::from_parts(parts, Body::from(body_bytes));
                let response = service.call(req).await.map_err(axum::Error::new)?;

                if store && response.status() == StatusCode::OK {
                    let (resp_parts, resp_body) = response.into_parts();
                    let resp_bytes = match to_bytes(resp_body, usize::MAX).await {
                        Ok(bytes) => bytes,
                        Err(err) => return Err(err),
                    };
                    if !resp_bytes.is_empty() {
                        if let Ok(chat_response) = serde_json::from_slice(&resp_bytes) {
                            cache.put(&chat_request, &chat_response).await;
                        }
                        return Ok(Response::from_parts(resp_parts, Body::from(resp_bytes)));
                    }
                    return Ok(Response::from_parts(resp_parts, Body::empty()));
                }

                Ok(response)
            })
        } else {
            let future = self.service.call(request);
            Box::pin(async move { future.await.map_err(axum::Error::new) })
        }
    }
}
