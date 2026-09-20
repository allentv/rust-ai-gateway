// This file is intentionally minimal (~60 lines target).
// State init → src/startup.rs, middleware → src/middleware.rs, router → src/router.rs.

use anyhow::Result;
use clap::Parser;
use std::net::SocketAddr;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use gateway_api::{router::build_router, startup::init_state};

#[derive(Parser)]
#[command(name = "gateway-api", about = "Rust AI Gateway API Server")]
struct Cli {
    /// Path to configuration file
    #[arg(short, long, default_value = "config/default.yaml")]
    config: String,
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

    let state = init_state(&config).await?;

    // Spawn vendor telemetry sender if configured.
    if config.usage_telemetry.vendor_endpoint.enabled {
        gateway_core::usage_telemetry::vendor_sender::spawn(
            &config.usage_telemetry.vendor_endpoint,
            state.usage_telemetry.clone(),
            config.usage_telemetry.flush_interval_secs,
        );
    }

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
