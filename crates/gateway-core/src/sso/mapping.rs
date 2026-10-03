//! SSO group-to-team mapping and attribute extraction.
//!
//! Attribute extraction reads claim/attribute names from
//! [`SsoAttributeMapping`]; absent claims are never invented (fields stay
//! `None`, custom claims are skipped).

use super::SsoIdentity;
use gateway_config::schema::{SsoAttributeMapping, SsoGroupMapping};
use std::collections::HashMap;

/// Group-mapping result for one SSO identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MappedIdentity {
    /// Gateway teams the user belongs to (every mapped team of every matched
    /// group, deduplicated, config order).
    pub teams: Vec<String>,
    /// Role from the highest-ranked matched group, or the configured
    /// `default_role` when no group matched.
    pub role: String,
    /// Custom attributes carried from the identity's extra claims.
    pub attributes: HashMap<String, String>,
}

/// Claim lookup abstraction over OIDC JSON claims and SAML attributes.
pub(crate) trait ClaimSource {
    /// First value of a single-valued claim, when present and scalar.
    fn single(&self, name: &str) -> Option<String>;
    /// All values of a multi-valued claim (e.g. groups).
    fn multi(&self, name: &str) -> Vec<String>;
}

/// JSON-object claim source (OIDC token payload).
pub(crate) struct JsonClaims<'a>(pub &'a serde_json::Value);

fn scalar_to_string(value: &serde_json::Value) -> Option<String> {
    match value {
        serde_json::Value::String(s) => Some(s.clone()),
        serde_json::Value::Number(n) => Some(n.to_string()),
        serde_json::Value::Bool(b) => Some(b.to_string()),
        _ => None,
    }
}

impl ClaimSource for JsonClaims<'_> {
    fn single(&self, name: &str) -> Option<String> {
        scalar_to_string(self.0.get(name)?)
    }

    fn multi(&self, name: &str) -> Vec<String> {
        match self.0.get(name) {
            Some(serde_json::Value::Array(items)) => items.iter().filter_map(scalar_to_string).collect(),
            Some(value) => scalar_to_string(value).into_iter().collect(),
            None => Vec::new(),
        }
    }
}

/// Build an [`SsoIdentity`] from a subject and a claim source, applying the
/// configured attribute mapping. Absent claims yield `None`/empty values.
pub(crate) fn build_identity(sub: String, source: &dyn ClaimSource, mapping: &SsoAttributeMapping) -> SsoIdentity {
    let mut extra = HashMap::new();
    for custom in &mapping.custom {
        if let Some(value) = source.single(&custom.sso_claim) {
            extra.insert(custom.gateway_attribute.clone(), value);
        }
    }
    SsoIdentity {
        sub,
        email: source.single(&mapping.email),
        name: source.single(&mapping.name),
        groups: source.multi(&mapping.groups),
        department: source.single(&mapping.department),
        job_title: source.single(&mapping.job_title),
        extra,
    }
}

/// Role precedence: admin > team-lead > member > viewer; unknown roles rank
/// lowest but are still assigned when they come from a matched mapping.
pub(crate) fn role_rank(role: &str) -> i32 {
    match role {
        "admin" => 3,
        "team-lead" => 2,
        "member" => 1,
        "viewer" => 0,
        _ => -1,
    }
}

/// Apply group mapping to an identity.
///
/// Every mapping whose `sso_group` matches one of the identity's groups
/// contributes its `gateway_team` (deduplicated, config order). The role of
/// the highest-ranked matched group wins (strictly higher rank replaces; ties
/// keep the first in config order). No matched group → `default_role` and no
/// teams.
pub(crate) fn apply_group_mapping(
    group_mapping: &[SsoGroupMapping],
    default_role: &str,
    identity: &SsoIdentity,
) -> MappedIdentity {
    let mut teams: Vec<String> = Vec::new();
    let mut best: Option<(i32, String)> = None;
    for mapping in group_mapping {
        if !identity.groups.iter().any(|g| g == &mapping.sso_group) {
            continue;
        }
        if !teams.contains(&mapping.gateway_team) {
            teams.push(mapping.gateway_team.clone());
        }
        let rank = role_rank(&mapping.role);
        if best.as_ref().is_none_or(|(best_rank, _)| rank > *best_rank) {
            best = Some((rank, mapping.role.clone()));
        }
    }
    let role = best
        .map(|(_, role)| role)
        .unwrap_or_else(|| default_role.to_string());
    MappedIdentity {
        teams,
        role,
        attributes: identity.extra.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mapping_entry(sso_group: &str, gateway_team: &str, role: &str) -> SsoGroupMapping {
        SsoGroupMapping {
            sso_group: sso_group.to_string(),
            gateway_team: gateway_team.to_string(),
            role: role.to_string(),
        }
    }

    fn identity(groups: &[&str]) -> SsoIdentity {
        SsoIdentity {
            sub: "user-1".to_string(),
            email: None,
            name: None,
            groups: groups.iter().map(|g| g.to_string()).collect(),
            department: None,
            job_title: None,
            extra: HashMap::new(),
        }
    }

    #[test]
    fn multi_group_user_gets_all_teams_and_highest_role() {
        let config = vec![
            mapping_entry("Engineering", "engineering", "team-lead"),
            mapping_entry("Data-Science", "data-science", "member"),
        ];
        let mapped = apply_group_mapping(
            &config,
            "viewer",
            &identity(&["Engineering", "Data-Science"]),
        );
        assert_eq!(mapped.teams, vec!["engineering", "data-science"]);
        assert_eq!(mapped.role, "team-lead");
    }

    #[test]
    fn unmapped_user_gets_default_role_and_no_teams() {
        let config = vec![mapping_entry("Engineering", "engineering", "team-lead")];
        let mapped = apply_group_mapping(&config, "viewer", &identity(&["Nobody"]));
        assert!(mapped.teams.is_empty());
        assert_eq!(mapped.role, "viewer");
    }

    #[test]
    fn role_precedence_admin_over_team_lead_over_member_over_viewer() {
        let config = vec![
            mapping_entry("Viewers", "t", "viewer"),
            mapping_entry("Members", "t", "member"),
            mapping_entry("Leads", "t", "team-lead"),
            mapping_entry("Admins", "t", "admin"),
        ];
        let all = identity(&["Viewers", "Members", "Leads", "Admins"]);
        assert_eq!(apply_group_mapping(&config, "viewer", &all).role, "admin");

        let no_admin = identity(&["Viewers", "Members", "Leads"]);
        assert_eq!(
            apply_group_mapping(&config, "viewer", &no_admin).role,
            "team-lead"
        );

        let only_member = identity(&["Viewers", "Members"]);
        assert_eq!(
            apply_group_mapping(&config, "viewer", &only_member).role,
            "member"
        );
    }

    #[test]
    fn role_precedence_independent_of_config_order() {
        // Highest rank wins even when a lower-ranked group appears first.
        let config = vec![
            mapping_entry("Members", "t", "member"),
            mapping_entry("Admins", "t", "admin"),
        ];
        let mapped = apply_group_mapping(&config, "viewer", &identity(&["Members", "Admins"]));
        assert_eq!(mapped.role, "admin");
    }

    #[test]
    fn unknown_role_ranks_lowest_but_is_still_assigned() {
        let config = vec![
            mapping_entry("Custom", "custom-team", "superuser"),
            mapping_entry("Viewers", "viewer-team", "viewer"),
        ];
        let mapped = apply_group_mapping(&config, "viewer", &identity(&["Custom", "Viewers"]));
        assert_eq!(mapped.role, "viewer");
        assert_eq!(mapped.teams, vec!["custom-team", "viewer-team"]);

        let only_custom = apply_group_mapping(&config, "viewer", &identity(&["Custom"]));
        assert_eq!(only_custom.role, "superuser");
    }

    #[test]
    fn duplicate_teams_are_deduplicated() {
        let config = vec![
            mapping_entry("A", "shared-team", "member"),
            mapping_entry("B", "shared-team", "viewer"),
        ];
        let mapped = apply_group_mapping(&config, "viewer", &identity(&["A", "B"]));
        assert_eq!(mapped.teams, vec!["shared-team"]);
        assert_eq!(mapped.role, "member");
    }

    #[test]
    fn ties_keep_first_mapping_in_config_order() {
        let config = vec![
            mapping_entry("A", "team-a", "member"),
            mapping_entry("B", "team-b", "member"),
        ];
        let mapped = apply_group_mapping(&config, "viewer", &identity(&["A", "B"]));
        assert_eq!(mapped.role, "member");
        assert_eq!(mapped.teams, vec!["team-a", "team-b"]);
    }

    #[test]
    fn attribute_extraction_reads_all_mapped_claims() {
        let mapping = SsoAttributeMapping {
            user_id: "sub".to_string(),
            email: "email".to_string(),
            name: "name".to_string(),
            groups: "groups".to_string(),
            department: "department".to_string(),
            job_title: "job_title".to_string(),
            custom: vec![gateway_config::schema::SsoCustomAttribute {
                sso_claim: "custom:team".to_string(),
                gateway_attribute: "team_id".to_string(),
            }],
        };
        let claims = serde_json::json!({
            "sub": "user-1",
            "email": "user@example.com",
            "name": "User One",
            "groups": ["Engineering", "Platform-Admins"],
            "department": "R&D",
            "job_title": "Engineer",
            "custom:team": "team-42",
        });
        let built = build_identity("user-1".to_string(), &JsonClaims(&claims), &mapping);
        assert_eq!(built.email.as_deref(), Some("user@example.com"));
        assert_eq!(built.name.as_deref(), Some("User One"));
        assert_eq!(built.groups, vec!["Engineering", "Platform-Admins"]);
        assert_eq!(built.department.as_deref(), Some("R&D"));
        assert_eq!(built.job_title.as_deref(), Some("Engineer"));
        assert_eq!(
            built.extra.get("team_id").map(String::as_str),
            Some("team-42")
        );
    }

    #[test]
    fn absent_claims_are_never_invented() {
        let mapping = SsoAttributeMapping {
            custom: vec![gateway_config::schema::SsoCustomAttribute {
                sso_claim: "custom:team".to_string(),
                gateway_attribute: "team_id".to_string(),
            }],
            ..Default::default()
        };
        let claims = serde_json::json!({ "sub": "user-1" });
        let built = build_identity("user-1".to_string(), &JsonClaims(&claims), &mapping);
        assert!(built.email.is_none());
        assert!(built.name.is_none());
        assert!(built.groups.is_empty());
        assert!(built.department.is_none());
        assert!(built.job_title.is_none());
        assert!(built.extra.is_empty());
    }

    #[test]
    fn custom_claim_mapping_uses_claim_names_verbatim() {
        let mapping = SsoAttributeMapping {
            custom: vec![gateway_config::schema::SsoCustomAttribute {
                sso_claim: "https://idp.example.com/claims/tenant".to_string(),
                gateway_attribute: "tenant".to_string(),
            }],
            ..Default::default()
        };
        let claims = serde_json::json!({
            "https://idp.example.com/claims/tenant": "acme",
        });
        let built = build_identity("u".to_string(), &JsonClaims(&claims), &mapping);
        assert_eq!(built.extra.get("tenant").map(String::as_str), Some("acme"));

        let missing = serde_json::json!({ "other": 1 });
        let built = build_identity("u".to_string(), &JsonClaims(&missing), &mapping);
        assert!(built.extra.is_empty());
    }

    #[test]
    fn groups_claim_accepts_array_or_scalar() {
        let mapping = SsoAttributeMapping::default();
        let as_array = serde_json::json!({ "groups": ["a", "b"] });
        assert_eq!(
            build_identity("u".to_string(), &JsonClaims(&as_array), &mapping).groups,
            vec!["a", "b"]
        );
        let as_scalar = serde_json::json!({ "groups": "solo" });
        assert_eq!(
            build_identity("u".to_string(), &JsonClaims(&as_scalar), &mapping).groups,
            vec!["solo"]
        );
        let absent = serde_json::json!({});
        assert!(
            build_identity("u".to_string(), &JsonClaims(&absent), &mapping)
                .groups
                .is_empty()
        );
    }

    #[test]
    fn custom_attribute_mapping_names_are_honored() {
        let mapping = SsoAttributeMapping {
            user_id: "uid".to_string(),
            email: "mail".to_string(),
            name: "display".to_string(),
            groups: "roles".to_string(),
            department: "org_unit".to_string(),
            job_title: "title".to_string(),
            custom: vec![gateway_config::schema::SsoCustomAttribute {
                sso_claim: "team_claim".to_string(),
                gateway_attribute: "team_id".to_string(),
            }],
        };
        let claims = serde_json::json!({
            "uid": "u9",
            "mail": "u9@example.com",
            "display": "User Nine",
            "roles": ["Eng"],
            "org_unit": "Platform",
            "title": "SRE",
            "team_claim": "t-9",
        });
        let built = build_identity("u9".to_string(), &JsonClaims(&claims), &mapping);
        assert_eq!(built.sub, "u9");
        assert_eq!(built.email.as_deref(), Some("u9@example.com"));
        assert_eq!(built.name.as_deref(), Some("User Nine"));
        assert_eq!(built.groups, vec!["Eng"]);
        assert_eq!(built.department.as_deref(), Some("Platform"));
        assert_eq!(built.job_title.as_deref(), Some("SRE"));
        assert_eq!(built.extra.get("team_id").map(String::as_str), Some("t-9"));
    }
}
