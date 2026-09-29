use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};

use axum::body::Body;
use axum::http::{Request, Response, StatusCode};
use tower::{Layer, Service};

use crate::governance::{PolicyDecision, PolicyEngine, PolicyInput};

/// Tower Layer that evaluates requests against a policy engine.
#[derive(Clone)]
pub struct GovernanceLayer {
    engine: Arc<dyn PolicyEngine>,
}

impl GovernanceLayer {
    pub fn new(engine: Arc<dyn PolicyEngine>) -> Self {
        Self { engine }
    }
}

impl<S> Layer<S> for GovernanceLayer {
    type Service = GovernanceService<S>;

    fn layer(&self, inner: S) -> Self::Service {
        GovernanceService {
            inner,
            engine: self.engine.clone(),
        }
    }
}

/// Tower Service that evaluates requests against a policy engine.
#[derive(Clone)]
pub struct GovernanceService<S> {
    inner: S,
    engine: Arc<dyn PolicyEngine>,
}

impl<S> Service<Request<Body>> for GovernanceService<S>
where
    S: Service<Request<Body>, Response = Response<Body>> + Send + Clone + 'static,
    S::Future: Send + 'static,
{
    type Response = Response<Body>;
    type Error = S::Error;
    type Future = Pin<Box<dyn Future<Output = Result<Self::Response, Self::Error>> + Send>>;

    fn poll_ready(&mut self, cx: &mut Context<'_>) -> Poll<Result<(), Self::Error>> {
        self.inner.poll_ready(cx)
    }

    fn call(&mut self, req: Request<Body>) -> Self::Future {
        let engine = self.engine.clone();
        let mut inner = self.inner.clone();

        Box::pin(async move {
            // Build policy input from request
            let input = build_policy_input(&req);

            // Evaluate against the policy engine
            let decision = engine.evaluate(&input).await;

            match decision {
                Ok(PolicyDecision::Allow) => {
                    // Forward to inner service
                    inner.call(req).await
                }
                Ok(PolicyDecision::Deny { reason, status }) => {
                    tracing::warn!(
                        engine = engine.name(),
                        reason = %reason,
                        status = status,
                        fallback = false,
                        "policy denied request"
                    );
                    let status_code = StatusCode::from_u16(status).unwrap_or(StatusCode::FORBIDDEN);
                    let body = serde_json::json!({
                        "error": "policy_denied",
                        "message": reason,
                    });
                    Ok(Response::builder()
                        .status(status_code)
                        .header("content-type", "application/json")
                        .body(Body::from(serde_json::to_string(&body).unwrap()))
                        .unwrap())
                }
                Ok(PolicyDecision::Log { level }) => {
                    match level.as_str() {
                        "warn" => {
                            tracing::warn!(target: "governance", engine = engine.name(), fallback = false, "policy log decision")
                        }
                        "error" => {
                            tracing::error!(target: "governance", engine = engine.name(), fallback = false, "policy log decision")
                        }
                        _ => {
                            tracing::info!(target: "governance", engine = engine.name(), fallback = false, "policy log decision")
                        }
                    }
                    // Forward to inner service
                    inner.call(req).await
                }
                Ok(PolicyDecision::Transform { .. }) => {
                    // TODO: Apply transformation — for now forward as-is
                    inner.call(req).await
                }
                Err(err) => {
                    tracing::error!(engine = engine.name(), error = %err, "policy evaluation error");
                    // On error, deny by default
                    let body = serde_json::json!({
                        "error": "policy_error",
                        "message": err.to_string(),
                    });
                    Ok(Response::builder()
                        .status(StatusCode::INTERNAL_SERVER_ERROR)
                        .header("content-type", "application/json")
                        .body(Body::from(serde_json::to_string(&body).unwrap()))
                        .unwrap())
                }
            }
        })
    }
}

/// Build a PolicyInput from an incoming HTTP request.
fn build_policy_input(req: &Request<Body>) -> PolicyInput {
    let headers: std::collections::HashMap<String, String> = req
        .headers()
        .iter()
        .map(|(k, v)| {
            (
                k.as_str().to_string(),
                v.to_str().unwrap_or("[invalid]").to_string(),
            )
        })
        .collect();

    let method = req.method().to_string();
    let path = req.uri().path().to_string();

    // Extract model/provider from query params or extensions
    // For now, use basic path-based extraction
    let model = None;
    let provider = None;

    PolicyInput {
        method,
        path,
        model,
        provider,
        messages: None,
        headers,
        user_id: None,
        team: None,
        virtual_key: None,
        metadata: None,
        estimated_cost: None,
        token_count: None,
        region: None,
        timestamp: chrono::Utc::now().to_rfc3339(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Method, Request};

    #[test]
    fn build_policy_input_from_request() {
        let req = Request::builder()
            .method(Method::POST)
            .uri("/v1/chat/completions")
            .header("content-type", "application/json")
            .header("authorization", "Bearer token123")
            .body(Body::empty())
            .unwrap();

        let input = build_policy_input(&req);
        assert_eq!(input.method, "POST");
        assert_eq!(input.path, "/v1/chat/completions");
        assert_eq!(
            input.headers.get("content-type").unwrap(),
            "application/json"
        );
        assert_eq!(
            input.headers.get("authorization").unwrap(),
            "Bearer token123"
        );
    }

    #[tokio::test]
    async fn governance_service_allows() {
        use crate::governance::engine::BuiltinEngine;

        let engine = Arc::new(BuiltinEngine);
        let layer = GovernanceLayer::new(engine);

        let service = tower::ServiceBuilder::new()
            .layer(layer)
            .service_fn(|_req: Request<Body>| async move {
                Ok::<_, std::convert::Infallible>(Response::builder().body(Body::from("ok")).unwrap())
            });

        let mut service = service;
        let req = Request::builder()
            .method(Method::GET)
            .uri("/health")
            .body(Body::empty())
            .unwrap();

        let resp = service.call(req).await.unwrap();
        assert_eq!(resp.status(), 200);
    }

    #[tokio::test]
    async fn governance_service_denies() {
        use crate::governance::{PolicyDecision, PolicyEngine, PolicyError};

        struct DenyEngine;

        #[async_trait::async_trait]
        impl PolicyEngine for DenyEngine {
            async fn evaluate(&self, _input: &PolicyInput) -> Result<PolicyDecision, PolicyError> {
                Ok(PolicyDecision::Deny {
                    reason: "blocked".to_string(),
                    status: 403,
                })
            }
            fn name(&self) -> &str {
                "deny"
            }
            fn is_healthy(&self) -> bool {
                true
            }
        }

        let engine = Arc::new(DenyEngine);
        let layer = GovernanceLayer::new(engine);

        let service = tower::ServiceBuilder::new()
            .layer(layer)
            .service_fn(|_req: Request<Body>| async move {
                Ok::<_, std::convert::Infallible>(
                    Response::builder()
                        .body(Body::from("should not reach"))
                        .unwrap(),
                )
            });

        let mut service = service;
        let req = Request::builder()
            .method(Method::POST)
            .uri("/v1/chat/completions")
            .body(Body::empty())
            .unwrap();

        let resp = service.call(req).await.unwrap();
        assert_eq!(resp.status(), 403);
    }
}
