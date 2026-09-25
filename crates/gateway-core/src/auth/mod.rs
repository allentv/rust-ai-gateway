pub mod jwt;
pub mod password;

mod manager;
pub use manager::{AuthManager, KeySource, ValidatedKeyInfo, hash_key};

#[cfg(test)]
mod tests {
    use super::jwt::JwtManager;
    use super::*;
    use crate::error::GatewayError;

    #[test]
    fn test_hash_key_deterministic() {
        let key = "test-api-key-12345";
        let hash1 = hash_key(key);
        let hash2 = hash_key(key);
        assert_eq!(hash1, hash2);
        assert_eq!(hash1.len(), 64); // SHA-256 hex is 64 chars
    }

    #[test]
    fn test_validate_config_key() {
        let keys = vec!["test-key-12345".to_string()];
        let manager = AuthManager::new(keys, true);

        let result = manager
            .validate_api_key(Some("Bearer test-key-12345"))
            .unwrap();
        assert!(result.is_some());

        let info = result.unwrap();
        assert_eq!(info.source, KeySource::Config);
        assert_eq!(info.prefix, "test-key");
        assert!(info.id.is_none());
        assert!(info.user_id.is_none());
    }

    #[test]
    fn test_validate_unknown_key_rejected() {
        let keys = vec!["valid-key-12345".to_string()];
        let manager = AuthManager::new(keys, true);

        let result = manager.validate_api_key(Some("Bearer unknown-key-xxxxx"));
        assert!(result.is_err());

        let err = result.unwrap_err();
        assert!(matches!(err, GatewayError::Authentication(_)));
    }

    #[test]
    fn test_validate_unknown_key_allowed() {
        let keys = vec!["valid-key-12345".to_string()];
        let manager = AuthManager::new(keys, false);

        let result = manager
            .validate_api_key(Some("Bearer unknown-key-xxxxx"))
            .unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn test_validate_bearer_format() {
        let keys = vec![];
        let manager = AuthManager::new(keys, true);

        // Missing Bearer prefix
        let result = manager.validate_api_key(Some("NotBearer key"));
        assert!(result.is_err());

        // Empty Bearer
        let result = manager.validate_api_key(Some("Bearer "));
        assert!(result.is_err());

        // No header at all, auth required
        let result = manager.validate_api_key(None);
        assert!(result.is_err());

        // No header at all, auth not required
        let manager_optional = AuthManager::new(vec![], false);
        let result = manager_optional.validate_api_key(None).unwrap();
        assert!(result.is_none());
    }

    #[test]
    fn test_generate_and_validate() {
        let manager = JwtManager::new(b"test-secret", 24);
        let token = manager
            .generate_token("user-123", "admin")
            .expect("token generation should succeed");

        let claims = manager
            .validate_token(&token)
            .expect("token validation should succeed");

        assert_eq!(claims.sub, "user-123");
        assert_eq!(claims.role, "admin");
    }

    #[test]
    fn test_wrong_secret_fails() {
        let manager1 = JwtManager::new(b"secret-1", 24);
        let manager2 = JwtManager::new(b"secret-2", 24);

        let token = manager1
            .generate_token("user-456", "member")
            .expect("token generation should succeed");

        let result = manager2.validate_token(&token);
        assert!(result.is_err(), "validation with wrong secret should fail");
    }

    #[test]
    fn test_claims_roundtrip() {
        let manager = JwtManager::new(b"roundtrip-secret", 1);

        let user_id = "user-789";
        let role = "viewer";

        let token = manager
            .generate_token(user_id, role)
            .expect("token generation should succeed");

        let claims = manager
            .validate_token(&token)
            .expect("token validation should succeed");

        assert_eq!(claims.sub, user_id);
        assert_eq!(claims.role, role);
        assert!(claims.exp > 0);
    }
}
