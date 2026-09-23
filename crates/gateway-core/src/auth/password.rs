/// Hash a password with bcrypt.
///
/// `cost` controls the work factor (recommended: 12).
pub fn hash_password(password: &str, cost: u32) -> Result<String, String> {
    bcrypt::hash(password, cost).map_err(|e| format!("Failed to hash password: {e}"))
}

/// Verify a password against a bcrypt hash.
pub fn verify_password(password: &str, hash: &str) -> Result<bool, String> {
    bcrypt::verify(password, hash).map_err(|e| format!("Failed to verify password: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_and_verify_roundtrip() {
        let password = "super-secret-password";
        let hash = hash_password(password, 4).expect("hash should succeed");

        assert!(verify_password(password, &hash).expect("verify should succeed"));
        assert!(!verify_password("wrong-password", &hash).expect("verify should succeed"));
    }

    #[test]
    fn different_hashes_for_same_password() {
        let password = "same-password";
        let h1 = hash_password(password, 4).unwrap();
        let h2 = hash_password(password, 4).unwrap();
        // Bcrypt includes random salt, so hashes differ
        assert_ne!(h1, h2);
        // But both verify correctly
        assert!(verify_password(password, &h1).unwrap());
        assert!(verify_password(password, &h2).unwrap());
    }
}
