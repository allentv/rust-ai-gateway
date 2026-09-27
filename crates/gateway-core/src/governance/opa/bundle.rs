use std::time::Duration;

/// Background task that polls an OPA bundle URL for updates using ETag/If-None-Match.
pub struct BundlePoller {
    client: reqwest::Client,
    url: String,
    poll_interval: Duration,
    etag: parking_lot::RwLock<Option<String>>,
}

impl BundlePoller {
    /// Create a new bundle poller.
    pub fn new(url: String, poll_interval_secs: u64) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(30))
            .build()
            .expect("failed to build reqwest client for bundle poller");

        Self {
            client,
            url,
            poll_interval: Duration::from_secs(poll_interval_secs),
            etag: parking_lot::RwLock::new(None),
        }
    }

    /// Start the background polling task. Returns a JoinHandle.
    pub fn start(self) -> tokio::task::JoinHandle<()> {
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(self.poll_interval).await;
                if let Err(e) = self.poll_once().await {
                    tracing::error!(error = %e, url = %self.url, "bundle poll failed");
                }
            }
        })
    }

    /// Poll the bundle URL once. Uses ETag to avoid re-downloading unchanged bundles.
    async fn poll_once(&self) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        let mut request = self.client.get(&self.url);

        // Add If-None-Match header if we have an ETag
        {
            let etag = self.etag.read();
            if let Some(ref tag) = *etag {
                request = request.header("If-None-Match", tag.as_str());
            }
        }

        let response = request.send().await?;

        match response.status() {
            reqwest::StatusCode::NOT_MODIFIED => {
                tracing::debug!(url = %self.url, "bundle unchanged (304)");
                Ok(())
            }
            reqwest::StatusCode::OK => {
                // Store new ETag
                if let Some(tag) = response.headers().get("etag")
                    && let Ok(tag_str) = tag.to_str()
                {
                    *self.etag.write() = Some(tag_str.to_string());
                }

                let body = response.text().await?;
                tracing::info!(
                    url = %self.url,
                    size = body.len(),
                    "bundle downloaded"
                );
                Ok(())
            }
            status => Err(format!("unexpected status {status} from bundle URL").into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn poller_construction() {
        let poller = BundlePoller::new("http://localhost:8181/bundles/gateway".to_string(), 30);
        assert_eq!(poller.url, "http://localhost:8181/bundles/gateway");
        assert_eq!(poller.poll_interval, Duration::from_secs(30));
        assert!(poller.etag.read().is_none());
    }

    #[tokio::test]
    async fn poll_fails_on_unreachable() {
        let poller = BundlePoller::new("http://127.0.0.1:19999/bundles".to_string(), 1);
        let result = poller.poll_once().await;
        assert!(result.is_err());
    }
}
