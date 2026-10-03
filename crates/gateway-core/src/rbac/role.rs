//! Role model: ranks, parsing, display, serde, and key-management checks.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// RBAC errors returned when a role cannot be parsed or access is denied.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum RbacError {
    /// The string did not match any known role name.
    #[error("unknown role: {0}")]
    UnknownRole(String),
    /// The requester's role does not meet the route's required role.
    #[error("forbidden: role `{have}` does not meet required role `{required}`")]
    Forbidden { required: Role, have: Role },
}

/// Gateway RBAC roles, ordered by privilege: `Admin` > `TeamLead` > `Member` > `Viewer`.
///
/// Role names are kebab-case on the wire and in storage: `"admin"`,
/// `"team-lead"`, `"member"`, `"viewer"` — the same strings used by
/// `users.role` and JWT `Claims.role`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[non_exhaustive]
pub enum Role {
    Admin,
    TeamLead,
    Member,
    Viewer,
}

impl Role {
    /// Privilege rank: admin=3, team-lead=2, member=1, viewer=0.
    ///
    /// Strictly decreasing so [`crate::rbac::authorize`] can compare roles with
    /// `role.rank() >= required.rank()`: a higher-ranked role implies every
    /// privilege of the lower ranks (viewer is strictly read-only).
    pub fn rank(&self) -> u8 {
        match self {
            Role::Admin => 3,
            Role::TeamLead => 2,
            Role::Member => 1,
            Role::Viewer => 0,
        }
    }
}

impl fmt::Display for Role {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Role::Admin => "admin",
            Role::TeamLead => "team-lead",
            Role::Member => "member",
            Role::Viewer => "viewer",
        })
    }
}

/// Case-sensitive parse of role names (`"admin" | "team-lead" | "member" | "viewer"`).
impl FromStr for Role {
    type Err = RbacError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "admin" => Ok(Role::Admin),
            "team-lead" => Ok(Role::TeamLead),
            "member" => Ok(Role::Member),
            "viewer" => Ok(Role::Viewer),
            other => Err(RbacError::UnknownRole(other.to_string())),
        }
    }
}

/// Team-scoped virtual-key management authorization.
///
/// - `Admin`: may manage any key.
/// - `TeamLead`: only keys in the lead's own team; a key with no team
///   (`key_team == None`) is admin-only.
/// - `Member` / `Viewer`: never manage keys.
pub fn can_manage_key(requester_role: &Role, requester_team: Option<&str>, key_team: Option<&str>) -> bool {
    match requester_role {
        Role::Admin => true,
        Role::TeamLead => requester_team.is_some_and(|team| key_team == Some(team)),
        Role::Member | Role::Viewer => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rank_is_strictly_ordered() {
        assert!(Role::Admin.rank() > Role::TeamLead.rank());
        assert!(Role::TeamLead.rank() > Role::Member.rank());
        assert!(Role::Member.rank() > Role::Viewer.rank());
        assert_eq!(Role::Admin.rank(), 3);
        assert_eq!(Role::Viewer.rank(), 0);
    }

    #[test]
    fn parse_and_display_roundtrip_all_roles() {
        for (name, role) in [
            ("admin", Role::Admin),
            ("team-lead", Role::TeamLead),
            ("member", Role::Member),
            ("viewer", Role::Viewer),
        ] {
            assert_eq!(Role::from_str(name).unwrap(), role);
            assert_eq!(role.to_string(), name);
        }
    }

    #[test]
    fn parse_is_case_sensitive_and_reports_unknown() {
        assert!(matches!(
            Role::from_str("Admin"),
            Err(RbacError::UnknownRole(s)) if s == "Admin"
        ));
        assert!(matches!(
            Role::from_str("teamlead"),
            Err(RbacError::UnknownRole(_))
        ));
        assert!(matches!(Role::from_str(""), Err(RbacError::UnknownRole(_))));
        assert!(matches!(
            Role::from_str("root"),
            Err(RbacError::UnknownRole(_))
        ));
    }

    #[test]
    fn serde_roundtrips_kebab_case() {
        for role in [Role::Admin, Role::TeamLead, Role::Member, Role::Viewer] {
            let json = serde_json::to_string(&role).unwrap();
            assert_eq!(json, format!("\"{role}\""));
            let back: Role = serde_json::from_str(&json).unwrap();
            assert_eq!(back, role);
        }
        // Wire format must stay compatible with users.role / Claims.role strings.
        assert_eq!(
            serde_json::from_str::<Role>("\"team-lead\"").unwrap(),
            Role::TeamLead
        );
        assert!(serde_json::from_str::<Role>("\"TeamLead\"").is_err());
    }

    #[test]
    fn error_display_mentions_roles() {
        let unknown = RbacError::UnknownRole("root".into());
        assert_eq!(unknown.to_string(), "unknown role: root");

        let forbidden = RbacError::Forbidden {
            required: Role::Admin,
            have: Role::Member,
        };
        assert!(forbidden.to_string().contains("admin"));
        assert!(forbidden.to_string().contains("member"));
    }

    #[test]
    fn can_manage_key_matrix() {
        // Admin manages any key, regardless of team assignment.
        assert!(can_manage_key(&Role::Admin, None, None));
        assert!(can_manage_key(&Role::Admin, Some("t1"), None));
        assert!(can_manage_key(&Role::Admin, Some("t1"), Some("t2")));

        // TeamLead: own team only.
        assert!(can_manage_key(&Role::TeamLead, Some("t1"), Some("t1")));
        assert!(!can_manage_key(&Role::TeamLead, Some("t1"), Some("t2")));
        // Teamless key is admin-only.
        assert!(!can_manage_key(&Role::TeamLead, Some("t1"), None));
        // Lead without a team manages nothing.
        assert!(!can_manage_key(&Role::TeamLead, None, Some("t1")));

        // Member/Viewer never manage keys.
        assert!(!can_manage_key(&Role::Member, Some("t1"), Some("t1")));
        assert!(!can_manage_key(&Role::Member, None, None));
        assert!(!can_manage_key(&Role::Viewer, Some("t1"), Some("t1")));
        assert!(!can_manage_key(&Role::Viewer, None, None));
    }
}
