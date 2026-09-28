// This file is intentionally minimal (~60 lines target).
// State init → src/startup.rs, middleware → src/middleware.rs, router → src/router.rs.
// TLS/HTTPS → conditional axum_server::bind_rustls when server.tls.enabled.

use anyhow::{Context, Result};
use clap::Parser;
use std::net::SocketAddr;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use gateway_api::{
    router::build_router,
    startup::{init_state, shutdown_signal, start_config_watcher},
};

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

    let config =
        gateway_config::validation::load_config_with_env(&cli.config).context("Failed to load configuration")?;
    tracing::info!(
        "Starting gateway on {}:{}",
        config.server.host,
        config.server.port
    );

    let state = init_state(&config).await?;

    if config.usage_telemetry.vendor_endpoint.enabled {
        gateway_core::usage_telemetry::vendor_sender::spawn(
            &config.usage_telemetry.vendor_endpoint,
            state.usage_telemetry.clone(),
            config.usage_telemetry.flush_interval_secs,
        );
    }

    let (_watcher, _reload_handle) = start_config_watcher(&cli.config, state.clone()).await?;

    let app = build_router(state);
    let addr: SocketAddr = format!("{}:{}", config.server.host, config.server.port)
        .parse()
        .expect("Invalid address");

    if config.server.tls.enabled {
        start_tls(addr, app, &config.server.tls).await?;
    } else {
        start_plain(addr, app).await?;
    }

    Ok(())
}

/// Start the server with plain HTTP (no TLS).
async fn start_plain(addr: SocketAddr, app: axum::Router) -> Result<()> {
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("Server listening on {}", addr);

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    tracing::info!("Server shut down gracefully");
    Ok(())
}

/// Start the server with HTTPS (TLS termination via rustls).
async fn start_tls(addr: SocketAddr, app: axum::Router, tls_config: &gateway_config::schema::TlsConfig) -> Result<()> {
    use axum_server::tls_rustls::RustlsConfig;

    let cert_file = tls_config
        .cert_file
        .as_deref()
        .context("TLS enabled but cert_file not set")?;
    let key_file = tls_config
        .key_file
        .as_deref()
        .context("TLS enabled but key_file not set")?;

    let rustls_config = RustlsConfig::from_pem_file(cert_file, key_file)
        .await
        .with_context(|| format!("Failed to load TLS certificate from {cert_file} and {key_file}"))?;

    tracing::info!("TLS enabled, server listening on {}", addr);

    let handle = axum_server::Handle::new();
    let shutdown_handle = handle.clone();

    // Spawn graceful shutdown on a separate task
    tokio::spawn(async move {
        shutdown_signal().await;
        tracing::info!("Initiating graceful TLS server shutdown...");
        shutdown_handle.graceful_shutdown(Some(std::time::Duration::from_secs(30)));
    });

    axum_server::bind_rustls(addr, rustls_config)
        .handle(handle)
        .serve(app.into_make_service())
        .await
        .context("TLS server error")?;

    tracing::info!("TLS server shut down gracefully");
    Ok(())
}
