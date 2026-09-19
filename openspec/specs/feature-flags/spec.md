# Feature Flags

## Purpose
Provide configuration-driven feature flag management for on-premise enterprise deployments. Feature flags are defined in config files (YAML/TOML/Terraform), not toggled remotely, with per-team and per-user targeting and fast per-request evaluation.

---

## Design Principles

1. **Configuration-driven** - Feature flags are defined in config files, not toggled remotely
2. **On-premise first** - No external feature flag service (LaunchDarkly, Unleash, etc.)
3. **Terraform-managed** - Feature flags can be managed via Terraform provider

---

## Requirements

### Requirement: Feature flag management
- The gateway MUST support feature flags for controlling feature availability.
- Feature flags MUST be configurable via YAML/TOML or Terraform.
- Feature flags MUST NOT be remotely toggled (no external service).
- Feature flags MUST be evaluated per-request with minimal overhead.

```yaml
feature_flags:
  # Global flags (enabled/disabled via config)
  new_streaming_protocol:
    enabled: true
    description: "Use new streaming protocol"
    owner: "platform-team"
  
  # Per-team flags
  advanced_rate_limiting:
    enabled: true
    teams:
      - "engineering"
      - "platform-admins"
    description: "Enable advanced rate limiting per team"
  
  # Per-user flags
  beta_provider_support:
    enabled: false
    users:
      - "user@example.com"
    description: "Enable beta provider support"
```

#### Scenario: Feature flag enabled globally
- **WHEN** a feature flag is enabled in config
- **THEN** all users see the feature

#### Scenario: Feature flag disabled
- **WHEN** a feature flag is disabled in config
- **THEN** no users see the feature

#### Scenario: Feature flag per team
- **WHEN** a feature flag is enabled for specific teams
- **THEN** only users in those teams see the feature

#### Scenario: Feature flag per user
- **WHEN** a feature flag is enabled for specific users
- **THEN** only those users see the feature

#### Scenario: Config change requires restart
- **WHEN** a feature flag is changed in config
- **THEN** the gateway must be restarted or config reloaded to apply changes

### Requirement: Feature flag evaluation
- Feature flag evaluation MUST be O(1) per request.
- Feature flags MUST be cached in memory with configurable TTL.
- Feature flag changes MUST propagate within 5 seconds.
- Feature flag evaluation MUST not block request processing.

```rust
pub struct FeatureFlagEvaluator {
    flags: Arc<RwLock<HashMap<String, FeatureFlag>>>,
    cache: Arc<DashMap<String, FlagResult>>,
    cache_ttl: Duration,
}

impl FeatureFlagEvaluator {
    pub async fn evaluate(&self, flag_name: &str, context: &RequestContext) -> FlagResult;
    pub async fn update_flags(&self, flags: HashMap<String, FeatureFlag>);
    pub async fn get_flags(&self) -> HashMap<String, FeatureFlag>;
}
```

#### Scenario: Fast evaluation
- **WHEN** a feature flag is evaluated
- **THEN** the evaluation completes in < 1ms

#### Scenario: Cache hit
- **WHEN** a feature flag is evaluated and cached
- **THEN** the cached result is returned

#### Scenario: Cache miss
- **WHEN** a feature flag is evaluated and not cached
- **THEN** the flag is evaluated and cached

### Requirement: Feature flag API
- The gateway MUST expose REST API endpoints for feature flag management:
  - `GET /v1/feature-flags` - List all feature flags
  - `GET /v1/feature-flags/{name}` - Get a feature flag
  - `POST /v1/feature-flags` - Create a feature flag
  - `PUT /v1/feature-flags/{name}` - Update a feature flag
  - `DELETE /v1/feature-flags/{name}` - Delete a feature flag
- Feature flag API MUST be protected by RBAC (admin role required).
- Feature flag API MUST be optional (enterprises may prefer config-only management).

#### Scenario: List feature flags
- **WHEN** an admin calls GET /v1/feature-flags
- **THEN** the gateway returns all feature flags

#### Scenario: Create feature flag
- **WHEN** an admin calls POST /v1/feature-flags
- **THEN** the gateway creates the feature flag

#### Scenario: Update feature flag
- **WHEN** an admin calls PUT /v1/feature-flags/{name}
- **THEN** the gateway updates the feature flag

#### Scenario: Delete feature flag
- **WHEN** an admin calls DELETE /v1/feature-flags/{name}
- **THEN** the gateway deletes the feature flag

### Requirement: Feature flag events
- The gateway MUST emit events when feature flags are evaluated.
- Events MUST include: flag name, user/team, result (enabled/disabled), and context.
- Events MUST be delivered to the internal event bus for plugins.
- Events MUST be deliverable to external consumers via webhook/SSE.

```rust
pub struct FeatureFlagEvent {
    pub flag_name: String,
    pub user_id: Option<String>,
    pub team: Option<String>,
    pub result: bool,
    pub context: HashMap<String, String>,
    pub timestamp: DateTime<Utc>,
}
```

#### Scenario: Feature flag event emitted
- **WHEN** a feature flag is evaluated
- **THEN** a FeatureFlagEvent is emitted

#### Scenario: Feature flag event delivered to plugins
- **WHEN** a feature flag event is emitted
- **THEN** all subscribed plugins receive the event

### Requirement: Feature flag UI
- The web UI MUST provide a feature flag management interface.
- The UI MUST show: flag name, enabled status, rollout percentage, teams/users.
- The UI MUST allow creating, editing, and deleting feature flags.
- The UI MUST show usage statistics per feature flag.

#### Scenario: Feature flag UI
- **WHEN** an admin accesses the feature flag UI
- **THEN** the UI shows all feature flags with usage statistics

#### Scenario: Create feature flag via UI
- **WHEN** an admin creates a feature flag via UI
- **THEN** the UI creates the flag and shows it in the list

#### Scenario: Edit feature flag via UI
- **WHEN** an admin edits a feature flag via UI
- **THEN** the UI updates the flag and shows changes

---

## Example: Feature Flag Configuration

```yaml
feature_flags:
  # New streaming protocol
  new_streaming_protocol:
    enabled: true
    rollout: 100
    description: "Use new streaming protocol for better performance"
    owner: "platform-team"
    created_at: "2024-01-15"
  
  # Advanced rate limiting
  advanced_rate_limiting:
    enabled: true
    rollout: 50
    description: "Enable advanced rate limiting per team"
    owner: "engineering-team"
    created_at: "2024-02-01"
    teams:
      - "engineering"
      - "platform-admins"
  
  # Beta provider support
  beta_provider_support:
    enabled: false
    rollout: 0
    description: "Enable beta provider support"
    owner: "data-science-team"
    created_at: "2024-03-01"
    users:
      - "user1@example.com"
      - "user2@example.com"
```

---

## Integration with Plugin System

Feature flags can be used by plugins to control behavior:

```rust
#[async_trait]
impl Plugin for CustomPlugin {
    fn subscribed_events(&self) -> Vec<EventType> {
        vec![EventType::RequestReceived]
    }
    
    async fn handle_event(&self, event: &GatewayEvent) -> Result<(), PluginError> {
        if let GatewayEvent::RequestReceived { request_id, context } = event {
            // Check if new streaming protocol is enabled
            if self.feature_flags.evaluate("new_streaming_protocol", context).await {
                // Use new protocol
            } else {
                // Use old protocol
            }
        }
        Ok(())
    }
}
```

---

## Existing Patterns

| Project | Pattern | Notes |
|---------|---------|-------|
| **LaunchDarkly** | Feature flags + experimentation | Full-featured, SaaS |
| **Unleash** | Open-source feature flags | Self-hosted, REST API |
| **PostHog** | Feature flags + analytics | Open-source, product analytics |
| **Flagsmith** | Feature flags + remote config | Open-source, API-first |