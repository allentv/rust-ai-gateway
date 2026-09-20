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
