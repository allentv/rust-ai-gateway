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
mod tests {
    use std::sync::Arc;

    use gateway_config::schema::VendorEndpointConfig;

    use super::*;
    use crate::usage_telemetry::{UsageTelemetry, tests::test_config};

    /// Spin up a tiny TCP server that captures POST bodies.
    /// Returns (handle, receiver, address).
    fn mock_vendor_server() -> (
        tokio::task::JoinHandle<()>,
        tokio::sync::mpsc::Receiver<(String, String)>,
        std::net::SocketAddr,
    ) {
        let (tx, rx) = tokio::sync::mpsc::channel(4);
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();

        let handle = tokio::spawn(async move {
            use tokio::io::{AsyncReadExt, AsyncWriteExt};

            listener.set_nonblocking(true).unwrap();
            let listener = tokio::net::TcpListener::from_std(listener).unwrap();
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let mut buf = vec![0u8; 4096];
                let n = stream.read(&mut buf).await.unwrap_or(0);

                let request = String::from_utf8_lossy(&buf[..n]).to_string();
                let auth = request
                    .lines()
                    .find(|l| l.to_lowercase().starts_with("authorization:"))
                    .map(|l| l.trim().to_string())
                    .unwrap_or_default();
                let body = request.split("\r\n\r\n").nth(1).unwrap_or("").to_string();

                let _ = tx.send((auth, body)).await;

                let response = b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}";
                let _ = stream.write_all(response).await;
            }
        });

        (handle, rx, addr)
    }

    #[tokio::test]
    async fn test_flushes_stats_to_vendor() {
        let (server, mut rx, addr) = mock_vendor_server();

        let telemetry = Arc::new(UsageTelemetry::new(&test_config(true)));
        telemetry.record_request("openai", 100, 50).await;

        let config = VendorEndpointConfig {
            enabled: true,
            url: Some(format!("http://{}/v1/usage", addr)),
            api_key: Some("test-key".to_string()),
        };

        let sender = spawn(&config, telemetry, 1);
        assert!(sender.is_some());

        let (auth, body) = tokio::time::timeout(std::time::Duration::from_secs(3), rx.recv())
            .await
            .expect("timeout waiting for vendor POST")
            .expect("channel closed");

        assert!(
            auth.contains("test-key"),
            "should send Bearer token, got: {auth}"
        );
        assert!(
            body.contains("openai"),
            "body should contain provider: {body}"
        );
        assert!(
            body.contains("100"),
            "body should contain prompt_tokens: {body}"
        );
        assert!(
            body.contains("50"),
            "body should contain completion_tokens: {body}"
        );

        sender.unwrap().abort();
        server.abort();
    }

    #[tokio::test]
    async fn test_skips_flush_when_no_data() {
        let (server, mut rx, addr) = mock_vendor_server();

        let telemetry = Arc::new(UsageTelemetry::new(&test_config(true)));

        let config = VendorEndpointConfig {
            enabled: true,
            url: Some(format!("http://{}/v1/usage", addr)),
            api_key: None,
        };

        let sender = spawn(&config, telemetry, 1);
        assert!(sender.is_some());

        // Should timeout — nothing to flush
        let result = tokio::time::timeout(std::time::Duration::from_secs(2), rx.recv()).await;
        assert!(result.is_err(), "should not receive POST when no data");

        sender.unwrap().abort();
        server.abort();
    }

    #[tokio::test]
    async fn test_no_url_returns_none() {
        let telemetry = Arc::new(UsageTelemetry::new(&test_config(true)));

        let config = VendorEndpointConfig {
            enabled: true,
            url: None,
            api_key: None,
        };

        let sender = spawn(&config, telemetry, 60);
        assert!(sender.is_none(), "should return None when URL is absent");
    }

    #[tokio::test]
    async fn test_flushes_multiple_providers() {
        let (server, mut rx, addr) = mock_vendor_server();

        let telemetry = Arc::new(UsageTelemetry::new(&test_config(true)));
        telemetry.record_request("openai", 100, 50).await;
        telemetry.record_request("anthropic", 200, 100).await;

        let config = VendorEndpointConfig {
            enabled: true,
            url: Some(format!("http://{}/v1/usage", addr)),
            api_key: None,
        };

        let sender = spawn(&config, telemetry, 1);

        let (_, body) = tokio::time::timeout(std::time::Duration::from_secs(3), rx.recv())
            .await
            .expect("timeout")
            .expect("channel closed");

        assert!(body.contains("openai"), "should include openai: {body}");
        assert!(
            body.contains("anthropic"),
            "should include anthropic: {body}"
        );

        sender.unwrap().abort();
        server.abort();
    }
}
