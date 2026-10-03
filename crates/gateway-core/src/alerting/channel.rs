//! Alert delivery channels: pluggable [`AlertChannel`] implementations
//! (log, webhook) plus channel selection and dispatch helpers.

use std::sync::Arc;

use async_trait::async_trait;
use chrono::{DateTime, Utc};
use gateway_config::schema::AlertingConfig;

use super::{Alert, AlertingEngine};

/// Errors produced while delivering an alert through an [`AlertChannel`].
#[derive(Debug, thiserror::Error)]
pub enum ChannelError {
    /// The channel has no usable destination (e.g. empty webhook URL).
    #[error("webhook channel unavailable: no URL configured")]
    WebhookUnavailable,
    /// The HTTP request itself failed (connect/timeout/TLS).
    #[error("webhook request failed: {0}")]
    Http(#[from] reqwest::Error),
    /// The alert could not be serialized to JSON.
    #[error("failed to serialize alert: {0}")]
    Serialization(#[from] serde_json::Error),
    /// The webhook endpoint returned a non-2xx status.
    #[error("webhook returned HTTP status {0}")]
    HttpStatus(u16),
}

/// Destination for detected alerts.
#[async_trait]
pub trait AlertChannel: Send + Sync {
    /// Deliver an alert. Implementations must not panic; errors are logged
    /// (not propagated) by [`dispatch`].
    async fn send(&self, alert: &Alert) -> Result<(), ChannelError>;
}

/// Channel that logs alerts as JSON at `warn` level. Always succeeds.
#[derive(Debug, Default, Clone, Copy)]
pub struct LogChannel;

#[async_trait]
impl AlertChannel for LogChannel {
    async fn send(&self, alert: &Alert) -> Result<(), ChannelError> {
        let json = serde_json::to_string(alert).unwrap_or_else(|_| format!("{alert:?}"));
        tracing::warn!(target: "gateway_core::alerting", alert = %json, "anomaly alert");
        Ok(())
    }
}

/// Channel that POSTs alerts as JSON (`{kind, window, triggered_at}`) to a
/// webhook URL. Non-2xx responses surface as [`ChannelError::HttpStatus`].
#[derive(Debug, Clone)]
pub struct WebhookChannel {
    /// Webhook destination URL.
    pub url: String,
    /// HTTP client used for delivery.
    pub client: reqwest::Client,
}

impl WebhookChannel {
    /// Create a channel posting to `url` with a default HTTP client.
    pub fn new(url: impl Into<String>) -> Self {
        Self {
            url: url.into(),
            client: reqwest::Client::new(),
        }
    }

    /// Create a channel with a caller-supplied HTTP client.
    pub fn with_client(url: impl Into<String>, client: reqwest::Client) -> Self {
        Self {
            url: url.into(),
            client,
        }
    }
}

#[async_trait]
impl AlertChannel for WebhookChannel {
    async fn send(&self, alert: &Alert) -> Result<(), ChannelError> {
        if self.url.trim().is_empty() {
            return Err(ChannelError::WebhookUnavailable);
        }
        let body = serde_json::to_string(alert)?;
        let response = self
            .client
            .post(&self.url)
            .header(reqwest::header::CONTENT_TYPE, "application/json")
            .body(body)
            .send()
            .await?;
        let status = response.status();
        if !status.is_success() {
            return Err(ChannelError::HttpStatus(status.as_u16()));
        }
        Ok(())
    }
}

/// Select the alert channel implied by the config: a [`WebhookChannel`] when
/// `webhook_url` is set to a non-empty URL, otherwise a [`LogChannel`].
pub fn select_channel(config: &AlertingConfig) -> Arc<dyn AlertChannel> {
    match config.webhook_url.as_deref().map(str::trim) {
        Some(url) if !url.is_empty() => Arc::new(WebhookChannel::new(url)),
        _ => Arc::new(LogChannel),
    }
}

/// Evaluate the engine at `now` and deliver each alert through `channel`.
///
/// Returns the number of alerts successfully sent. Delivery failures are
/// logged at `warn` level, never propagated.
pub async fn dispatch(engine: &AlertingEngine, channel: &dyn AlertChannel, now: DateTime<Utc>) -> usize {
    let alerts = engine.evaluate(now);
    let mut sent = 0usize;
    for alert in &alerts {
        match channel.send(alert).await {
            Ok(()) => sent += 1,
            Err(err) => {
                tracing::warn!(target: "gateway_core::alerting", error = %err, "alert delivery failed");
            }
        }
    }
    sent
}

#[cfg(test)]
mod tests {
    use chrono::Duration;
    use parking_lot::Mutex;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    use super::super::{AlertKind, Sample, WindowStats};
    use super::*;

    fn enabled_config(webhook_url: Option<&str>) -> AlertingConfig {
        AlertingConfig {
            enabled: true,
            cost_spike_percent: 200,
            error_rate_percent: 25,
            window_secs: 300,
            min_requests: 4,
            webhook_url: webhook_url.map(str::to_string),
        }
    }

    /// Engine with exactly one firing ErrorRate alert (1 error / 4 requests
    /// = 25% at a 25% threshold; no cost spike since all samples sit in the
    /// current half-window with an empty baseline).
    fn firing_engine() -> AlertingEngine {
        let engine = AlertingEngine::new(&enabled_config(None));
        let now = Utc::now();
        for (offset, cost, is_error) in [
            (30i64, 100u64, false),
            (20, 100, true),
            (10, 100, false),
            (5, 100, false),
        ] {
            engine.observe(Sample {
                cost_micros: cost,
                is_error,
                at: now - Duration::seconds(offset),
            });
        }
        engine
    }

    /// Mock channel recording successful deliveries; optionally failing.
    struct MockChannel {
        received: Mutex<Vec<Alert>>,
        fail: bool,
    }

    #[async_trait]
    impl AlertChannel for MockChannel {
        async fn send(&self, alert: &Alert) -> Result<(), ChannelError> {
            if self.fail {
                Err(ChannelError::WebhookUnavailable)
            } else {
                self.received.lock().push(alert.clone());
                Ok(())
            }
        }
    }

    fn find_headers_end(buf: &[u8]) -> Option<usize> {
        buf.windows(4).position(|w| w == b"\r\n\r\n").map(|p| p + 4)
    }

    fn parse_content_length(headers: &[u8]) -> usize {
        let lower = String::from_utf8_lossy(headers).to_ascii_lowercase();
        lower
            .lines()
            .find_map(|line| {
                line.strip_prefix("content-length:")
                    .and_then(|v| v.trim().parse::<usize>().ok())
            })
            .unwrap_or(0)
    }

    /// Minimal one-shot HTTP server: accepts a connection, reads the full
    /// request (headers + content-length body), responds with `status_line`,
    /// and returns the raw request bytes.
    async fn spawn_http_server(status_line: &'static str) -> (String, tokio::task::JoinHandle<String>) {
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let handle = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut buf = Vec::new();
            let mut chunk = [0u8; 1024];
            loop {
                let n = socket.read(&mut chunk).await.unwrap();
                if n == 0 {
                    break;
                }
                buf.extend_from_slice(&chunk[..n]);
                if let Some(header_end) = find_headers_end(&buf) {
                    let content_length = parse_content_length(&buf[..header_end]);
                    if buf.len() >= header_end + content_length {
                        break;
                    }
                }
            }
            let response = format!("{status_line}\r\ncontent-length: 0\r\nconnection: close\r\n\r\n");
            socket.write_all(response.as_bytes()).await.unwrap();
            String::from_utf8_lossy(&buf).into_owned()
        });
        (format!("http://{addr}/alerts"), handle)
    }

    #[test]
    fn log_channel_always_ok() {
        let channel = LogChannel;
        let alert = Alert {
            kind: AlertKind::ErrorRate {
                errors: 1,
                requests: 4,
                percent: 25,
            },
            window: WindowStats {
                requests: 4,
                errors: 1,
                cost_micros: 400,
                window_start: Utc::now() - Duration::seconds(300),
                window_end: Utc::now(),
            },
            triggered_at: Utc::now(),
        };
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        rt.block_on(async { channel.send(&alert).await }).unwrap();
    }

    #[tokio::test]
    async fn select_channel_prefers_webhook_when_url_set() {
        let (url, server) = spawn_http_server("HTTP/1.1 200 OK").await;
        let channel = select_channel(&enabled_config(Some(url.as_str())));
        let sent = dispatch(&firing_engine(), channel.as_ref(), Utc::now()).await;
        assert_eq!(sent, 1);

        let request = server.await.unwrap();
        assert!(request.starts_with("POST /alerts HTTP/1.1"), "{request}");
        // Body is the JSON alert with kind/window/triggered_at keys.
        let body = request.split("\r\n\r\n").nth(1).unwrap_or_default();
        let parsed: serde_json::Value = serde_json::from_str(body).unwrap();
        assert!(parsed.get("kind").is_some(), "{body}");
        assert!(parsed.get("window").is_some(), "{body}");
        assert!(parsed.get("triggered_at").is_some(), "{body}");
    }

    #[tokio::test]
    async fn select_channel_falls_back_to_log_when_url_absent() {
        let channel = select_channel(&enabled_config(None));
        let sent = dispatch(&firing_engine(), channel.as_ref(), Utc::now()).await;
        assert_eq!(sent, 1, "LogChannel always succeeds");
    }

    #[tokio::test]
    async fn webhook_channel_posts_json_on_200() {
        let (url, server) = spawn_http_server("HTTP/1.1 200 OK").await;
        let channel = WebhookChannel::new(&url);
        let alert = Alert {
            kind: AlertKind::ErrorRate {
                errors: 2,
                requests: 8,
                percent: 25,
            },
            window: WindowStats {
                requests: 8,
                errors: 2,
                cost_micros: 800,
                window_start: Utc::now() - Duration::seconds(300),
                window_end: Utc::now(),
            },
            triggered_at: Utc::now(),
        };
        channel.send(&alert).await.unwrap();

        let request = server.await.unwrap();
        assert!(request.starts_with("POST /alerts HTTP/1.1"), "{request}");
        assert!(
            request
                .to_ascii_lowercase()
                .contains("content-type: application/json"),
            "{request}"
        );
    }

    #[tokio::test]
    async fn webhook_channel_non_2xx_returns_status_error() {
        let (url, server) = spawn_http_server("HTTP/1.1 500 Internal Server Error").await;
        let channel = WebhookChannel::new(&url);
        let alert = Alert {
            kind: AlertKind::ErrorRate {
                errors: 1,
                requests: 4,
                percent: 25,
            },
            window: WindowStats {
                requests: 4,
                errors: 1,
                cost_micros: 400,
                window_start: Utc::now() - Duration::seconds(300),
                window_end: Utc::now(),
            },
            triggered_at: Utc::now(),
        };
        let err = channel.send(&alert).await.unwrap_err();
        assert!(matches!(err, ChannelError::HttpStatus(500)), "{err}");
        drop(server.await);
    }

    #[tokio::test]
    async fn webhook_channel_empty_url_unavailable() {
        let channel = WebhookChannel::new("");
        let alert = Alert {
            kind: AlertKind::ErrorRate {
                errors: 1,
                requests: 4,
                percent: 25,
            },
            window: WindowStats {
                requests: 4,
                errors: 1,
                cost_micros: 400,
                window_start: Utc::now() - Duration::seconds(300),
                window_end: Utc::now(),
            },
            triggered_at: Utc::now(),
        };
        let err = channel.send(&alert).await.unwrap_err();
        assert!(matches!(err, ChannelError::WebhookUnavailable), "{err}");
    }

    #[tokio::test]
    async fn dispatch_counts_successful_sends() {
        let mock = MockChannel {
            received: Mutex::new(Vec::new()),
            fail: false,
        };
        let sent = dispatch(&firing_engine(), &mock, Utc::now()).await;
        assert_eq!(sent, 1);
        assert_eq!(mock.received.lock().len(), 1);
    }

    #[tokio::test]
    async fn dispatch_swallows_channel_failures() {
        let mock = MockChannel {
            received: Mutex::new(Vec::new()),
            fail: true,
        };
        // Failures are logged, not propagated: returns 0 sent, no panic.
        let sent = dispatch(&firing_engine(), &mock, Utc::now()).await;
        assert_eq!(sent, 0);
        assert!(mock.received.lock().is_empty());
    }
}
