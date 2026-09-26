//! Configuration file watcher with mtime-based polling.
//!
//! `ConfigWatcher` monitors a configuration file for changes using mtime polling
//! and provides a `tokio::sync::watch` channel for subscribers to receive updates.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::watch;
use tokio::task::JoinHandle;

use crate::schema::GatewayConfig;
use crate::validation::{ConfigError, load_config_with_env, validate};

/// Default poll interval for checking file mtime changes.
const DEFAULT_POLL_INTERVAL: Duration = Duration::from_secs(1);

/// Configuration file watcher that polls for mtime changes.
///
/// # Example
///
/// ```no_run
/// use gateway_config::watch::ConfigWatcher;
///
/// # tokio_test::block_on(async {
/// let mut watcher = ConfigWatcher::new("config/default.yaml").await.unwrap();
/// let mut rx = watcher.reload_signal();
///
/// // Spawn a task to watch for changes
/// tokio::spawn(async move {
///     while rx.changed().await.is_ok() {
///         let config = rx.borrow().clone();
///         println!("Config reloaded: {:?}", config.server.port);
///     }
/// });
///
/// // Stop the watcher when done
/// watcher.stop().await;
/// # });
/// ```
pub struct ConfigWatcher {
    /// Path to the configuration file being watched.
    path: PathBuf,
    /// Channel sender for broadcasting config updates.
    sender: watch::Sender<Arc<GatewayConfig>>,
    /// Handle to the background polling task.
    task: Option<JoinHandle<()>>,
    /// Channel sender for stop signal.
    stop_sender: Option<tokio::sync::oneshot::Sender<()>>,
}

impl ConfigWatcher {
    /// Create a new config watcher and start polling in the background.
    ///
    /// # Arguments
    ///
    /// * `path` - Path to the configuration file to watch.
    ///
    /// # Returns
    ///
    /// A `ConfigWatcher` instance that can be used to:
    /// - Subscribe to config changes via `reload_signal()`
    /// - Stop the watcher via `stop()`
    ///
    /// # Errors
    ///
    /// Returns `ConfigError` if the initial config load fails.
    pub async fn new(path: impl AsRef<Path>) -> Result<Self, ConfigError> {
        let path = path.as_ref().to_path_buf();

        // Load initial config to validate it exists and is valid
        let initial_config = load_config_with_env(&path)?;
        validate(&initial_config)?;

        let initial_config = Arc::new(initial_config);
        let (sender, _receiver) = watch::channel(initial_config.clone());
        let (stop_sender, stop_receiver) = tokio::sync::oneshot::channel();

        // Spawn background polling task
        let watch_path = path.clone();
        let watch_sender = sender.clone();
        let task = tokio::spawn(async move {
            Self::poll_loop(watch_path, watch_sender, stop_receiver).await;
        });

        tracing::info!(
            path = %path.display(),
            poll_interval_secs = DEFAULT_POLL_INTERVAL.as_secs(),
            "Config watcher started"
        );

        Ok(Self {
            path,
            sender,
            task: Some(task),
            stop_sender: Some(stop_sender),
        })
    }

    /// Get a receiver that gets notified when the config is reloaded.
    ///
    /// The receiver will be updated whenever the config file changes and
    /// the new config passes validation.
    pub fn reload_signal(&self) -> watch::Receiver<Arc<GatewayConfig>> {
        self.sender.subscribe()
    }

    /// Get the current config value (snapshot).
    pub fn current_config(&self) -> Arc<GatewayConfig> {
        self.sender.borrow().clone()
    }

    /// Stop the background polling task.
    ///
    /// This consumes the watcher and waits for the background task to finish.
    pub async fn stop(mut self) {
        if let Some(sender) = self.stop_sender.take() {
            let _ = sender.send(());
        }
        if let Some(task) = self.task.take() {
            let _ = task.await;
        }
        tracing::info!(path = %self.path.display(), "Config watcher stopped");
    }

    /// Background polling loop that checks file mtime periodically.
    async fn poll_loop(
        path: PathBuf,
        sender: watch::Sender<Arc<GatewayConfig>>,
        mut stop_receiver: tokio::sync::oneshot::Receiver<()>,
    ) {
        let mut last_mtime = Self::get_mtime(&path);
        let mut interval = tokio::time::interval(DEFAULT_POLL_INTERVAL);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

        loop {
            tokio::select! {
                _ = interval.tick() => {
                    let current_mtime = Self::get_mtime(&path);

                    // Check if file was modified
                    if current_mtime != last_mtime {
                        tracing::debug!(
                            path = %path.display(),
                            old_mtime = ?last_mtime,
                            new_mtime = ?current_mtime,
                            "Config file mtime changed, attempting reload"
                        );

                        match Self::try_reload(&path) {
                            Ok(new_config) => {
                                // Only update if config actually changed
                                let config_changed = {
                                    let current = sender.borrow();
                                    !Arc::ptr_eq(&current, &new_config)
                                };

                                if config_changed {
                                    let _ = sender.send(new_config);
                                    tracing::info!(
                                        path = %path.display(),
                                        "Configuration reloaded successfully"
                                    );
                                } else {
                                    tracing::debug!(
                                        path = %path.display(),
                                        "Config file changed but content is identical, skipping reload"
                                    );
                                }
                            }
                            Err(e) => {
                                tracing::error!(
                                    path = %path.display(),
                                    error = %e,
                                    "Failed to reload configuration, keeping previous config"
                                );
                            }
                        }

                        last_mtime = current_mtime;
                    }
                }
                _ = &mut stop_receiver => {
                    tracing::debug!("Config watcher stop signal received");
                    break;
                }
            }
        }
    }

    /// Try to load and validate a config file, returning the new config on success.
    fn try_reload(path: &Path) -> Result<Arc<GatewayConfig>, ConfigError> {
        let config = load_config_with_env(path)?;
        validate(&config)?;
        Ok(Arc::new(config))
    }

    /// Get the modification time of a file, returning None if the file doesn't exist.
    fn get_mtime(path: &Path) -> Option<std::time::SystemTime> {
        std::fs::metadata(path).ok().and_then(|m| m.modified().ok())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use tempfile::NamedTempFile;

    /// Helper to create a temp config file with valid YAML content.
    fn create_temp_config(content: &str) -> NamedTempFile {
        let mut file = NamedTempFile::with_suffix(".yaml").expect("Failed to create temp file");
        file.write_all(content.as_bytes())
            .expect("Failed to write config content");
        file.flush().expect("Failed to flush config file");
        file
    }

    /// Valid minimal gateway config for testing.
    const VALID_CONFIG: &str = r#"
server:
  host: "127.0.0.1"
  port: 8080
providers:
  openai:
    api_key: "sk-test-key"
    base_url: "https://api.openai.com/v1"
    models: ["gpt-4"]
routing:
  default_provider: "openai"
  fallback_providers: []
cache:
  enabled: false
  ttl_seconds: 300
  max_size: 1000
telemetry:
  enabled: false
metering:
  enabled: false
auth:
  api_keys: []
  required: false
events:
  enabled: false
  capacity: 1000
storage:
  backend: "sqlite"
  database_path: "gateway.db"
  max_connections: 5
"#;

    #[tokio::test]
    async fn test_config_watcher_new() {
        let file = create_temp_config(VALID_CONFIG);
        let watcher = ConfigWatcher::new(file.path()).await;
        assert!(watcher.is_ok(), "ConfigWatcher should create successfully");

        let watcher = watcher.unwrap();
        let config = watcher.current_config();
        assert_eq!(config.server.port, 8080);

        watcher.stop().await;
    }

    #[tokio::test]
    async fn test_config_watcher_invalid_initial_config() {
        let file = create_temp_config("invalid: yaml: content: [");
        let watcher = ConfigWatcher::new(file.path()).await;
        assert!(
            watcher.is_err(),
            "ConfigWatcher should fail with invalid config"
        );
    }

    #[tokio::test]
    async fn test_config_watcher_reload_signal() {
        let file = create_temp_config(VALID_CONFIG);
        let watcher = ConfigWatcher::new(file.path()).await.unwrap();
        let mut rx = watcher.reload_signal();

        // Initial value should be available via borrow
        let initial = rx.borrow().clone();
        assert_eq!(initial.server.port, 8080);

        watcher.stop().await;
    }

    #[tokio::test]
    async fn test_config_watcher_detects_change() {
        // Use a fixed path so we can control mtime precisely
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.yaml");

        // Write initial config
        std::fs::write(&path, VALID_CONFIG).unwrap();

        let watcher = ConfigWatcher::new(&path).await.unwrap();
        let mut rx = watcher.reload_signal();

        // Consume initial value
        let _ = rx.borrow_and_update();

        // Wait for 2 seconds to ensure mtime changes (file systems have 1s resolution)
        tokio::time::sleep(Duration::from_secs(2)).await;

        // Modify the config file
        let modified_config = VALID_CONFIG.replace("port: 8080", "port: 9090");
        std::fs::write(&path, modified_config).unwrap();

        // Wait for the watcher to detect the change (poll interval is 1s, give it 4s)
        let reload_result = tokio::time::timeout(Duration::from_secs(4), rx.changed()).await;

        assert!(
            reload_result.is_ok(),
            "Should detect config change within 4 seconds"
        );
        assert!(
            reload_result.unwrap().is_ok(),
            "Channel should not be closed"
        );

        let new_config = rx.borrow().clone();
        assert_eq!(
            new_config.server.port, 9090,
            "Config should be reloaded with new port"
        );

        watcher.stop().await;
    }

    #[tokio::test]
    async fn test_config_watcher_keeps_old_config_on_invalid() {
        let mut file = create_temp_config(VALID_CONFIG);
        let watcher = ConfigWatcher::new(file.path()).await.unwrap();
        let mut rx = watcher.reload_signal();

        // Consume initial value
        let _ = rx.borrow_and_update();

        // Write invalid config
        file.write_all(b"invalid: yaml: [").unwrap();
        file.flush().unwrap();

        // Wait a bit for the watcher to process
        tokio::time::sleep(Duration::from_millis(1500)).await;

        // Config should still be the old valid one
        let config = rx.borrow().clone();
        assert_eq!(
            config.server.port, 8080,
            "Should keep old valid config when new config is invalid"
        );

        watcher.stop().await;
    }

    #[tokio::test]
    async fn test_config_watcher_keeps_old_config_on_validation_failure() {
        let mut file = create_temp_config(VALID_CONFIG);
        let watcher = ConfigWatcher::new(file.path()).await.unwrap();
        let mut rx = watcher.reload_signal();

        // Consume initial value
        let _ = rx.borrow_and_update();

        // Write config that parses but fails validation (empty providers)
        let bad_validation_config = r#"
server:
  host: "127.0.0.1"
  port: 8080
providers: {}
routing:
  default_provider: "nonexistent"
  fallback_providers: []
cache:
  enabled: false
  ttl_seconds: 300
  max_size: 1000
telemetry:
  enabled: false
metering:
  enabled: false
auth:
  api_keys: []
  required: false
events:
  enabled: false
  capacity: 1000
storage:
  backend: "sqlite"
  database_path: "gateway.db"
  max_connections: 5
"#;
        file.write_all(bad_validation_config.as_bytes()).unwrap();
        file.flush().unwrap();

        // Wait a bit for the watcher to process
        tokio::time::sleep(Duration::from_millis(1500)).await;

        // Config should still be the old valid one
        let config = rx.borrow().clone();
        assert_eq!(
            config.server.port, 8080,
            "Should keep old valid config when validation fails"
        );

        watcher.stop().await;
    }

    #[tokio::test]
    async fn test_config_watcher_stop() {
        let file = create_temp_config(VALID_CONFIG);
        let watcher = ConfigWatcher::new(file.path()).await.unwrap();

        // Stop should complete without hanging
        let stop_result = tokio::time::timeout(Duration::from_secs(2), watcher.stop()).await;
        assert!(stop_result.is_ok(), "Stop should complete within 2 seconds");
    }

    #[test]
    fn test_get_mtime_nonexistent() {
        let mtime = ConfigWatcher::get_mtime(Path::new("/nonexistent/path/config.yaml"));
        assert!(
            mtime.is_none(),
            "Non-existent file should return None mtime"
        );
    }

    #[test]
    fn test_try_reload_valid() {
        let file = create_temp_config(VALID_CONFIG);
        let result = ConfigWatcher::try_reload(file.path());
        assert!(result.is_ok(), "Valid config should reload successfully");
    }

    #[test]
    fn test_try_reload_invalid() {
        let file = create_temp_config("invalid: yaml: [");
        let result = ConfigWatcher::try_reload(file.path());
        assert!(result.is_err(), "Invalid config should fail to reload");
    }
}
