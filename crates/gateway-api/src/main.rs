// This file is intentionally minimal (~60 lines target).
// State init → src/startup.rs, middleware → src/middleware.rs, router → src/router.rs.

use anyhow::{Context, Result};
use clap::Parser;
use std::net::SocketAddr;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use gateway_api::{
    router::build_router,
    startup::{init_state, start_config_watcher, start_plain, start_tls},
};

#[derive(Parser)]
#[command(name = "gateway-api", about = "Tributary Gateway API Server")]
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
