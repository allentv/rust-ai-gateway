use std::sync::Arc;

use gateway_core::middleware::{AuthValidator, ChatCache, CostMeter, ProviderRateLimiter};
use gateway_core::router::Router;

pub mod handlers;
pub mod middleware;

/// Shared application state for the gateway API
pub struct AppState {
    /// The request router that dispatches to providers
    pub router: Arc<Router>,
    /// Per-provider rate limiter
    pub rate_limiter: Arc<ProviderRateLimiter>,
    /// Response cache
    pub cache: Arc<ChatCache>,
    /// API key auth validator
    pub auth: Arc<AuthValidator>,
    /// Cost / token usage meter
    pub cost_meter: Arc<CostMeter>,
    /// Provider readiness targets: (name, base_url, api_key)
    pub readiness_targets: Vec<(String, String, String)>,
}
