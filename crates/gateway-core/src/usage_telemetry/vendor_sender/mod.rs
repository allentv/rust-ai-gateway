//! Vendor endpoint sender — periodically POSTs aggregated usage stats.
//!
//! Runs as a background tokio task, flushing at the configured interval.
//! Errors are logged but never crash the gateway.

use std::sync::Arc;

use gateway_config::schema::VendorEndpointConfig;
use tracing::{debug, error, info, warn};

use super::UsageTelemetry;

/// Spawn a background task that flushes usage stats to the vendor endpoint.
///
/// Returns a `JoinHandle` that can be aborted on shutdown. The task runs
/// until the handle is dropped or aborted.
pub fn spawn(
    config: &VendorEndpointConfig,
    telemetry: Arc<UsageTelemetry>,
    flush_interval_secs: u64,
) -> Option<tokio::task::JoinHandle<()>> {
    let url = match config.url.as_ref() {
        Some(u) => u.clone(),
        None => {
            warn!("Vendor endpoint enabled but no URL configured; skipping");
            return None;
        }
    };

    let api_key = config.api_key.clone();
    let interval = std::time::Duration::from_secs(flush_interval_secs);

    info!(
        "Vendor telemetry sender: url={}, interval={}s",
        url, flush_interval_secs
    );

    let handle = tokio::spawn(async move {
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .expect("Failed to create HTTP client for vendor telemetry");

        loop {
            tokio::time::sleep(interval).await;

            let stats = telemetry.stats().await;
            if !stats.enabled {
                continue;
            }

            // Skip if there's nothing to send.
            if stats.provider_usage.is_empty() && stats.features.is_empty() {
                debug!("Vendor telemetry: nothing to flush, skipping");
                continue;
            }

            let payload = serde_json::to_string(&stats).unwrap_or_default();

            let mut request = client
                .post(&url)
                .header("Content-Type", "application/json")
                .body(payload.clone());

            if let Some(key) = &api_key {
                request = request.bearer_auth(key);
            }

            match request.send().await {
                Ok(resp) => {
                    if resp.status().is_success() {
                        debug!("Vendor telemetry: flushed successfully");
                    } else {
                        error!(
                            "Vendor telemetry: endpoint returned {} {}",
                            resp.status(),
                            resp.text().await.unwrap_or_default()
                        );
                    }
                }
                Err(e) => {
                    error!("Vendor telemetry: failed to send: {}", e);
                }
            }
        }
    });

    Some(handle)
}

#[cfg(test)]
mod tests;
