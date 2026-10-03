use std::sync::Arc;

use gateway_config::schema::{GatewayConfig, PolicyEngineType};
use gateway_core::cache::{CacheInstances, SessionCache};
use gateway_core::governance::PolicyEngine;
use gateway_core::hot_reload::Rebuildable;
use gateway_core::middleware::{AuthValidator, ChatCache, CostMeter, KeyRateLimiter, ProviderRateLimiter};
use gateway_events::{EventBus, PluginManager, PluginRegistry, SubscriptionStore};

use crate::AppState;

/// Start the config file watcher and spawn a background task that rebuilds
/// gateway state when the config file changes. Returns the watcher handle
/// (must be kept alive) and the reload task join handle.
pub async fn start_config_watcher(
    config_path: &str,
    state: Arc<AppState>,
) -> anyhow::Result<(gateway_config::ConfigWatcher, tokio::task::JoinHandle<()>)> {
    let config_watcher = gateway_config::ConfigWatcher::new(config_path)
        .await
        .map_err(|e| anyhow::anyhow!("Failed to start config watcher: {}", e))?;
    let mut reload_rx = config_watcher.reload_signal();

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
                &state_for_reload.cache_instances,
                &new_config,
            )
            .await
            {
                Ok(()) => {
                    // File config wins over runtime CRUD: re-seed the provider
                    // registry and align readiness targets. rebuild_all already
                    // rebuilt the router from the new config; after reseed the
                    // registry matches it exactly (runtime adds/updates and
                    // tombstones are discarded — documented precedence).
                    state_for_reload
                        .provider_registry
                        .reseed(&new_config.providers);
                    *state_for_reload
                        .readiness_targets
                        .write()
                        .expect("readiness_targets lock poisoned") = new_config
                        .providers
                        .iter()
                        .map(|(name, p)| (name.clone(), p.base_url.clone(), p.api_key.clone()))
                        .collect();
                    tracing::info!("State rebuilt successfully from new config");
                    event_bus.publish(gateway_events::types::GatewayEvent::ConfigReloaded {
                        timestamp: chrono::Utc::now(),
                    });
                }
                Err(e) => {
                    tracing::error!("Failed to rebuild state from new config: {}", e);
                    tracing::info!("Keeping previous configuration");
                }
            }
        }
    });

    Ok((config_watcher, reload_handle))
}

/// Initialize all gateway state from config: router, rate limiters, cache, storage.
pub async fn init_state(config: &GatewayConfig) -> anyhow::Result<Arc<AppState>> {
    // Named cache instances (response / rate_limit / session), built first so
    // startup fails fast on an invalid backend or unreachable Redis.
    let cache_instances = Arc::new(
        CacheInstances::from_config(&config.cache)
            .await
            .expect("Failed to create cache instances"),
    );

    // Initialize telemetry (no-op when disabled; never fail startup)
    let instruments = match gateway_core::telemetry::init(&config.telemetry) {
        Ok((_tracer, _meter, instruments)) => {
            tracing::info!("Telemetry initialized");
            Arc::new(instruments)
        }
        Err(e) => {
            tracing::warn!("Telemetry initialization failed: {}", e);
            // Build no-op instruments so recording calls are safe.
            // We need a meter to create them — use a disabled config to get one.
            let (_, _, noop_instruments) =
                gateway_core::telemetry::init(&gateway_config::schema::TelemetryConfig::default())
                    .expect("disabled telemetry init must not fail");
            Arc::new(noop_instruments)
        }
    };

    let router = gateway_core::router::Router::new(config).expect("Failed to create router");
    let readiness_targets = std::sync::RwLock::new(
        config
            .providers
            .iter()
            .map(|(name, p)| (name.clone(), p.base_url.clone(), p.api_key.clone()))
            .collect::<Vec<(String, String, String)>>(),
    );

    let storage = match gateway_core::storage::StorageFactory::create(&config.storage).await {
        Ok(backend) => {
            if let Err(e) = backend.run_migrations().await {
                tracing::error!("Storage migrations failed: {}", e);
                return Err(anyhow::anyhow!("Storage migration failed: {}", e));
            }
            tracing::info!("Storage backend initialized: {}", config.storage.backend);
            Some(backend)
        }
        Err(e) => {
            tracing::error!("Storage initialization failed: {}", e);
            return Err(anyhow::anyhow!("Storage initialization failed: {}", e));
        }
    };

    // Create AuthManager for dual key loading (config + SQLite)
    let auth_manager = Arc::new(gateway_core::auth::AuthManager::new(
        config.auth.api_keys.clone(),
        config.auth.required,
    ));

    // Create JWT manager
    let jwt_secret =
        std::env::var("GATEWAY_JWT_SECRET").unwrap_or_else(|_| "gateway-jwt-secret-change-in-production".to_string());
    let jwt = Arc::new(gateway_core::auth::jwt::JwtManager::new(
        jwt_secret.as_bytes(),
        24,
    ));

    // Initialize KeyStore for secure API key lifecycle management
    let mut key_store = None;
    if let Some(backend) = &storage {
        let pool = backend.pool().as_pool();
        match gateway_core::key_store::KeyStore::new(pool.clone()).await {
            Ok(ks) => {
                // Import config keys on first startup (empty database)
                if let Ok(true) = ks.is_empty().await
                    && !config.auth.api_keys.is_empty()
                {
                    match ks.import_config_keys(&config.auth.api_keys).await {
                        Ok(count) => {
                            tracing::info!(count, "imported config API keys into database");
                        }
                        Err(e) => {
                            tracing::error!("Failed to import config API keys: {}", e);
                        }
                    }
                }
                key_store = Some(Arc::new(ks));
                tracing::info!("KeyStore initialized");
            }
            Err(e) => {
                tracing::error!("Failed to initialize KeyStore: {}", e);
            }
        }
    }

    // Load dynamic keys from database and start refresh task
    if let Some(backend) = &storage {
        let pool = backend.pool().as_pool();

        // Bootstrap default admin user on first startup
        match gateway_core::user_store::UserStore::list_users(pool).await {
            Ok(users) if users.is_empty() => {
                let hash = bcrypt::hash("changeme", 12).expect("Failed to hash default admin password");
                match gateway_core::user_store::UserStore::create_user(
                    pool,
                    "admin@tributaryproxy.com",
                    Some(&hash),
                    "Admin",
                    "admin",
                    "password",
                )
                .await
                {
                    Ok(_) => {
                        tracing::warn!("Created default admin user (admin/changeme). CHANGE THE PASSWORD IMMEDIATELY.")
                    }
                    Err(e) => tracing::error!("Failed to create default admin user: {}", e),
                }
            }
            Ok(_) => tracing::info!("Users table has existing users, skipping admin bootstrap"),
            Err(e) => tracing::warn!("Could not check users table for bootstrap: {}", e),
        }

        if let Err(e) = auth_manager.load_dynamic_keys(pool).await {
            tracing::warn!("Failed to load dynamic API keys: {}", e);
        }
        let am = auth_manager.clone();
        let pool = pool.clone();
        tokio::spawn(async move {
            am.start_refresh_task(pool).await;
        });
    }

    let password_auth_disabled = config.auth.sso.as_ref().is_some_and(|s| s.enabled);

    // Initialize governance policy engine
    let governance_engine: Option<Arc<dyn PolicyEngine>> = config.governance.as_ref().and_then(|g| {
        if !g.enabled {
            return None;
        }
        match g.engine {
            PolicyEngineType::Builtin => {
                tracing::info!("Governance engine: builtin (allow-all)");
                Some(Arc::new(gateway_core::governance::engine::BuiltinEngine) as Arc<dyn PolicyEngine>)
            }
            PolicyEngineType::Opa => {
                let opa = g.opa.as_ref()?;
                tracing::info!(
                    endpoint = %opa.endpoint,
                    package = %opa.package,
                    rule = %opa.rule,
                    "Governance engine: opa"
                );
                Some(Arc::new(gateway_core::governance::opa::OpaEngine::new(
                    opa.endpoint.clone(),
                    opa.timeout_ms,
                    opa.package.clone(),
                    opa.rule.clone(),
                    opa.fallback.clone(),
                )) as Arc<dyn PolicyEngine>)
            }
        }
    });

    // Initialize event bus
    let event_bus = EventBus::new(config.events.capacity);
    if config.events.enabled {
        tracing::info!(capacity = config.events.capacity, "Event bus initialized");
    } else {
        tracing::debug!("Event bus initialized (events disabled in config)");
    }

    // Initialize plugin manager
    let plugin_manager = Arc::new(PluginManager::new(event_bus.clone()));

    // Initialize plugin registry with built-in plugins. The audit-logger is
    // registered later as a concrete instance with its storage sink wired.
    let mut plugin_registry = PluginRegistry::new();
    for (name, plugin) in gateway_events::plugins::create_builtin_plugins() {
        if name == "audit-logger" {
            continue;
        }
        let priority = plugin.priority();
        plugin_registry.register(plugin, priority);
        tracing::info!(plugin = %name, priority = priority, "registered built-in plugin");
    }

    // Initialize subscription store
    let subscription_store = Arc::new(SubscriptionStore::new());

    // ── Enterprise components (Phase 1) ────────────────────────────────

    // SSO service (OIDC/SAML). Fail fast on invalid config when enabled.
    let sso = match config.auth.sso.as_ref() {
        Some(sso_cfg) if sso_cfg.enabled => {
            let metadata_xml = match sso_cfg.saml.as_ref().and_then(|s| s.metadata_url.as_ref()) {
                Some(url) => {
                    let resp = reqwest::get(url.as_str())
                        .await
                        .map_err(|e| anyhow::anyhow!("SSO SAML metadata fetch failed: {e}"))?;
                    if !resp.status().is_success() {
                        return Err(anyhow::anyhow!(
                            "SSO SAML metadata fetch failed: HTTP {} from {url}",
                            resp.status()
                        ));
                    }
                    Some(
                        resp.text()
                            .await
                            .map_err(|e| anyhow::anyhow!("SSO SAML metadata read failed: {e}"))?,
                    )
                }
                None => None,
            };
            let service = match &metadata_xml {
                Some(xml) => gateway_core::sso::SsoService::with_saml_metadata(sso_cfg, xml),
                None => gateway_core::sso::SsoService::new(sso_cfg),
            }
            .map_err(|e| anyhow::anyhow!("SSO initialization failed: {e}"))?;
            tracing::info!("SSO service initialized");
            Some(Arc::new(service))
        }
        _ => None,
    };

    // Dynamic provider registry, seeded from static config.
    let provider_registry = Arc::new(gateway_core::router::ProviderRegistry::new(
        &config.providers,
    ));

    // Per-key budget/TPM usage tracker, seeded from existing KeyStore rows.
    let key_usage = Arc::new(gateway_core::key_store::budget::KeyUsageTracker::new());
    if let Some(ks) = &key_store {
        match ks.list_keys().await {
            Ok(rows) => {
                let mut seeded = 0u32;
                for row in rows.iter().filter(|r| r.revoked_at.is_none()) {
                    if let Some(meta_json) = &row.metadata
                        && let Ok(meta) = serde_json::from_str::<gateway_core::key_store::KeyMetadata>(meta_json)
                    {
                        key_usage.set_key_limits(&row.id, meta.tokens_per_minute, meta.budget);
                        seeded = seeded.saturating_add(1);
                    }
                }
                if seeded > 0 {
                    tracing::info!(seeded, "key usage tracker limits seeded from key store");
                }
            }
            Err(e) => tracing::warn!("Failed to seed key usage tracker from key store: {e}"),
        }
    }

    // Anomaly alerting engine + periodic dispatch task.
    let alerting = if config.alerting.enabled {
        let engine = Arc::new(gateway_core::alerting::AlertingEngine::new(
            &config.alerting,
        ));
        let channel = gateway_core::alerting::select_channel(&config.alerting);
        let dispatch_engine = engine.clone();
        let interval = std::time::Duration::from_secs(config.alerting.window_secs.max(1));
        tokio::spawn(async move {
            loop {
                tokio::time::sleep(interval).await;
                let n = gateway_core::alerting::dispatch(&dispatch_engine, channel.as_ref(), chrono::Utc::now()).await;
                if n > 0 {
                    tracing::info!(alerts = n, "dispatched alerting evaluations");
                }
            }
        });
        tracing::info!("Alerting engine initialized");
        Some(engine)
    } else {
        None
    };

    // Persistent audit store (storage sink) + daily retention purge task.
    let audit_store = match (&config.audit.enabled, &config.audit.sink) {
        (true, gateway_config::schema::AuditSink::Storage) => match &storage {
            Some(backend) => {
                let store = Arc::new(gateway_core::storage::AuditStore::new(backend.pool()));
                let purge_store = store.clone();
                let retention_days = config.audit.retention_days;
                tokio::spawn(async move {
                    loop {
                        tokio::time::sleep(std::time::Duration::from_secs(24 * 3600)).await;
                        match purge_store.purge_older_than(retention_days).await {
                            Ok(n) if n > 0 => tracing::info!(purged = n, "audit logs purged past retention"),
                            Ok(_) => {}
                            Err(e) => tracing::warn!("Audit log retention purge failed: {e}"),
                        }
                    }
                });
                tracing::info!(
                    retention_days,
                    "Audit store initialized with retention purge"
                );
                Some(store)
            }
            None => {
                tracing::warn!("Audit logging enabled with storage sink but no storage backend — audit disabled");
                None
            }
        },
        (true, gateway_config::schema::AuditSink::Stdout) => {
            tracing::info!("Audit logging enabled with stdout sink — no storage store");
            None
        }
        (false, _) => None,
    };

    // Concrete audit-logger instance with the storage sink wired — replaces
    // the inert builtin skipped above. Without audit_store (disabled or
    // stdout sink) the plugin stays sinkless (buffer-only).
    use gateway_events::plugin::Plugin as _;
    let audit_plugin = Arc::new(gateway_events::plugins::AuditLoggerPlugin::new());
    if let Some(store) = &audit_store {
        audit_plugin.set_sink(Some(Arc::new(
            crate::handlers::audit::StorageAuditSink::new(store.clone()),
        )));
        tracing::info!("Audit sink wired to storage backend");
    }
    let audit_priority = audit_plugin.priority();
    plugin_registry.register(audit_plugin, audit_priority);
    tracing::info!(priority = audit_priority, "registered audit-logger plugin");

    let plugin_registry = Arc::new(plugin_registry);

    // Event → plugin dispatch pump. The EventBus is a broadcast channel;
    // registered plugins only see events when this task forwards them
    // (otherwise the audit logger, metrics exporter, etc. are inert).
    {
        let mut rx = event_bus.subscribe();
        let registry = plugin_registry.clone();
        tokio::spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(event) => registry.dispatch(&event).await,
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                        tracing::warn!(dropped = n, "plugin dispatch lagged");
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        });
    }

    Ok(Arc::new(AppState {
        router: Rebuildable::new(router),
        rate_limiter: Rebuildable::new(ProviderRateLimiter::with_backend(
            &config.providers,
            cache_instances.rate_limit(),
        )),
        key_rate_limiter: Rebuildable::new(KeyRateLimiter::from_config(config.auth.rate_limit.as_ref())),
        cache: Arc::new(ChatCache::from_backend(cache_instances.response().clone())),
        session: Arc::new(SessionCache::new(cache_instances.session())),
        cache_instances,
        auth: Rebuildable::new(AuthValidator::new(
            config.auth.api_keys.clone(),
            config.auth.required,
        )),
        cost_meter: Arc::new(CostMeter::new(&config.metering)),
        instruments,
        readiness_targets,
        storage,
        auth_manager: Some(auth_manager),
        key_store,
        jwt: Some(jwt),
        usage_telemetry: Arc::new(gateway_core::usage_telemetry::UsageTelemetry::new(
            &config.usage_telemetry,
        )),
        event_bus,
        plugin_manager,
        plugin_registry,
        subscription_store,
        mcp_registry: Arc::new(gateway_core::mcp::McpRegistry::new()),
        mcp_config_enabled: config.mcp.enabled,
        password_auth_disabled,
        governance_engine,
        sso,
        provider_registry,
        key_usage,
        alerting,
        audit_store,
        config: config.clone(),
    }))
}

/// Wait for Ctrl+C or SIGTERM, then log shutdown.
pub async fn shutdown_signal() {
    let ctrl_c = async {
        tokio::signal::ctrl_c()
            .await
            .expect("Failed to install Ctrl+C handler");
    };

    #[cfg(unix)]
    let terminate = async {
        tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("Failed to install signal handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    tracing::info!("Shutdown signal received, starting graceful shutdown");
}

/// Start the server with plain HTTP (no TLS).
pub async fn start_plain(addr: std::net::SocketAddr, app: axum::Router) -> anyhow::Result<()> {
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("Server listening on {}", addr);

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    tracing::info!("Server shut down gracefully");
    Ok(())
}

/// Start the server with HTTPS (TLS termination via rustls).
pub async fn start_tls(
    addr: std::net::SocketAddr,
    app: axum::Router,
    tls_config: &gateway_config::schema::TlsConfig,
) -> anyhow::Result<()> {
    use axum_server::tls_rustls::RustlsConfig;

    let cert_file = tls_config
        .cert_file
        .as_deref()
        .ok_or_else(|| anyhow::anyhow!("TLS enabled but cert_file not set"))?;
    let key_file = tls_config
        .key_file
        .as_deref()
        .ok_or_else(|| anyhow::anyhow!("TLS enabled but key_file not set"))?;

    let rustls_config = RustlsConfig::from_pem_file(cert_file, key_file)
        .await
        .map_err(|e| anyhow::anyhow!("Failed to load TLS certificate from {cert_file} and {key_file}: {e}"))?;

    tracing::info!("TLS enabled, server listening on {}", addr);

    let handle = axum_server::Handle::new();
    let shutdown_handle = handle.clone();

    tokio::spawn(async move {
        shutdown_signal().await;
        tracing::info!("Initiating graceful TLS server shutdown...");
        shutdown_handle.graceful_shutdown(Some(std::time::Duration::from_secs(30)));
    });

    axum_server::bind_rustls(addr, rustls_config)
        .handle(handle)
        .serve(app.into_make_service())
        .await
        .map_err(|e| anyhow::anyhow!("TLS server error: {e}"))?;

    tracing::info!("TLS server shut down gracefully");
    Ok(())
}
