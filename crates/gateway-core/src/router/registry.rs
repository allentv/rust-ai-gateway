use std::collections::{HashMap, HashSet};

use parking_lot::RwLock;

use gateway_config::schema::ProviderConfig;

/// Errors produced by [`ProviderRegistry`] CRUD operations
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum RegistryError {
    /// A provider with this name is already active
    #[error("provider '{0}' already exists")]
    Duplicate(String),

    /// No active provider with this name
    #[error("provider '{0}' not found")]
    NotFound(String),

    /// A provider configuration field failed validation
    #[error("invalid provider config field '{field}': {reason}")]
    Invalid { field: String, reason: String },
}

/// Redacted provider summary safe for API responses — never contains secrets
#[derive(Debug, Clone)]
pub struct ProviderSummary {
    pub name: String,
    pub models: Vec<String>,
    pub base_url: String,
    pub has_api_key: bool,
}

#[derive(Default)]
struct RegistryState {
    /// Currently active providers (static-origin and dynamic alike)
    active: HashMap<String, ProviderConfig>,
    /// Tombstones: names removed at runtime. Applied on every router rebuild
    /// so that removing a static-origin provider survives config-derived
    /// reconstruction. Re-adding a name clears its tombstone.
    removed_static: HashSet<String>,
}

/// Thread-safe registry of dynamically managed providers.
///
/// Seeded from static configuration at startup; runtime CRUD (add/update/
/// remove) mutates the registry, then callers rebuild the router via
/// [`crate::router::Router::rebuild_with_dynamic`] using
/// [`ProviderRegistry::rebuild_args`]. Config-file reload re-seeds the
/// registry (config-file wins over runtime CRUD).
pub struct ProviderRegistry {
    state: RwLock<RegistryState>,
}

impl ProviderRegistry {
    /// Create a registry seeded with the static providers from configuration
    pub fn new(static_providers: &HashMap<String, ProviderConfig>) -> Self {
        Self {
            state: RwLock::new(RegistryState {
                active: static_providers.clone(),
                removed_static: HashSet::new(),
            }),
        }
    }

    /// Re-seed from static configuration, discarding all runtime state
    /// (dynamic adds/updates and tombstones). Called on config-file reload:
    /// file config wins over runtime CRUD (documented precedence).
    pub fn reseed(&self, static_providers: &HashMap<String, ProviderConfig>) {
        let mut state = self.state.write();
        state.active = static_providers.clone();
        state.removed_static.clear();
    }

    /// Add a new provider. Fails with [`RegistryError::Duplicate`] if the
    /// name collides with an active provider. Re-adding a tombstoned name is
    /// allowed and clears the tombstone.
    pub fn add(&self, name: &str, config: ProviderConfig) -> Result<(), RegistryError> {
        validate_name(name)?;
        let mut state = self.state.write();
        if state.active.contains_key(name) && !state.removed_static.contains(name) {
            return Err(RegistryError::Duplicate(name.to_string()));
        }
        validate_config(&config)?;
        state.active.insert(name.to_string(), config);
        state.removed_static.remove(name);
        Ok(())
    }

    /// Update an active provider's configuration. The provider must be
    /// active (tombstoned names count as not found).
    pub fn update(&self, name: &str, config: ProviderConfig) -> Result<(), RegistryError> {
        let mut state = self.state.write();
        if !state.active.contains_key(name) || state.removed_static.contains(name) {
            return Err(RegistryError::NotFound(name.to_string()));
        }
        validate_name(name)?;
        validate_config(&config)?;
        state.active.insert(name.to_string(), config);
        Ok(())
    }

    /// Remove an active provider. The name is tombstoned so router rebuilds
    /// keep excluding it even when it originates from static configuration.
    pub fn remove(&self, name: &str) -> Result<(), RegistryError> {
        let mut state = self.state.write();
        if !state.active.contains_key(name) || state.removed_static.contains(name) {
            return Err(RegistryError::NotFound(name.to_string()));
        }
        state.removed_static.insert(name.to_string());
        Ok(())
    }

    /// Snapshot of active providers, excluding tombstoned names
    pub fn snapshot(&self) -> HashMap<String, ProviderConfig> {
        let state = self.state.read();
        state
            .active
            .iter()
            .filter(|(name, _)| !state.removed_static.contains(*name))
            .map(|(name, config)| (name.clone(), config.clone()))
            .collect()
    }

    /// Get one active provider's configuration, if present and not tombstoned
    pub fn get(&self, name: &str) -> Option<ProviderConfig> {
        let state = self.state.read();
        if state.removed_static.contains(name) {
            return None;
        }
        state.active.get(name).cloned()
    }

    /// Current tombstone set (removed provider names)
    pub fn tombstones(&self) -> HashSet<String> {
        self.state.read().removed_static.clone()
    }

    /// Arguments for [`crate::router::Router::rebuild_with_dynamic`]:
    /// `(snapshot(), tombstones())`
    pub fn rebuild_args(&self) -> (HashMap<String, ProviderConfig>, HashSet<String>) {
        (self.snapshot(), self.tombstones())
    }

    /// Redacted summaries of all active providers, sorted by name.
    /// API keys are never included — only a boolean presence flag.
    pub fn list_summaries(&self) -> Vec<ProviderSummary> {
        let state = self.state.read();
        let mut summaries: Vec<ProviderSummary> = state
            .active
            .iter()
            .filter(|(name, _)| !state.removed_static.contains(*name))
            .map(|(name, config)| ProviderSummary {
                name: name.clone(),
                models: config.models.clone(),
                base_url: config.base_url.clone(),
                has_api_key: !config.api_key.is_empty(),
            })
            .collect();
        summaries.sort_by(|a, b| a.name.cmp(&b.name));
        summaries
    }
}

fn validate_name(name: &str) -> Result<(), RegistryError> {
    if name.is_empty() {
        return Err(RegistryError::Invalid {
            field: "name".to_string(),
            reason: "provider name must not be empty".to_string(),
        });
    }
    if name.contains('/') || name.contains('\\') {
        return Err(RegistryError::Invalid {
            field: "name".to_string(),
            reason: "provider name must not contain path separators".to_string(),
        });
    }
    Ok(())
}

fn validate_config(config: &ProviderConfig) -> Result<(), RegistryError> {
    if config.api_key.is_empty() {
        return Err(RegistryError::Invalid {
            field: "api_key".to_string(),
            reason: "api_key must not be empty".to_string(),
        });
    }
    if config.base_url.is_empty() {
        return Err(RegistryError::Invalid {
            field: "base_url".to_string(),
            reason: "base_url must not be empty".to_string(),
        });
    }
    if url::Url::parse(&config.base_url).is_err() {
        return Err(RegistryError::Invalid {
            field: "base_url".to_string(),
            reason: format!("base_url '{}' is not a valid URL", config.base_url),
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn provider_config(models: &[&str]) -> ProviderConfig {
        ProviderConfig {
            api_key: "test-key".to_string(),
            base_url: "https://api.example.com/v1".to_string(),
            models: models.iter().map(|s| s.to_string()).collect(),
            rate_limit: None,
            deployment: None,
            api_version: None,
            project: None,
            location: None,
            access_key: None,
            secret_key: None,
            region: None,
            connection_pool: None,
            tls: None,
        }
    }

    fn seeded(names: &[&str]) -> ProviderRegistry {
        let mut providers = HashMap::new();
        for name in names {
            providers.insert(name.to_string(), provider_config(&["model-a"]));
        }
        ProviderRegistry::new(&providers)
    }

    #[test]
    fn test_new_seeds_static_providers() {
        let registry = seeded(&["openai", "anthropic"]);
        assert!(registry.get("openai").is_some());
        assert!(registry.get("anthropic").is_some());
        assert!(registry.tombstones().is_empty());
        assert_eq!(registry.snapshot().len(), 2);
    }

    #[test]
    fn test_add_ok() {
        let registry = seeded(&["openai"]);
        registry
            .add("myproxy", provider_config(&["custom-model"]))
            .unwrap();
        let snapshot = registry.snapshot();
        assert_eq!(snapshot.len(), 2);
        assert_eq!(
            snapshot.get("myproxy").map(|c| c.models.clone()),
            Some(vec!["custom-model".to_string()])
        );
        assert!(registry.tombstones().is_empty());
    }

    #[test]
    fn test_add_duplicate_active_name() {
        let registry = seeded(&["openai"]);
        let err = registry
            .add("openai", provider_config(&["gpt-4o"]))
            .unwrap_err();
        assert!(matches!(&err, RegistryError::Duplicate(n) if n == "openai"));
        // Original config untouched
        assert_eq!(
            registry.get("openai").unwrap().models,
            vec!["model-a".to_string()]
        );
    }

    #[test]
    fn test_add_invalid_empty_name() {
        let registry = seeded(&["openai"]);
        let err = registry.add("", provider_config(&["m"])).unwrap_err();
        assert!(matches!(
            &err,
            RegistryError::Invalid { field, .. } if field == "name"
        ));
    }

    #[test]
    fn test_add_invalid_name_path_separator() {
        let registry = seeded(&["openai"]);
        for bad in ["evil/name", "evil\\name"] {
            let err = registry.add(bad, provider_config(&["m"])).unwrap_err();
            assert!(
                matches!(&err, RegistryError::Invalid { field, .. } if field == "name"),
                "expected name invalid for {bad:?}, got {err:?}"
            );
        }
    }

    #[test]
    fn test_add_invalid_empty_api_key() {
        let registry = seeded(&["openai"]);
        let mut config = provider_config(&["m"]);
        config.api_key = String::new();
        let err = registry.add("nokey", config).unwrap_err();
        assert!(matches!(
            &err,
            RegistryError::Invalid { field, .. } if field == "api_key"
        ));
        assert!(registry.get("nokey").is_none());
    }

    #[test]
    fn test_add_invalid_empty_base_url() {
        let registry = seeded(&["openai"]);
        let mut config = provider_config(&["m"]);
        config.base_url = String::new();
        let err = registry.add("nourl", config).unwrap_err();
        assert!(matches!(
            &err,
            RegistryError::Invalid { field, .. } if field == "base_url"
        ));
    }

    #[test]
    fn test_add_invalid_bad_base_url() {
        let registry = seeded(&["openai"]);
        let mut config = provider_config(&["m"]);
        config.base_url = "not a valid url".to_string();
        let err = registry.add("badurl", config).unwrap_err();
        assert!(matches!(
            &err,
            RegistryError::Invalid { field, .. } if field == "base_url"
        ));
    }

    #[test]
    fn test_update_ok() {
        let registry = seeded(&["openai"]);
        registry
            .update("openai", provider_config(&["gpt-4o-mini"]))
            .unwrap();
        assert_eq!(
            registry.get("openai").unwrap().models,
            vec!["gpt-4o-mini".to_string()]
        );
        assert_eq!(registry.snapshot().len(), 1);
    }

    #[test]
    fn test_update_not_found() {
        let registry = seeded(&["openai"]);
        let err = registry
            .update("missing", provider_config(&["m"]))
            .unwrap_err();
        assert!(matches!(&err, RegistryError::NotFound(n) if n == "missing"));
    }

    #[test]
    fn test_update_invalid_config() {
        let registry = seeded(&["openai"]);
        let mut config = provider_config(&["m"]);
        config.api_key = String::new();
        let err = registry.update("openai", config).unwrap_err();
        assert!(matches!(
            &err,
            RegistryError::Invalid { field, .. } if field == "api_key"
        ));
        // Original preserved
        assert_eq!(
            registry.get("openai").unwrap().api_key,
            "test-key".to_string()
        );
    }

    #[test]
    fn test_update_tombstoned_name_not_found() {
        let registry = seeded(&["openai"]);
        registry.remove("openai").unwrap();
        let err = registry
            .update("openai", provider_config(&["m"]))
            .unwrap_err();
        assert!(matches!(err, RegistryError::NotFound(_)));
    }

    #[test]
    fn test_remove_tombstones_and_snapshot_excludes() {
        let registry = seeded(&["openai", "anthropic"]);
        registry.remove("openai").unwrap();
        let tombstones = registry.tombstones();
        assert!(tombstones.contains("openai"));
        assert_eq!(tombstones.len(), 1);
        let snapshot = registry.snapshot();
        assert!(!snapshot.contains_key("openai"));
        assert!(snapshot.contains_key("anthropic"));
        assert!(registry.get("openai").is_none());
    }

    #[test]
    fn test_remove_not_found() {
        let registry = seeded(&["openai"]);
        let err = registry.remove("missing").unwrap_err();
        assert!(matches!(err, RegistryError::NotFound(_)));
        // Double-remove of a tombstoned name is also NotFound
        registry.remove("openai").unwrap();
        let err = registry.remove("openai").unwrap_err();
        assert!(matches!(err, RegistryError::NotFound(_)));
    }

    #[test]
    fn test_re_add_un_tombstones() {
        let registry = seeded(&["openai"]);
        registry.remove("openai").unwrap();
        assert!(registry.get("openai").is_none());
        registry
            .add("openai", provider_config(&["readded-model"]))
            .unwrap();
        assert!(registry.tombstones().is_empty());
        assert_eq!(
            registry.get("openai").unwrap().models,
            vec!["readded-model".to_string()]
        );
        assert_eq!(registry.snapshot().len(), 1);
    }

    #[test]
    fn test_rebuild_args_shape() {
        let registry = seeded(&["openai", "anthropic"]);
        registry.remove("anthropic").unwrap();
        registry
            .add("myproxy", provider_config(&["custom-model"]))
            .unwrap();
        let (dynamic, removed) = registry.rebuild_args();
        assert_eq!(dynamic.len(), 2);
        assert!(dynamic.contains_key("openai"));
        assert!(dynamic.contains_key("myproxy"));
        assert!(!dynamic.contains_key("anthropic"));
        assert_eq!(removed, HashSet::from(["anthropic".to_string()]));
    }

    #[test]
    fn test_list_summaries_redacts_secrets() {
        // Seed directly (bypasses add()'s validation) so one entry has no key
        let mut static_providers = HashMap::new();
        static_providers.insert("openai".to_string(), provider_config(&["model-a"]));
        static_providers.insert("anthropic".to_string(), provider_config(&["model-a"]));
        let mut no_key = provider_config(&["k-model"]);
        no_key.api_key = String::new();
        static_providers.insert("nokey".to_string(), no_key);
        let registry = ProviderRegistry::new(&static_providers);
        registry.remove("anthropic").unwrap();

        let summaries = registry.list_summaries();
        // Sorted by name; tombstoned anthropic excluded
        let names: Vec<&str> = summaries.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, vec!["nokey", "openai"]);
        let openai = &summaries[1];
        assert!(openai.has_api_key);
        assert_eq!(openai.base_url, "https://api.example.com/v1");
        assert_eq!(openai.models, vec!["model-a".to_string()]);
        assert!(!summaries[0].has_api_key);
        // Secret must never appear anywhere in the serialized summaries
        let dumped = format!("{summaries:?}");
        assert!(
            !dumped.contains("test-key"),
            "summary leaked api key: {dumped}"
        );
    }

    #[test]
    fn test_concurrent_adds() {
        let registry = std::sync::Arc::new(seeded(&["openai"]));
        let handles: Vec<_> = (0..4)
            .map(|i| {
                let registry = std::sync::Arc::clone(&registry);
                std::thread::spawn(move || {
                    registry
                        .add(&format!("proxy-{i}"), provider_config(&["m"]))
                        .unwrap();
                })
            })
            .collect();
        for handle in handles {
            handle.join().unwrap();
        }
        assert_eq!(registry.snapshot().len(), 5);
    }

    #[test]
    fn test_reseed_discards_runtime_state() {
        let mut statics = HashMap::new();
        statics.insert("openai".to_string(), provider_config(&["gpt-4"]));
        let registry = ProviderRegistry::new(&statics);

        // Runtime mutations: dynamic add + static-origin removal.
        registry.add("azure", provider_config(&["gpt-4o"])).unwrap();
        registry.remove("openai").unwrap();
        assert!(registry.tombstones().contains("openai"));

        // Config reload: new static set replaces everything.
        let mut reloaded = HashMap::new();
        reloaded.insert("anthropic".to_string(), provider_config(&["claude"]));
        registry.reseed(&reloaded);

        let snapshot = registry.snapshot();
        assert_eq!(snapshot.len(), 1);
        assert!(snapshot.contains_key("anthropic"));
        assert!(!snapshot.contains_key("openai"));
        assert!(!snapshot.contains_key("azure"));
        assert!(registry.tombstones().is_empty());

        // A previously tombstoned name is active again after re-seed.
        registry.add("openai", provider_config(&["gpt-4"])).unwrap();
        assert!(registry.snapshot().contains_key("openai"));
    }
}
