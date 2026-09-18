use anyhow::Result;
use axum::body::Body;
use axum::extract::{Extension, Request};
use axum::http::header::AUTHORIZATION;
use axum::http::StatusCode;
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

use gateway_core::middleware::{AuthValidator, ChatCache, CostMeter, ProviderRateLimiter};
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
async fn auth(
    Extension(state): Extension<Arc<AppState>>,
    request: Request,
    next: Next,
) -> Response {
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
        Ok(()) => next.run(request).await,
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
/// then enforce the per-provider rate limit (429 + Retry-After).
async fn rate_limit(
    Extension(state): Extension<Arc<AppState>>,
    request: Request,
    next: Next,
) -> Response {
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

pub fn build_router(state: Arc<AppState>) -> axum::Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    axum::Router::new()
        .route("/health", get(handlers::health::health_check))
        .route("/ready", get(handlers::readiness::readiness_check))
        .route(
            "/v1/chat/completions",
            post(handlers::chat::chat_completion),
        )
        .route("/v1/models", get(handlers::models::list_models))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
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

    let config = gateway_config::validation::load_config_with_env(&cli.config)
        .expect("Failed to load configuration");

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

    let state = Arc::new(AppState {
        router: Arc::new(router),
        rate_limiter: Arc::new(ProviderRateLimiter::from_config(&config.providers)),
        cache: Arc::new(ChatCache::new(&config.cache)),
        auth: Arc::new(AuthValidator::new(
            config.auth.api_keys.clone(),
            config.auth.required,
        )),
        cost_meter: Arc::new(CostMeter::new(&config.metering)),
        readiness_targets,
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
