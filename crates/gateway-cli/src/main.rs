use anyhow::Result;
use clap::{Parser, Subcommand};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

mod commands;

#[derive(Parser)]
#[command(
    name = "gateway-cli",
    about = "CLI tool for the Tributary Gateway",
    version,
    long_about = "Command-line interface for managing and interacting with the Tributary Gateway. \
                  Supports configuration validation, status checking, and cache management."
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Gateway API URL (e.g. http://localhost:8080)
    #[arg(short, long, global = true, default_value = "http://localhost:8080")]
    gateway_url: String,

    /// Path to configuration file
    #[arg(short, long, global = true, default_value = "config/default.yaml")]
    config_path: String,

    /// Enable verbose logging
    #[arg(short, long, global = true)]
    verbose: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Validate and inspect configuration files
    Config {
        #[command(subcommand)]
        command: commands::ConfigCommand,
    },
    /// Show gateway status and configured providers
    Status,
    /// Manage the response cache
    Cache {
        #[command(subcommand)]
        command: commands::CacheCommand,
    },
    /// Bootstrap the initial admin user (only works when no admins exist)
    Bootstrap {
        /// Email address for the admin user
        email: String,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    // Initialize tracing
    let _log_level = if cli.verbose { "debug" } else { "info" };
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| format!("{}=info", env!("CARGO_PKG_NAME")).into()),
        )
        .with(tracing_subscriber::fmt::layer().with_target(false))
        .init();

    match cli.command {
        Commands::Config { command } => commands::config::run(command).await,
        Commands::Status => commands::status::run().await,
        Commands::Cache { command } => commands::cache::run(command, &cli.gateway_url).await,
        Commands::Bootstrap { email } => commands::bootstrap::run(email, &cli.config_path).await,
    }
}
