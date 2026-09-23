use std::collections::HashSet;

use crate::bus::EventBus;
use crate::types::EventType;

#[cfg(test)]
mod tests;

/// Configuration for a single webhook endpoint.
#[derive(Debug, Clone)]
pub struct WebhookTarget {
    /// Human-readable name for logging.
    pub name: String,
    /// The URL to POST events to.
    pub url: String,
    /// Event types to forward. Empty means all events.
    pub events: HashSet<EventType>,
    /// Optional bearer token for Authorization header.
    pub auth_token: Option<String>,
    /// Max retry attempts on failure.
    pub max_retries: u32,
}

/// Delivers gateway events to external webhook endpoints via HTTP POST.
///
/// Each webhook target gets a filtered subscription on the [`EventBus`] and
/// forwards matching events as JSON to the configured URL.
pub struct WebhookDeliverer {
    client: reqwest::Client,
}

impl WebhookDeliverer {
    /// Creates a new deliverer with a shared HTTP client.
    pub fn new() -> Self {
        Self {
            client: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(10))
                .build()
                .expect("failed to create HTTP client"),
        }
    }

    /// Starts a background task that delivers events to the given webhook
    /// target. Returns a handle that can be used to stop the task.
    pub fn start_delivery(&self, bus: &EventBus, target: WebhookTarget) -> tokio::task::JoinHandle<()> {
        let client = self.client.clone();
        let url = target.url.clone();
        let name = target.name.clone();
        let auth_token = target.auth_token.clone();
        let max_retries = target.max_retries;
        let events = if target.events.is_empty() {
            // Subscribe to all events.
            HashSet::from([
                EventType::RequestReceived,
                EventType::RequestForwarded,
                EventType::ResponseReceived,
                EventType::ResponseSent,
                EventType::ErrorOccurred,
                EventType::ProviderAdded,
                EventType::ProviderRemoved,
                EventType::ProviderHealthChanged,
                EventType::ConfigReloaded,
                EventType::CacheHit,
                EventType::CacheMiss,
                EventType::RateLimitExceeded,
            ])
        } else {
            target.events
        };

        let mut subscriber = bus.subscribe_filtered(events);

        tokio::spawn(async move {
            tracing::info!(webhook = %name, url = %url, "webhook delivery started");
            while let Some(event) = subscriber.recv().await {
                let payload = match serde_json::to_string(&event) {
                    Ok(p) => p,
                    Err(e) => {
                        tracing::error!(webhook = %name, error = %e, "failed to serialize event");
                        continue;
                    }
                };

                let mut attempt = 0;
                loop {
                    attempt += 1;
                    let mut req = client.post(&url).header("Content-Type", "application/json");
                    if let Some(token) = &auth_token {
                        req = req.bearer_auth(token);
                    }
                    match req.body(payload.clone()).send().await {
                        Ok(resp) if resp.status().is_success() => {
                            tracing::debug!(webhook = %name, status = %resp.status(), "event delivered");
                            break;
                        }
                        Ok(resp) => {
                            tracing::warn!(
                                webhook = %name,
                                status = %resp.status(),
                                attempt,
                                "webhook delivery failed"
                            );
                        }
                        Err(e) => {
                            tracing::warn!(
                                webhook = %name,
                                error = %e,
                                attempt,
                                "webhook delivery error"
                            );
                        }
                    }
                    if attempt >= max_retries {
                        tracing::error!(
                            webhook = %name,
                            attempts = attempt,
                            "webhook delivery gave up after max retries"
                        );
                        break;
                    }
                    // Exponential backoff: 100ms, 200ms, 400ms, ...
                    let delay = std::time::Duration::from_millis(100 * 2u64.pow(attempt - 1));
                    tokio::time::sleep(delay).await;
                }
            }
            tracing::info!(webhook = %name, "webhook delivery stopped");
        })
    }
}

impl Default for WebhookDeliverer {
    fn default() -> Self {
        Self::new()
    }
}
