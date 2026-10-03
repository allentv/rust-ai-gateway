//! Group-based access control (GBAC) decisions.
//!
//! Semantics (config order is authoritative):
//! - Scan `group_permissions` in order; only entries whose `group` is one of
//!   the user's groups contribute.
//! - A matched group with permission entries covering (provider, model) —
//!   provider `"*"` or exact, models containing `"*"` or the exact model —
//!   allows (first covering match wins).
//! - A matched group that HAS permission entries but none cover (provider,
//!   model) restricts: if no later group covers, the decision is
//!   [`GbacDecision::Denied`] naming that group.
//! - A matched group with an empty permission list contributes nothing.
//! - User groups absent from `group_permissions` contribute nothing; when no
//!   entry matched at all the request is allowed (no restriction).
//! - Wildcards and names are compared case-sensitively.

use gateway_config::schema::SsoGroupPermission;

/// GBAC decision for a (provider, model) request.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum GbacDecision {
    /// Requested provider/model is allowed.
    Allowed,
    /// Requested provider/model is denied by the named group's permissions.
    Denied {
        /// Requested provider.
        provider: String,
        /// Requested model.
        model: String,
        /// First user group (config order) whose entries restricted the request.
        group: String,
    },
}

fn covers(permission: &gateway_config::schema::SsoResourcePermission, provider: &str, model: &str) -> bool {
    let provider_ok = permission.provider == "*" || permission.provider == provider;
    let model_ok = permission.models.iter().any(|m| m == "*" || m == model);
    provider_ok && model_ok
}

/// Evaluate GBAC for a user's groups against configured group permissions.
pub(crate) fn gbac_check(
    group_permissions: &[SsoGroupPermission],
    identity_groups: &[String],
    provider: &str,
    model: &str,
) -> GbacDecision {
    let mut restricting_group: Option<String> = None;
    for entry in group_permissions {
        if !identity_groups.iter().any(|g| g == &entry.group) {
            continue;
        }
        if entry.permissions.is_empty() {
            // Matched group with no entries contributes nothing; scan continues.
            continue;
        }
        if entry.permissions.iter().any(|p| covers(p, provider, model)) {
            return GbacDecision::Allowed;
        }
        if restricting_group.is_none() {
            restricting_group = Some(entry.group.clone());
        }
    }
    match restricting_group {
        Some(group) => GbacDecision::Denied {
            provider: provider.to_string(),
            model: model.to_string(),
            group,
        },
        None => GbacDecision::Allowed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gateway_config::schema::SsoResourcePermission;

    fn entry(group: &str, permissions: Vec<(&str, Vec<&str>)>) -> SsoGroupPermission {
        SsoGroupPermission {
            group: group.to_string(),
            permissions: permissions
                .into_iter()
                .map(|(provider, models)| SsoResourcePermission {
                    provider: provider.to_string(),
                    models: models.into_iter().map(str::to_string).collect(),
                })
                .collect(),
        }
    }

    fn groups(names: &[&str]) -> Vec<String> {
        names.iter().map(|n| n.to_string()).collect()
    }

    #[test]
    fn spec_engineering_allows_openai_models() {
        let config = vec![entry(
            "Engineering",
            vec![
                ("openai", vec!["gpt-4", "gpt-3.5-turbo"]),
                ("anthropic", vec!["claude-3-opus"]),
            ],
        )];
        let user = groups(&["Engineering"]);
        assert_eq!(
            gbac_check(&config, &user, "openai", "gpt-4"),
            GbacDecision::Allowed
        );
        assert_eq!(
            gbac_check(&config, &user, "anthropic", "claude-3-opus"),
            GbacDecision::Allowed
        );
        assert_eq!(
            gbac_check(&config, &user, "openai", "o1-mini"),
            GbacDecision::Denied {
                provider: "openai".to_string(),
                model: "o1-mini".to_string(),
                group: "Engineering".to_string(),
            }
        );
    }

    #[test]
    fn spec_data_science_denied_gpt_3_5() {
        let config = vec![entry("Data-Science", vec![("openai", vec!["gpt-4"])])];
        let user = groups(&["Data-Science"]);
        assert_eq!(
            gbac_check(&config, &user, "openai", "gpt-4"),
            GbacDecision::Allowed
        );
        assert_eq!(
            gbac_check(&config, &user, "openai", "gpt-3.5-turbo"),
            GbacDecision::Denied {
                provider: "openai".to_string(),
                model: "gpt-3.5-turbo".to_string(),
                group: "Data-Science".to_string(),
            }
        );
    }

    #[test]
    fn spec_platform_admins_wildcard_allows_everything() {
        let config = vec![entry("Platform-Admins", vec![("*", vec!["*"])])];
        let user = groups(&["Platform-Admins"]);
        assert_eq!(
            gbac_check(&config, &user, "openai", "gpt-4"),
            GbacDecision::Allowed
        );
        assert_eq!(
            gbac_check(&config, &user, "anthropic", "claude-3-opus"),
            GbacDecision::Allowed
        );
    }

    #[test]
    fn wildcard_provider_with_exact_models() {
        let config = vec![entry("AllModelsOneProvider", vec![("*", vec!["gpt-4"])])];
        let user = groups(&["AllModelsOneProvider"]);
        assert_eq!(
            gbac_check(&config, &user, "openai", "gpt-4"),
            GbacDecision::Allowed
        );
        assert_eq!(
            gbac_check(&config, &user, "anthropic", "gpt-4"),
            GbacDecision::Allowed
        );
        assert!(matches!(
            gbac_check(&config, &user, "openai", "gpt-3.5-turbo"),
            GbacDecision::Denied { .. }
        ));
    }

    #[test]
    fn exact_provider_with_wildcard_models() {
        let config = vec![entry("OpenAIAny", vec![("openai", vec!["*"])])];
        let user = groups(&["OpenAIAny"]);
        assert_eq!(
            gbac_check(&config, &user, "openai", "anything"),
            GbacDecision::Allowed
        );
        assert!(matches!(
            gbac_check(&config, &user, "anthropic", "anything"),
            GbacDecision::Denied { .. }
        ));
    }

    #[test]
    fn no_restriction_when_user_groups_absent_from_config() {
        let config = vec![entry("Engineering", vec![("openai", vec!["gpt-4"])])];
        let user = groups(&["Nobody", "Unmapped"]);
        assert_eq!(
            gbac_check(&config, &user, "openai", "gpt-4"),
            GbacDecision::Allowed
        );
    }

    #[test]
    fn no_restriction_when_permissions_list_empty() {
        let config = vec![entry("Engineering", vec![])];
        let user = groups(&["Engineering"]);
        assert_eq!(
            gbac_check(&config, &user, "openai", "gpt-4"),
            GbacDecision::Allowed
        );
    }

    #[test]
    fn empty_permissions_group_contributes_nothing_later_group_covers() {
        let config = vec![
            entry("Engineering", vec![]), // no entries → contributes nothing
            entry("Data-Science", vec![("openai", vec!["gpt-4"])]),
        ];
        let user = groups(&["Engineering", "Data-Science"]);
        assert_eq!(
            gbac_check(&config, &user, "openai", "gpt-4"),
            GbacDecision::Allowed
        );
    }

    #[test]
    fn restricting_group_named_when_nothing_covers() {
        let config = vec![
            entry("Engineering", vec![]), // contributes nothing
            entry("Data-Science", vec![("openai", vec!["gpt-4"])]),
        ];
        let user = groups(&["Engineering", "Data-Science"]);
        assert_eq!(
            gbac_check(&config, &user, "openai", "gpt-3.5-turbo"),
            GbacDecision::Denied {
                provider: "openai".to_string(),
                model: "gpt-3.5-turbo".to_string(),
                group: "Data-Science".to_string(),
            }
        );
    }

    #[test]
    fn later_covering_group_wins_over_earlier_restricting_group() {
        // First matching group restricts, but a later matching group covers:
        // the first COVERING match wins (scan does not short-circuit deny).
        let config = vec![
            entry("Data-Science", vec![("openai", vec!["gpt-4"])]),
            entry(
                "Engineering",
                vec![("openai", vec!["gpt-4", "gpt-3.5-turbo"])],
            ),
        ];
        let user = groups(&["Data-Science", "Engineering"]);
        assert_eq!(
            gbac_check(&config, &user, "openai", "gpt-3.5-turbo"),
            GbacDecision::Allowed
        );
    }

    #[test]
    fn first_restricting_group_named_in_config_order() {
        let config = vec![
            entry("GroupB", vec![("anthropic", vec!["claude-3-opus"])]),
            entry("GroupA", vec![("openai", vec!["gpt-4"])]),
        ];
        let user = groups(&["GroupA", "GroupB"]);
        // No covering entry; first restricting group in CONFIG order is named.
        assert_eq!(
            gbac_check(&config, &user, "google", "gemini-pro"),
            GbacDecision::Denied {
                provider: "google".to_string(),
                model: "gemini-pro".to_string(),
                group: "GroupB".to_string(),
            }
        );
    }

    #[test]
    fn wildcards_and_names_are_case_sensitive() {
        let config = vec![entry("Engineering", vec![("OpenAI", vec!["GPT-4"])])];
        let user = groups(&["Engineering"]);
        // Exact-case match allows.
        assert_eq!(
            gbac_check(&config, &user, "OpenAI", "GPT-4"),
            GbacDecision::Allowed
        );
        // Different case does not match the wildcard-or-exact rules.
        assert!(matches!(
            gbac_check(&config, &user, "openai", "gpt-4"),
            GbacDecision::Denied { .. }
        ));
        // "*" is the only wildcard.
        let star_config = vec![entry("Engineering", vec![("*", vec!["*"])])];
        assert_eq!(
            gbac_check(&star_config, &user, "openai", "gpt-4"),
            GbacDecision::Allowed
        );
    }

    #[test]
    fn user_groups_with_no_permission_entries_contribute_nothing() {
        let config = vec![entry("OtherGroup", vec![("openai", vec!["gpt-4"])])];
        let user = groups(&["Engineering", "Platform"]); // neither in config
        assert_eq!(
            gbac_check(&config, &user, "anthropic", "claude-3-opus"),
            GbacDecision::Allowed
        );
    }
}
