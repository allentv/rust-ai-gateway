use crate::commands::CacheCommand;
use anyhow::{Context, Result};

pub async fn run(command: CacheCommand, gateway_url: &str) -> Result<()> {
    match command {
        CacheCommand::Clear => clear_cache(gateway_url).await,
        CacheCommand::Stats => show_stats(gateway_url).await,
    }
}

async fn clear_cache(gateway_url: &str) -> Result<()> {
    println!("Clearing response cache...");

    let client = reqwest::Client::new();
    let url = format!("{}/v1/cache", gateway_url);

    let response = client
        .delete(&url)
        .send()
        .await
        .context("Failed to connect to gateway")?;

    if response.status().is_success() {
        println!("✓ Cache cleared");
    } else {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        anyhow::bail!("Failed to clear cache: {} {}", status, body);
    }

    Ok(())
}

async fn show_stats(gateway_url: &str) -> Result<()> {
    println!("Cache Statistics");
    println!("================");

    let client = reqwest::Client::new();
    let url = format!("{}/v1/cache/stats", gateway_url);

    let response = client
        .get(&url)
        .send()
        .await
        .context("Failed to connect to gateway")?;

    if response.status().is_success() {
        let stats: serde_json::Value = response.json().await?;
        println!("Enabled: {}", stats["enabled"]);
        println!("Entries: {}", stats["entry_count"]);
        println!("Size: {}", stats["weighted_size"]);
    } else {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        anyhow::bail!("Failed to get cache stats: {} {}", status, body);
    }

    Ok(())
}
