use super::super::*;

// ── Environment variable tests ──

#[test]
fn test_resolve_env_vars() {
    // SAFETY: test-only; no concurrent access in single-threaded test
    unsafe { std::env::set_var("TEST_API_KEY", "secret123") };
    let input = "api_key: \"${TEST_API_KEY}\"";
    let result = resolve_env_vars(input).unwrap();
    assert_eq!(result, "api_key: \"secret123\"");
    unsafe { std::env::remove_var("TEST_API_KEY") };
}

#[test]
fn test_resolve_env_vars_missing() {
    let input = "api_key: \"${NONEXISTENT_VAR_12345}\"";
    let result = resolve_env_vars(input);
    assert!(result.is_err());
}

#[test]
fn test_resolve_env_vars_multiple() {
    // SAFETY: test-only; no concurrent access in single-threaded test
    unsafe {
        std::env::set_var("TEST_KEY_A", "alpha");
        std::env::set_var("TEST_KEY_B", "beta");
    }
    let input = "a: ${TEST_KEY_A}, b: ${TEST_KEY_B}";
    let result = resolve_env_vars(input).unwrap();
    assert_eq!(result, "a: alpha, b: beta");
    unsafe {
        std::env::remove_var("TEST_KEY_A");
        std::env::remove_var("TEST_KEY_B");
    }
}

#[test]
fn test_resolve_env_vars_no_vars() {
    let input = "no variables here";
    let result = resolve_env_vars(input).unwrap();
    assert_eq!(result, "no variables here");
}

#[test]
fn test_load_config_with_env_resolution() {
    // SAFETY: test-only; no concurrent access in single-threaded test
    unsafe {
        std::env::set_var("TEST_GW_PORT", "7777");
        std::env::set_var("TEST_GW_KEY", "env-secret");
    }
    let dir = std::env::temp_dir().join("gateway_test_env");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("env.yaml");
    let yaml = r#"
server:
  host: "0.0.0.0"
  port: ${TEST_GW_PORT}
  workers: 1
providers:
  openai:
    api_key: "${TEST_GW_KEY}"
    base_url: "https://api.openai.com/v1"
routing:
  default_provider: "openai"
"#;
    std::fs::write(&path, yaml).unwrap();
    let config = load_config_with_env(&path).unwrap();
    assert_eq!(config.server.port, 7777);
    assert_eq!(config.providers["openai"].api_key, "env-secret");
    std::fs::remove_dir_all(&dir).unwrap();
    unsafe {
        std::env::remove_var("TEST_GW_PORT");
        std::env::remove_var("TEST_GW_KEY");
    }
}

#[test]
fn test_resolve_env_vars_ignores_comments() {
    // SAFETY: test-only; no concurrent access in single-threaded test
    unsafe { std::env::set_var("TEST_CMT_KEY", "resolved") };
    // The two NEVER_SET vars appear only in comments: with comment-aware
    // substitution the line resolves; the old raw-text scan errored here.
    let input = "\
# leading comment with ${NEVER_SET_VAR_111}
key: \"${TEST_CMT_KEY}\" # trailing ${NEVER_SET_VAR_222}
url: \"https://example.com/#${TEST_CMT_KEY}\"
";
    let expected = "\
# leading comment with ${NEVER_SET_VAR_111}
key: \"resolved\" # trailing ${NEVER_SET_VAR_222}
url: \"https://example.com/#resolved\"
";
    let result = resolve_env_vars(input).unwrap();
    assert_eq!(result, expected);
    unsafe { std::env::remove_var("TEST_CMT_KEY") };
}
