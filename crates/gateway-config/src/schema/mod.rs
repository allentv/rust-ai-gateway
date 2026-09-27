mod auth;
mod core;
mod events;
mod governance;
mod mcp;
mod observability;

pub use auth::*;
pub use core::*;
pub use events::*;
pub use governance::*;
pub use mcp::*;
pub use observability::*;

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Top-level gateway configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GatewayConfig {
    pub server: ServerConfig,
    pub providers: HashMap<String, ProviderConfig>,
    pub routing: RoutingConfig,
    #[serde(default)]
    pub cache: CacheConfig,
    #[serde(default)]
    pub telemetry: TelemetryConfig,
    #[serde(default)]
    pub metering: MeteringConfig,
    #[serde(default)]
    pub auth: AuthConfig,
    #[serde(default)]
    pub storage: StorageConfig,
    #[serde(default)]
    pub usage_telemetry: UsageTelemetryConfig,
    #[serde(default)]
    pub events: EventConfig,
    #[serde(default)]
    pub mcp: McpConfig,
    #[serde(default)]
    pub governance: Option<GovernanceConfig>,
}

pub(crate) fn default_true() -> bool {
    true
}
