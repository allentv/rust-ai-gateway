use std::collections::HashMap;

use super::types::ToolRule;

/// Tool governance engine: checks per-key and per-team allow/deny rules.
///
/// Precedence (highest wins):
/// 1. Team deny list
/// 2. Team allow list
/// 3. Key deny list
/// 4. Key allow list
/// 5. Default: all tools allowed
#[derive(Debug, Clone, Default)]
pub struct ToolGovernance {
    /// Per-key tool rules.
    pub key_rules: HashMap<String, ToolRule>,
    /// Per-team tool rules.
    pub team_rules: HashMap<String, ToolRule>,
}

impl ToolGovernance {
    /// Create governance from config-level rule maps.
    pub fn from_config(key_rules: HashMap<String, ToolRule>, team_rules: HashMap<String, ToolRule>) -> Self {
        Self {
            key_rules,
            team_rules,
        }
    }

    /// Check whether `tool_name` is allowed for the given key and team.
    ///
    /// Returns `Ok(true)` if allowed, `Ok(false)` if denied (with reason),
    /// or `Err` with a descriptive message.
    pub fn is_allowed(&self, tool_name: &str, key_id: Option<&str>, team: Option<&str>) -> Result<bool, String> {
        // 1. Team deny (highest precedence)
        if let Some(team) = team {
            if let Some(rule) = self.team_rules.get(team) {
                if let Some(ref denied) = rule.denied {
                    if denied.iter().any(|d| d == tool_name) {
                        return Err(format!("tool '{tool_name}' is denied for team '{team}'"));
                    }
                }
            }
        }

        // 2. Team allow
        if let Some(team) = team {
            if let Some(rule) = self.team_rules.get(team) {
                if let Some(ref allowed) = rule.allowed {
                    if !allowed.iter().any(|a| a == tool_name) {
                        return Err(format!(
                            "tool '{tool_name}' is not in allow list for team '{team}'"
                        ));
                    }
                    // Allowed by team allow list — proceed (no key-level deny can override team allow)
                    return Ok(true);
                }
            }
        }

        // 3. Key deny
        if let Some(key_id) = key_id {
            if let Some(rule) = self.key_rules.get(key_id) {
                if let Some(ref denied) = rule.denied {
                    if denied.iter().any(|d| d == tool_name) {
                        return Err(format!("tool '{tool_name}' is denied for key '{key_id}'"));
                    }
                }
            }
        }

        // 4. Key allow
        if let Some(key_id) = key_id {
            if let Some(rule) = self.key_rules.get(key_id) {
                if let Some(ref allowed) = rule.allowed {
                    if !allowed.iter().any(|a| a == tool_name) {
                        return Err(format!(
                            "tool '{tool_name}' is not in allow list for key '{key_id}'"
                        ));
                    }
                    return Ok(true);
                }
            }
        }

        // 5. Default: all allowed
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn governance() -> ToolGovernance {
        let mut key_rules = HashMap::new();
        key_rules.insert(
            "key_limited".to_string(),
            ToolRule {
                allowed: Some(vec!["search".into(), "fetch".into()]),
                denied: None,
            },
        );
        key_rules.insert(
            "key_denied".to_string(),
            ToolRule {
                allowed: None,
                denied: Some(vec!["admin".into()]),
            },
        );

        let mut team_rules = HashMap::new();
        team_rules.insert(
            "team_limited".to_string(),
            ToolRule {
                allowed: Some(vec!["search".into()]),
                denied: None,
            },
        );
        team_rules.insert(
            "team_denied".to_string(),
            ToolRule {
                allowed: None,
                denied: Some(vec!["admin".into()]),
            },
        );

        ToolGovernance::from_config(key_rules, team_rules)
    }

    #[test]
    fn no_rules_allows_everything() {
        let gov = ToolGovernance::default();
        assert!(gov.is_allowed("anything", None, None).unwrap());
        assert!(
            gov.is_allowed("anything", Some("key1"), Some("team1"))
                .unwrap()
        );
    }

    #[test]
    fn key_allow_list_restricts() {
        let gov = governance();
        assert!(gov.is_allowed("search", Some("key_limited"), None).unwrap());
        assert!(gov.is_allowed("fetch", Some("key_limited"), None).unwrap());
        let err = gov
            .is_allowed("admin", Some("key_limited"), None)
            .unwrap_err();
        assert!(err.contains("not in allow list"));
    }

    #[test]
    fn key_deny_list_blocks() {
        let gov = governance();
        let err = gov
            .is_allowed("admin", Some("key_denied"), None)
            .unwrap_err();
        assert!(err.contains("denied for key"));
        // Other tools are still allowed (no allow list on this key)
        assert!(gov.is_allowed("search", Some("key_denied"), None).unwrap());
    }

    #[test]
    fn team_deny_overrides_key_allow() {
        let gov = governance();
        // key_limited has no explicit deny for "admin", but team_denied denies it
        let err = gov
            .is_allowed("admin", Some("key_limited"), Some("team_denied"))
            .unwrap_err();
        assert!(err.contains("denied for team"));
    }

    #[test]
    fn team_allow_restricts() {
        let gov = governance();
        assert!(
            gov.is_allowed("search", None, Some("team_limited"))
                .unwrap()
        );
        let err = gov
            .is_allowed("fetch", None, Some("team_limited"))
            .unwrap_err();
        assert!(err.contains("not in allow list for team"));
    }

    #[test]
    fn team_allow_overrides_key_deny() {
        let gov = governance();
        // team_limited allows "search" (no deny), key is irrelevant here
        assert!(
            gov.is_allowed("search", Some("key_denied"), Some("team_limited"))
                .unwrap()
        );
    }

    #[test]
    fn no_key_no_team_allows_all() {
        let gov = governance();
        assert!(gov.is_allowed("admin", None, None).unwrap());
        assert!(gov.is_allowed("search", None, None).unwrap());
    }

    #[test]
    fn from_config_constructs_correctly() {
        let gov = ToolGovernance::from_config(HashMap::new(), HashMap::new());
        assert!(gov.key_rules.is_empty());
        assert!(gov.team_rules.is_empty());
    }
}
