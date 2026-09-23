use axum::{
    Json,
    extract::Request,
    http::header::AUTHORIZATION,
    response::{IntoResponse, Response},
};
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use tower::{Layer, Service};
use tracing::warn;

use super::{AuthValidator, ValidatedApiKey};

/// Tower layer that validates API keys on every request.
pub struct AuthLayer {
    inner: Arc<AuthValidator>,
}

impl AuthLayer {
    /// Create a new auth layer wrapping the given validator.
    pub fn new(inner: Arc<AuthValidator>) -> Self {
        Self { inner }
    }
}

impl<S> Layer<S> for AuthLayer {
    type Service = AuthMiddleware<S>;

    fn layer(&self, inner: S) -> Self::Service {
        AuthMiddleware {
            inner: self.inner.clone(),
            service: inner,
        }
    }
}

/// Tower service that rejects unauthorized requests with 401 Unauthorized.
pub struct AuthMiddleware<S> {
    inner: Arc<AuthValidator>,
    service: S,
}

impl<S: Clone> Clone for AuthMiddleware<S> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            service: self.service.clone(),
        }
    }
}

impl<S> Service<Request> for AuthMiddleware<S>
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
        let auth_header = request
            .headers()
            .get(AUTHORIZATION)
            .and_then(|h| h.to_str().ok());

        match self.inner.validate_api_key(auth_header) {
            Ok(validated_key) => {
                let mut request = request;
                if let Some(key) = validated_key {
                    request.extensions_mut().insert(ValidatedApiKey {
                        key_id: key.clone(),
                        label: key,
                    });
                }
                let future = self.service.call(request);
                Box::pin(async move { future.await.map_err(axum::Error::new) })
            }
            Err(err) => {
                warn!("{}", err.log_message());
                let status = err.status_code();
                let body = Json(serde_json::json!({
                    "error": {
                        "type": err.error_type(),
                        "message": err.to_string(),
                    }
                }));
                let response = (status, body).into_response();
                Box::pin(async move { Ok(response) })
            }
        }
    }
}
