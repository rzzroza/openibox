use openibox::runtime::*;

#[test]
fn shell_quote_handles_single_quotes() {
    assert_eq!(sh_quote("abc"), "'abc'");
    assert_eq!(sh_quote("a'b"), "'a'\\''b'");
    assert_eq!(sh_quote(""), "''");
}

#[test]
fn router_port_validation_falls_back_to_default() {
    assert_eq!(parse_router_port("8080"), "8080");
    assert_eq!(parse_router_port(" 20128 "), "20128");
    assert_eq!(parse_router_port("0"), "20128");
    assert_eq!(parse_router_port("65536"), "20128");
    assert_eq!(parse_router_port("abc"), "20128");
    assert_eq!(parse_router_port("20128; rm -rf /"), "20128");
}

#[test]
fn version_and_sha_validation_rejects_shell_metacharacters() {
    assert_eq!(sanitize_version("1.2.3"), Some("1.2.3".to_string()));
    assert_eq!(sanitize_version("latest"), Some("latest".to_string()));
    assert_eq!(sanitize_version("1.2; rm -rf /"), None);
    assert_eq!(sanitize_version(""), None);
    let sha = "a".repeat(64);
    assert_eq!(sanitize_sha256(&sha), Some(sha.clone()));
    assert_eq!(sanitize_sha256("not-a-sha"), None);
    assert_eq!(sanitize_sha256(&format!("{}z", "a".repeat(63))), None);
}

#[test]
fn bootstrap_script_has_default_port_and_safe_tokens() {
    let script = bootstrap_script();
    assert!(script.contains("localhost:20128"));
    assert!(script.contains("9router@latest"));
    assert!(script.contains("cloudflared-linux-$CF"));
    assert!(!script.contains("__PORT__"));
    assert!(!script.contains("__ROUTER_PKG__"));
    assert!(!script.contains("__CF_INSTALL__"));
}
