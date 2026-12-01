//! Kani proof harnesses: exhaustive checks over input spaces, not samples.
//!
//! Compiled only under `cfg(kani)` (set by `cargo kani`), so normal builds and
//! `cargo test` never see this file. Run from `crates/gateway-core`:
//!
//! ```text
//! cargo kani                 # all harnesses
//! cargo kani --harness <name>  # one harness
//! ```
//!
//! Every harness also gets Kani's default checks: no panics, no arithmetic
//! overflow, no undefined behavior on any reachable input.

use crate::pricing::{estimate_cost_micros, model_price, provider_pricing};
use crate::rbac::{Role, can_manage_key};
use crate::types::TokenUsage;

/// A model string covering every price-relevant behavior class: one entry
/// per row of the openai/anthropic/google tables (driven from the tables
/// themselves, so new models are covered automatically), plus
/// default-price representatives for names no table lists.
fn any_model() -> String {
    let tables = [
        provider_pricing("openai"),
        provider_pricing("anthropic"),
        provider_pricing("google"),
    ];
    let table_idx = kani::any::<u8>() as usize % (tables.len() + 1);
    if table_idx < tables.len() {
        let table = tables[table_idx];
        table[kani::any::<u8>() as usize % table.len()]
            .0
            .to_string()
    } else if kani::any::<bool>() {
        String::new()
    } else {
        "mystery-model".to_string()
    }
}

/// Mirrors the provider-order lookup in [`estimate_cost_micros`] to classify
/// a model name as table-known or default-priced.
fn is_known(model: &str) -> bool {
    model_price("openai", model)
        .or_else(|| model_price("anthropic", model))
        .or_else(|| model_price("google", model))
        .is_some()
}

/// Documented contract on [`estimate_cost_micros`]: "A known model with any
/// tokens always estimates to at least 1 micro (never 0)".
///
/// All three `TokenUsage` fields are nondeterministic because the struct is
/// deserialized from provider JSON — e.g. the Vertex mapping defaults a
/// missing `total_token_count` to 0 while keeping prompt/completion counts.
#[kani::proof]
#[kani::unwind(128)]
fn known_model_with_tokens_never_costs_zero() {
    let model = any_model();
    let usage = TokenUsage {
        prompt_tokens: kani::any(),
        completion_tokens: kani::any(),
        total_tokens: kani::any(),
    };
    if is_known(&model) && (usage.prompt_tokens > 0 || usage.completion_tokens > 0) {
        let cost = estimate_cost_micros(&model, &usage);
        assert!(cost >= 1, "model={model} usage={usage:?} cost={cost}");
    }
}

fn any_role() -> Role {
    match kani::any::<u8>() % 4 {
        0 => Role::Admin,
        1 => Role::TeamLead,
        2 => Role::Member,
        _ => Role::Viewer,
    }
}

/// Team presence × equality is what the contract turns on; two concrete
/// names plus empty and absent cover every distinguishable combination.
///
/// Returns `&'static str`, not `String`: branch-merged heap `String`s lose
/// their length bound in CBMC and turn the downstream `str` comparison into a
/// `memcmp` with symbolic size, which never terminates without an unwind cap.
fn any_team() -> Option<&'static str> {
    match kani::any::<u8>() % 4 {
        0 => None,
        1 => Some(""),
        2 => Some("alpha"),
        _ => Some("beta"),
    }
}

/// `can_manage_key` contract from its doc comment, exhaustively over roles
/// and team-presence/equality combinations:
/// - Admin manages any key; Member/Viewer never manage;
/// - TeamLead manages a key only in the lead's own team;
/// - a key with no team is admin-only; anything else fails closed.
#[kani::proof]
#[kani::unwind(128)]
fn team_key_management_contract() {
    let role = any_role();
    let requester_team = any_team();
    let key_team = any_team();
    let allowed = can_manage_key(&role, requester_team, key_team);

    match role {
        Role::Admin => assert!(allowed, "admins manage any key"),
        Role::Member | Role::Viewer => assert!(!allowed, "{role:?} never manages keys"),
        Role::TeamLead => match (requester_team, key_team) {
            (Some(lead), Some(key)) => {
                assert_eq!(allowed, lead == key, "lead={lead:?} key={key:?}")
            }
            (Some(_), None) => assert!(!allowed, "key with no team is admin-only"),
            (None, _) => assert!(!allowed, "lead with no team fails closed"),
        },
    }
}
