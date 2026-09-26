// This file is intentionally minimal (~60 lines target).
// State init → src/startup.rs, middleware → src/middleware.rs, router → src/router.rs.

use anyhow::Result;
use clap::Parser;
use std::net::SocketAddr;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

use gateway_api::{
    router::build_router,
    startup::{init_state, shutdown_signal},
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

    // Start config watcher for hot-reload
    let mut config_watcher = gateway_config::ConfigWatcher::new(&cli.config)
        .await
        .expect("Failed to start config watcher");
    let mut reload_rx = config_watcher.reload_signal();

    // Spawn config reload task
    let state_for_reload = state.clone();
    let event_bus = state.event_bus.clone();
    let reload_handle = tokio::spawn(async move {
        while reload_rx.changed().await.is_ok() {
            let new_config = reload_rx.borrow().clone();
            tracing::info!("Config file changed, rebuilding state...");

            match gateway_core::hot_reload::rebuild_all(
                &state_for_reload.rate_limiter,
                &state_for_reload.key_rate_limiter,
                &state_for_reload.auth,
                &state_for_reload.router,
                &new_config,
            ) {
                Ok(()) => {
                    tracing::info!("State rebuilt successfully from new config");
                    // Emit ConfigReloaded event
                    event_bus
                        .publish(gateway_events::GatewayEvent::ConfigReloaded {
                            timestamp: chrono::Utc::now(),
                        })
                        .await
                        .ok();
                }
                Err(e) => {
                    tracing::error!("Failed to rebuild state from new config: {}", e);
                    tracing::info!("Keeping previous configuration");
                }
            }
        }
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

    // Stop config watcher
    config_watcher.stop().await;
    let _ = reload_handle.await;

    tracing::info!("Server shut down gracefully");
    Ok(())
}
