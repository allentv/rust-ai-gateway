use crate::commands::CacheCommand;
use anyhow::Result;

pub async fn run(command: CacheCommand) -> Result<()> {
    match command {
        CacheCommand::Clear => clear_cache().await,
        CacheCommand::Stats => show_stats().await,
    }
}

async fn clear_cache() -> Result<()> {
    println!("Clearing response cache...");
    // TODO: Implement actual cache clearing when cache middleware is implemented
    println!("✓ Cache cleared (not yet implemented — this is a placeholder)");
    Ok(())
}

async fn show_stats() -> Result<()> {
    println!("Cache Statistics");
    println!("================");
    // TODO: Implement actual cache stats when cache middleware is implemented
    println!("Status: Not yet implemented from the CLI");
    println!("  Caching is implemented in the gateway (see openspec/specs/response-caching).");
    Ok(())
}
