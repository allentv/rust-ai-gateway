use anyhow::Result;
use axum::body::Body;
use axum::extract::{Extension, Request};
use axum::http::{self, header::AUTHORIZATION, StatusCode};
use axum::middleware::Next;
use axum::response::IntoResponse;
use axum::response::Response;
use axum::routing::{get, post};
use axum::Json;
use clap::Parser;
use std::net::SocketAddr;
use std::sync::Arc;
use tower_http::cors::{Any, CorsLayer};
use tower_http::trace::TraceLayer;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use gateway_core::middleware::{AuthValidator, ChatCache, CostMeter, KeyRateLimiter, ProviderRateLimiter};
use gateway_core::types::ChatRequest;

use gateway_api::handlers;
use gateway_api::AppState;

#[derive(Parser)]
#[command(name = "gateway-api", about = "Rust AI Gateway API Server")]
struct Cli {
    /// Path to configuration file
    #[arg(short, long, default_value = "config/default.yaml")]
    config: String,
}

/// Require a valid API key for all routes except liveness/readiness probes.
async fn auth(Extension(state): Extension<Arc<AppState>>, request: Request, next: Next) -> Response {
    let path = request.uri().path();
    // Liveness/readiness probes must not require API keys.
    if path == "/health" || path == "/ready" {
        return next.run(request).await;
    }
    let key = request
        .headers()
        .get(AUTHORIZATION)
        .and_then(|h| h.to_str().ok());
    match state.auth.validate_api_key(key) {
        Ok(validated_key) => {
            let mut request = request;
            if let Some(k) = validated_key {
                use gateway_core::middleware::ValidatedApiKey;
                request.extensions_mut().insert(ValidatedApiKey(k));
            }
            next.run(request).await
        }
        Err(err) => {
            tracing::warn!("{}", err.log_message());
            let body = Json(serde_json::json!({
                "error": { "type": err.error_type(), "message": err.to_string() }
            }));
            (err.status_code(), body).into_response()
        }
    }
}

/// Resolve the serving provider for this request and attach it to extensions,
/// then enforce per-key and per-provider rate limits (429 + Retry-After).
async fn rate_limit(Extension(state): Extension<Arc<AppState>>, request: Request, next: Next) -> Response {
    use gateway_core::middleware::ValidatedApiKey;

    // Per-key rate limit check (before body read; key is in extensions from auth).
    if let Some(key) = request.extensions().get::<ValidatedApiKey>() {
        if let Err(err) = state.key_rate_limiter.check_rate_limit(&key.0).await {
            tracing::warn!("Per-key rate limit exceeded for key '{}': {}", key.0, err);
            let body = Body::from(
                serde_json::json!({ "error": { "type": "rate_limit_exceeded", "message": err.to_string() } })
                    .to_string(),
            );
            return Response::builder()
                .status(StatusCode::TOO_MANY_REQUESTS)
                .header("Retry-After", "60")
                .body(body)
                .unwrap();
        }
    }

    // Opportunistically resolve the provider from the body; on failure fall
    // back to the default provider.
    let (parts, body) = request.into_parts();
    let bytes = match axum::body::to_bytes(body, 2 * 1024 * 1024).await {
        Ok(b) => b,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .body(Body::from("Failed to read request body"))
                .unwrap();
        }
    };
    let provider = serde_json::from_slice::<ChatRequest>(&bytes)
        .ok()
        .and_then(|chat| {
            state
                .router
                .resolve_provider(&chat)
                .ok()
                .map(|s| s.to_string())
        })
        .unwrap_or_else(|| state.router.default_provider_name().to_string());

    let request = Request::from_parts(parts, Body::from(bytes));

    let response = next.run(request).await;
    match state.rate_limiter.check_rate_limit(&provider).await {
        Ok(()) => response,
        Err(err) => {
            tracing::warn!("Rate limit exceeded for provider '{}': {}", provider, err);
            let body = Body::from(
                serde_json::json!({ "error": { "type": "rate_limit_exceeded", "message": err.to_string() } })
                    .to_string(),
            );
            Response::builder()
                .status(StatusCode::TOO_MANY_REQUESTS)
                .header("Retry-After", "60")
                .body(body)
                .unwrap()
        }
    }
}

/// Cost meter middleware: record usage and set x-tributary-* headers on non-streaming responses.
/// Placed between cache and handler so fresh responses get headers but cached responses don't.
async fn cost_meter(Extension(state): Extension<Arc<AppState>>, request: Request, next: Next) -> Response {
    use axum::body::to_bytes;
    use axum::http::header::HeaderValue;
    use gateway_core::types::ChatRequest;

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
    let body_bytes = match to_bytes(body, usize::MAX).await {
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
    let response = next.run(request).await;

    // Only add headers to successful non-streaming responses when metering enabled.
    if !state.cost_meter.is_enabled() || response.status() != StatusCode::OK {
        return response;
    }

    let (mut resp_parts, resp_body) = response.into_parts();
    let resp_bytes = match to_bytes(resp_body, usize::MAX).await {
        Ok(bytes) => bytes,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::INTERNAL_SERVER_ERROR)
                .body(Body::empty())
                .unwrap()
        }
    };

    if let Ok(chat_response) = serde_json::from_slice::<gateway_core::types::ChatResponse>(&resp_bytes) {
        let cost = gateway_core::pricing::estimate_cost_micros(&chat_response.model, &chat_response.usage);
        state.cost_meter.record_estimated_cost(cost).await;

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

        if state.cost_meter.has_cost_estimate() {
            resp_parts
                .headers
                .insert("x-tributary-cost-micros", HeaderValue::from(cost));
        }
    }

    Response::from_parts(resp_parts, Body::from(resp_bytes))
}

/// Cache middleware: serve cached chat responses and populate cache for non-streaming requests.
async fn cache(Extension(state): Extension<Arc<AppState>>, request: Request, next: Next) -> Response {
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
    let body_bytes = match axum::body::to_bytes(body, 2 * 1024 * 1024).await {
        Ok(b) => b,
        Err(_) => {
            return Response::builder()
                .status(StatusCode::BAD_REQUEST)
                .body(Body::from("Failed to read request body"))
                .unwrap();
        }
    };

    let chat_request: ChatRequest = match serde_json::from_slice(&body_bytes) {
        Ok(req) => req,
        Err(_) => {
            // Not a valid chat request; pass through.
            let request = Request::from_parts(parts, Body::from(body_bytes));
            return next.run(request).await;
        }
    };

    // Streaming responses are never cached.
    let store_in_cache = !chat_request.stream;

    // Check cache for hit.
    if let Some(cached) = state.cache.get(&chat_request).await {
        tracing::debug!("Cache hit for model={}", chat_request.model);
        return Response::builder()
            .status(StatusCode::OK)
            .header(http::header::CONTENT_TYPE, "application/json")
            .body(Body::from(cached))
            .unwrap();
    }

    // Cache miss — forward to handler.
    let request = Request::from_parts(parts, Body::from(body_bytes));
    let response = next.run(request).await;

    // Store non-streaming OK responses in cache.
    if store_in_cache && response.status() == StatusCode::OK {
        let (resp_parts, resp_body) = response.into_parts();
        if let Ok(resp_bytes) = axum::body::to_bytes(resp_body, usize::MAX).await {
            if !resp_bytes.is_empty() {
                if let Ok(chat_response) = serde_json::from_slice::<gateway_core::types::ChatResponse>(&resp_bytes) {
                    state.cache.put(&chat_request, &chat_response).await;
                }
                return Response::from_parts(resp_parts, Body::from(resp_bytes));
            }
        }
        return Response::from_parts(resp_parts, Body::empty());
    }

    response
}

pub fn build_router(state: Arc<AppState>) -> axum::Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any)
        .expose_headers([
            "x-tributary-usage-input-tokens".parse().unwrap(),
            "x-tributary-usage-output-tokens".parse().unwrap(),
            "x-tributary-usage-total-tokens".parse().unwrap(),
            "x-tributary-cost-micros".parse().unwrap(),
        ]);

    axum::Router::new()
        .route("/health", get(handlers::health::health_check))
        .route("/ready", get(handlers::readiness::readiness_check))
        .route(
            "/v1/chat/completions",
            post(handlers::chat::chat_completion),
        )
        .route("/v1/models", get(handlers::models::list_models))
        .route("/v1/cache/stats", get(handlers::cache::cache_stats))
        .route(
            "/v1/cache",
            axum::routing::delete(handlers::cache::cache_clear),
        )
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .layer(axum::middleware::from_fn_with_state(state.clone(), cache))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            cost_meter,
        ))
        .layer(axum::middleware::from_fn_with_state(
            state.clone(),
            rate_limit,
        ))
        .layer(axum::middleware::from_fn_with_state(state.clone(), auth))
        .layer(axum::extract::Extension(state))
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| "info,gateway_api=debug,gateway_core=debug".into()),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let cli = Cli::parse();
    tracing::info!("Loading configuration from: {}", cli.config);

    let config = gateway_config::validation::load_config_with_env(&cli.config).expect("Failed to load configuration");

    tracing::info!(
        "Starting gateway on {}:{}",
        config.server.host,
        config.server.port
    );

    // Initialize telemetry (no-op when disabled; never fail startup)
    match gateway_core::telemetry::init(&config.telemetry) {
        Ok(_) => tracing::info!("Telemetry initialized"),
        Err(e) => tracing::warn!("Telemetry initialization failed: {}", e),
    }

    // Create router from config
    let router = gateway_core::router::Router::new(&config).expect("Failed to create router");
    let readiness_targets: Vec<(String, String, String)> = config
        .providers
        .iter()
        .map(|(name, p)| (name.clone(), p.base_url.clone(), p.api_key.clone()))
        .collect();

    // Initialize storage backend (fail-fast on startup)
    let storage = match gateway_core::storage::StorageFactory::create(&config.storage).await {
        Ok(backend) => {
            if let Err(e) = backend.run_migrations().await {
                tracing::error!("Storage migrations failed: {}", e);
                return Err(anyhow::anyhow!("Storage migration failed: {}", e));
            }
            tracing::info!("Storage backend initialized: {}", config.storage.backend);
            Some(backend)
        }
        Err(e) => {
            tracing::error!("Storage initialization failed: {}", e);
            return Err(anyhow::anyhow!("Storage initialization failed: {}", e));
        }
    };

    let state = Arc::new(AppState {
        router: Arc::new(router),
        rate_limiter: Arc::new(ProviderRateLimiter::from_config(&config.providers)),
        key_rate_limiter: Arc::new(KeyRateLimiter::from_config(config.auth.rate_limit.as_ref())),
        cache: Arc::new(
            ChatCache::new(&config.cache)
                .await
                .expect("Failed to create cache"),
        ),
        auth: Arc::new(AuthValidator::new(
            config.auth.api_keys.clone(),
            config.auth.required,
        )),
        cost_meter: Arc::new(CostMeter::new(&config.metering)),
        readiness_targets,
        storage,
    });

    let app = build_router(state);
    let addr: SocketAddr = format!("{}:{}", config.server.host, config.server.port)
        .parse()
        .expect("Invalid address");

    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("Server listening on {}", addr);

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    tracing::info!("Server shut down gracefully");
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("Failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("Failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    tracing::info!("Shutdown signal received, starting graceful shutdown");
}
