use axum::Json;
use axum::extract::{Extension, Query};
use std::sync::Arc;

use crate::AppState;

#[derive(serde::Deserialize, Default)]
pub struct UsageStatsQuery {
    /// Period filter: "day", "week", "month", or empty for all time.
    pub period: Option<String>,
    /// Optional model name filter (prefix match).
    pub model: Option<String>,
}

/// GET /v1/usage/stats — return aggregated usage telemetry.
///
/// Query params:
///   - `period`: day | week | month | (empty = all time)
///   - `model`: filter by model name prefix
pub async fn usage_stats(
    Extension(state): Extension<Arc<AppState>>,
    Query(query): Query<UsageStatsQuery>,
) -> Json<serde_json::Value> {
    let mut stats = state.usage_telemetry.stats().await;

    // Period filtering: trim daily vec to matching date range
    if let Some(period) = &query.period {
        let now = chrono::Utc::now().date_naive();
        let cutoff = match period.as_str() {
            "day" => now - chrono::Duration::days(1),
            "week" => now - chrono::Duration::days(7),
            "month" => now - chrono::Duration::days(30),
            _ => {
                return Json(serde_json::json!({
                    "error": format!("Invalid period '{}'. Valid: day, week, month", period)
                }));
            }
        };
        stats.daily.retain(|d| {
            chrono::NaiveDate::parse_from_str(&d.date, "%Y-%m-%d")
                .map(|d| d >= cutoff)
                .unwrap_or(false)
        });

        // Recompute totals from filtered daily data
        stats.total_requests = stats.daily.iter().map(|d| d.total_requests).sum();
        stats.total_tokens = stats.daily.iter().map(|d| d.total_tokens).sum();
        stats.total_cost = stats.daily.iter().map(|d| d.total_tokens).sum(); // placeholder: same as tokens until cost tracking wired

        // Recompute by_model from filtered daily data
        let mut by_model = std::collections::HashMap::new();
        for day in &stats.daily {
            for (model, usage) in &day.providers {
                let entry =
                    by_model
                        .entry(model.clone())
                        .or_insert_with(|| gateway_core::usage_telemetry::ModelUsage {
                            requests: 0,
                            tokens: 0,
                            cost: 0,
                        });
                entry.requests += usage.request_count;
                entry.tokens += usage.total_tokens;
            }
        }
        stats.by_model = by_model;
    }

    // Model filter: keep only matching models in by_model
    if let Some(model_filter) = &query.model {
        let filter = model_filter.to_lowercase();
        stats
            .by_model
            .retain(|name, _| name.to_lowercase().contains(&filter));
    }

    Json(serde_json::to_value(stats).expect("UsageStats is serializable"))
}
