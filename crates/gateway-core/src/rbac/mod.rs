//! Role-based access control: role model, route→role permission map, and pure
//! authorization logic (axum middleware integration lives in gateway-api).
//!
//! # Route map
//!
//! [`required_role`] resolves an HTTP method + request path to the minimum
//! [`Role`] allowed, using the table in [`ROUTE_MAP`] with these matchers:
//!
//! - exact paths (`/v1/models`),
//! - prefix paths (`/v1/users` also matches `/v1/users/<id>`),
//! - param segments (`/v1/keys/:id` matches exactly one segment — NOT
//!   `/v1/keys/:id/requests`, which has its own rule),
//! - suffix (`any path ending in `/accept`).
//!
//! Matching is method-sensitive; methods compare case-insensitively
//! (`"GET"` / `"get"`). Trailing slashes are normalized (trimmed, except root).
//!
//! # Fail closed
//!
//! Any (method, path) not matched by the table resolves to
//! `Some(Role::Admin)` — unknown routes require admin. This is intentional:
//! new endpoints are admin-only until explicitly added to the map.
//!
//! # Scope
//!
//! Enforcement targets user-principal (JWT/SSO `Claims`) requests. API-key
//! auth behavior on existing endpoints is unchanged; the gateway-api
//! middleware (wave 3) decides when to apply this map and renders
//! `RbacError::Forbidden` as a 403 JSON body.
//!
//! Example:
//! ```
//! use gateway_core::rbac::{RbacError, Role, authorize, required_role};
//!
//! assert_eq!(required_role("GET", "/v1/models"), Some(Role::Viewer));
//! assert_eq!(required_role("GET", "/v1/unknown"), Some(Role::Admin)); // fail closed
//!
//! assert!(authorize(&Role::Admin, "GET", "/v1/users").is_ok());
//! let err = authorize(&Role::Member, "GET", "/v1/users").unwrap_err();
//! assert!(matches!(
//!     err,
//!     RbacError::Forbidden { required: Role::Admin, have: Role::Member }
//! ));
//! ```

mod role;

pub use role::{RbacError, Role, can_manage_key};

/// Path matcher for a single route rule.
enum PathPattern {
    /// Path equals the pattern.
    Exact(&'static str),
    /// Path equals the pattern or is nested beneath it (`/a` → `/a`, `/a/b`).
    Prefix(&'static str),
    /// Segment-wise match; `:name` placeholders match exactly one segment and
    /// the segment count must match.
    Param(&'static str),
    /// Path ends with the pattern (e.g. `/accept`).
    Suffix(&'static str),
}

/// One entry of the route→role table.
struct RouteRule {
    /// `None` matches any HTTP method.
    method: Option<&'static str>,
    pattern: PathPattern,
    /// `None` = public route.
    role: Option<Role>,
}

impl RouteRule {
    fn matches(&self, method: &str, path: &str) -> bool {
        self.method.is_none_or(|m| m.eq_ignore_ascii_case(method)) && self.pattern.matches(path)
    }
}

impl PathPattern {
    fn matches(&self, path: &str) -> bool {
        match self {
            PathPattern::Exact(p) => path == *p,
            PathPattern::Prefix(p) => path
                .strip_prefix(*p)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/')),
            PathPattern::Param(p) => segments_match(p, path),
            PathPattern::Suffix(s) => path.ends_with(s),
        }
    }
}

/// Segment-wise match: equal segment counts; `:name` matches one non-empty segment.
fn segments_match(pattern: &str, path: &str) -> bool {
    let mut pat = pattern.split('/');
    let mut pth = path.split('/');
    loop {
        match (pat.next(), pth.next()) {
            (None, None) => return true,
            (Some(ps), Some(ts)) => {
                if let Some(name) = ps.strip_prefix(':') {
                    if name.is_empty() || ts.is_empty() {
                        return false;
                    }
                } else if ps != ts {
                    return false;
                }
            }
            _ => return false,
        }
    }
}

/// Trim trailing slashes (except root): `"/v1/models/"` → `"/v1/models"`.
fn normalize_path(path: &str) -> &str {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() { "/" } else { trimmed }
}

/// Route→role map, most-specific rules first.
///
/// Ordering invariants:
/// - public exceptions (e.g. `/accept` suffix) precede the admin prefixes they
///   would otherwise fall under (`/v1/invitations/*`);
/// - `/v1/keys/:id/requests` (4 segments) cannot be shadowed by
///   `/v1/keys/:id` (3 segments) — segment-count matching makes order
///   irrelevant between them, but the longer rule is listed first.
static ROUTE_MAP: &[RouteRule] = &[
    // --- Public ---------------------------------------------------------------
    // Invitation acceptance must work before the user has an account.
    RouteRule {
        method: None,
        pattern: PathPattern::Suffix("/accept"),
        role: None,
    },
    RouteRule {
        method: Some("GET"),
        pattern: PathPattern::Exact("/health"),
        role: None,
    },
    RouteRule {
        method: Some("GET"),
        pattern: PathPattern::Exact("/ready"),
        role: None,
    },
    RouteRule {
        method: Some("POST"),
        pattern: PathPattern::Exact("/v1/auth/login"),
        role: None,
    },
    RouteRule {
        method: Some("GET"),
        pattern: PathPattern::Exact("/openapi.json"),
        role: None,
    },
    // Playground UI: /ui and /ui/*.
    RouteRule {
        method: None,
        pattern: PathPattern::Prefix("/ui"),
        role: None,
    },
    // --- Viewer (read-only) ---------------------------------------------------
    RouteRule {
        method: Some("GET"),
        pattern: PathPattern::Exact("/v1/models"),
        role: Some(Role::Viewer),
    },
    RouteRule {
        method: Some("GET"),
        pattern: PathPattern::Exact("/v1/cache/stats"),
        role: Some(Role::Viewer),
    },
    RouteRule {
        method: Some("GET"),
        pattern: PathPattern::Exact("/events"),
        role: Some(Role::Viewer),
    },
    RouteRule {
        method: Some("GET"),
        pattern: PathPattern::Exact("/events/subscriptions"),
        role: Some(Role::Viewer),
    },
    RouteRule {
        // Router registers POST /v1/mcp/tools/list (MCP-style); keep map and
        // router in sync — see implementation-notes RbacCore entry.
        method: Some("POST"),
        pattern: PathPattern::Exact("/v1/mcp/tools/list"),
        role: Some(Role::Viewer),
    },
    RouteRule {
        method: Some("GET"),
        pattern: PathPattern::Exact("/v1/mcp/servers"),
        role: Some(Role::Viewer),
    },
    // --- Member ---------------------------------------------------------------
    RouteRule {
        method: Some("POST"),
        pattern: PathPattern::Exact("/v1/chat/completions"),
        role: Some(Role::Member),
    },
    RouteRule {
        method: Some("POST"),
        pattern: PathPattern::Exact("/v1/mcp/tools/call"),
        role: Some(Role::Member),
    },
    RouteRule {
        method: Some("GET"),
        pattern: PathPattern::Exact("/v1/keys"),
        role: Some(Role::Member),
    },
    RouteRule {
        method: Some("GET"),
        pattern: PathPattern::Param("/v1/keys/:id"),
        role: Some(Role::Member),
    },
    // --- TeamLead -------------------------------------------------------------
    RouteRule {
        method: Some("POST"),
        pattern: PathPattern::Exact("/v1/keys"),
        role: Some(Role::TeamLead),
    },
    RouteRule {
        method: Some("PUT"),
        pattern: PathPattern::Param("/v1/keys/:id"),
        role: Some(Role::TeamLead),
    },
    RouteRule {
        method: Some("DELETE"),
        pattern: PathPattern::Param("/v1/keys/:id"),
        role: Some(Role::TeamLead),
    },
    RouteRule {
        method: Some("DELETE"),
        pattern: PathPattern::Exact("/v1/cache"),
        role: Some(Role::TeamLead),
    },
    RouteRule {
        method: Some("GET"),
        pattern: PathPattern::Exact("/v1/audit"),
        role: Some(Role::TeamLead),
    },
    RouteRule {
        method: Some("GET"),
        pattern: PathPattern::Exact("/v1/usage/stats"),
        role: Some(Role::TeamLead),
    },
    RouteRule {
        method: Some("GET"),
        pattern: PathPattern::Exact("/v1/errors/stats"),
        role: Some(Role::TeamLead),
    },
    RouteRule {
        method: Some("POST"),
        pattern: PathPattern::Exact("/events/subscribe"),
        role: Some(Role::TeamLead),
    },
    RouteRule {
        method: Some("DELETE"),
        pattern: PathPattern::Param("/events/subscribe/:id"),
        role: Some(Role::TeamLead),
    },
    // --- Admin ----------------------------------------------------------------
    RouteRule {
        method: Some("GET"),
        pattern: PathPattern::Param("/v1/keys/:id/requests"),
        role: Some(Role::Admin),
    },
    // /v1/users and /v1/users/* (any method).
    RouteRule {
        method: None,
        pattern: PathPattern::Prefix("/v1/users"),
        role: Some(Role::Admin),
    },
    // /v1/invitations and /v1/invitations/* (any method); `/accept` paths are
    // public and matched earlier.
    RouteRule {
        method: None,
        pattern: PathPattern::Prefix("/v1/invitations"),
        role: Some(Role::Admin),
    },
    // Provider health probes are read-only operational status (no secrets).
    RouteRule {
        method: Some("GET"),
        pattern: PathPattern::Exact("/v1/providers/health"),
        role: Some(Role::Viewer),
    },
    // /v1/providers CRUD tree (all methods).
    RouteRule {
        method: None,
        pattern: PathPattern::Prefix("/v1/providers"),
        role: Some(Role::Admin),
    },
    RouteRule {
        method: None,
        pattern: PathPattern::Prefix("/v1/governance"),
        role: Some(Role::Admin),
    },
    RouteRule {
        method: Some("POST"),
        pattern: PathPattern::Exact("/v1/mcp/servers"),
        role: Some(Role::Admin),
    },
    RouteRule {
        method: Some("DELETE"),
        pattern: PathPattern::Param("/v1/mcp/servers/:id"),
        role: Some(Role::Admin),
    },
    RouteRule {
        method: Some("GET"),
        pattern: PathPattern::Exact("/v1/audit/export"),
        role: Some(Role::Admin),
    },
    RouteRule {
        method: Some("GET"),
        pattern: PathPattern::Exact("/events/stream"),
        role: Some(Role::Admin),
    },
    RouteRule {
        method: Some("GET"),
        pattern: PathPattern::Exact("/events/ws"),
        role: Some(Role::Admin),
    },
];

/// Required role for an HTTP method + request path, or `None` if the route is public.
///
/// Unknown (method, path) pairs fail closed to `Some(Role::Admin)`.
/// `path` must be the URL path only (no query string), as from `Uri::path()`.
pub fn required_role(method: &str, path: &str) -> Option<Role> {
    let path = normalize_path(path);
    match ROUTE_MAP.iter().find(|rule| rule.matches(method, path)) {
        Some(rule) => rule.role,
        None => Some(Role::Admin),
    }
}

/// Authorize a request for `role` against the route map.
///
/// Passes when the route is public or `role.rank() >= required.rank()`;
/// otherwise returns [`RbacError::Forbidden`].
pub fn authorize(role: &Role, method: &str, path: &str) -> Result<(), RbacError> {
    match required_role(method, path) {
        None => Ok(()),
        Some(required) if role.rank() >= required.rank() => Ok(()),
        Some(required) => Err(RbacError::Forbidden {
            required,
            have: *role,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn public_routes_require_no_role() {
        for (method, path) in [
            ("GET", "/health"),
            ("GET", "/ready"),
            ("POST", "/v1/auth/login"),
            ("POST", "/v1/invitations/tok123/accept"),
            ("GET", "/ui"),
            ("GET", "/ui/assets/app.js"),
            ("GET", "/openapi.json"),
        ] {
            assert_eq!(required_role(method, path), None, "{method} {path}");
        }
    }

    #[test]
    fn viewer_routes() {
        for path in [
            "/v1/models",
            "/v1/cache/stats",
            "/events",
            "/events/subscriptions",
            "/v1/mcp/servers",
        ] {
            assert_eq!(required_role("GET", path), Some(Role::Viewer), "{path}");
        }
        // Router registers POST for tool listing (MCP-style).
        assert_eq!(
            required_role("POST", "/v1/mcp/tools/list"),
            Some(Role::Viewer)
        );
        // Provider health is a read-only operational probe.
        assert_eq!(
            required_role("GET", "/v1/providers/health"),
            Some(Role::Viewer)
        );
    }

    #[test]
    fn member_routes() {
        assert_eq!(
            required_role("POST", "/v1/chat/completions"),
            Some(Role::Member)
        );
        assert_eq!(
            required_role("POST", "/v1/mcp/tools/call"),
            Some(Role::Member)
        );
        assert_eq!(required_role("GET", "/v1/keys"), Some(Role::Member));
        // Param path: one segment after /v1/keys/.
        assert_eq!(required_role("GET", "/v1/keys/key-abc"), Some(Role::Member));
    }

    #[test]
    fn team_lead_routes() {
        assert_eq!(required_role("POST", "/v1/keys"), Some(Role::TeamLead));
        assert_eq!(
            required_role("PUT", "/v1/keys/key-abc"),
            Some(Role::TeamLead)
        );
        assert_eq!(
            required_role("DELETE", "/v1/keys/key-abc"),
            Some(Role::TeamLead)
        );
        assert_eq!(required_role("DELETE", "/v1/cache"), Some(Role::TeamLead));
        assert_eq!(required_role("GET", "/v1/audit"), Some(Role::TeamLead));
        assert_eq!(
            required_role("GET", "/v1/usage/stats"),
            Some(Role::TeamLead)
        );
        assert_eq!(
            required_role("GET", "/v1/errors/stats"),
            Some(Role::TeamLead)
        );
        assert_eq!(
            required_role("POST", "/events/subscribe"),
            Some(Role::TeamLead)
        );
        assert_eq!(
            required_role("DELETE", "/events/subscribe/sub-1"),
            Some(Role::TeamLead)
        );
    }

    #[test]
    fn admin_routes() {
        for (method, path) in [
            ("GET", "/v1/users"),
            ("POST", "/v1/users"),
            ("GET", "/v1/users/u-1"),
            ("PATCH", "/v1/users/u-1"),
            ("DELETE", "/v1/users/u-1"),
            ("POST", "/v1/invitations"),
            ("GET", "/v1/providers"),
            ("POST", "/v1/providers"),
            ("PUT", "/v1/providers/openai"),
            ("GET", "/v1/audit/export"),
            ("POST", "/v1/mcp/servers"),
            ("DELETE", "/v1/mcp/servers/s-1"),
            ("GET", "/v1/governance/opa/health"),
            ("GET", "/events/stream"),
            ("GET", "/events/ws"),
            ("GET", "/v1/keys/key-abc/requests"),
        ] {
            assert_eq!(
                required_role(method, path),
                Some(Role::Admin),
                "{method} {path}"
            );
        }
    }

    #[test]
    fn trailing_slashes_are_normalized() {
        assert_eq!(required_role("GET", "/health/"), None);
        assert_eq!(required_role("GET", "/v1/models/"), Some(Role::Viewer));
        assert_eq!(
            required_role("GET", "/v1/keys/key-abc/"),
            Some(Role::Member)
        );
        // Root stays root and fails closed.
        assert_eq!(required_role("GET", "/"), Some(Role::Admin));
    }

    #[test]
    fn method_sensitive() {
        // Same path, different methods.
        assert_eq!(required_role("GET", "/v1/keys"), Some(Role::Member));
        assert_eq!(required_role("POST", "/v1/keys"), Some(Role::TeamLead));
        assert_eq!(required_role("GET", "/v1/mcp/servers"), Some(Role::Viewer));
        assert_eq!(required_role("POST", "/v1/mcp/servers"), Some(Role::Admin));
        assert_eq!(required_role("DELETE", "/v1/users/u-1"), Some(Role::Admin));
        // Methods compare case-insensitively.
        assert_eq!(required_role("get", "/v1/models"), Some(Role::Viewer));
    }

    #[test]
    fn unknown_paths_fail_closed_to_admin() {
        for (method, path) in [
            ("GET", "/v1/unknown"),
            ("GET", "/secret"),
            ("POST", "/v1/models"),
            // Tool listing is POST (MCP-style); GET fails closed.
            ("GET", "/v1/mcp/tools/list"),
            // POST on a TeamLead param route is not in the table.
            ("POST", "/v1/keys/key-abc"),
            // Param route with extra segment falls to fail-closed default.
            ("GET", "/v1/keys/key-abc/extra"),
            // Prefix boundary: /ui2 must not match the /ui prefix rule.
            ("GET", "/ui2"),
        ] {
            assert_eq!(
                required_role(method, path),
                Some(Role::Admin),
                "{method} {path}"
            );
        }
    }

    #[test]
    fn authorize_matrix() {
        let admin = Role::Admin;
        // Admin passes everything, including unknown paths.
        for (method, path) in [
            ("GET", "/v1/users"),
            ("POST", "/v1/keys"),
            ("GET", "/v1/unknown"),
            ("GET", "/health"),
        ] {
            assert!(authorize(&admin, method, path).is_ok(), "{method} {path}");
        }

        // Member blocked from /v1/users.
        assert_eq!(
            authorize(&Role::Member, "GET", "/v1/users").unwrap_err(),
            RbacError::Forbidden {
                required: Role::Admin,
                have: Role::Member
            }
        );

        // Viewer blocked from POST /v1/keys and from member chat.
        assert_eq!(
            authorize(&Role::Viewer, "POST", "/v1/keys").unwrap_err(),
            RbacError::Forbidden {
                required: Role::TeamLead,
                have: Role::Viewer
            }
        );
        assert_eq!(
            authorize(&Role::Viewer, "POST", "/v1/chat/completions").unwrap_err(),
            RbacError::Forbidden {
                required: Role::Member,
                have: Role::Viewer
            }
        );

        // TeamLead passes key creation, blocked from /v1/users.
        assert!(authorize(&Role::TeamLead, "POST", "/v1/keys").is_ok());
        assert_eq!(
            authorize(&Role::TeamLead, "GET", "/v1/users").unwrap_err(),
            RbacError::Forbidden {
                required: Role::Admin,
                have: Role::TeamLead
            }
        );

        // Member passes chat and key reads; blocked from team-lead stats.
        assert!(authorize(&Role::Member, "POST", "/v1/chat/completions").is_ok());
        assert!(authorize(&Role::Member, "GET", "/v1/keys/key-abc").is_ok());
        assert_eq!(
            authorize(&Role::Member, "GET", "/v1/usage/stats").unwrap_err(),
            RbacError::Forbidden {
                required: Role::TeamLead,
                have: Role::Member
            }
        );

        // Everyone passes public routes.
        for role in [Role::Admin, Role::TeamLead, Role::Member, Role::Viewer] {
            assert!(authorize(&role, "GET", "/v1/models").is_ok());
            assert!(authorize(&role, "GET", "/health").is_ok());
        }
    }
}
