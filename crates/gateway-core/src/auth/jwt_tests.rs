use super::jwt::JwtManager;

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
