use super::*;

#[test]
fn generated_tokens_are_long_and_differ() {
    let a = generate_token();
    let b = generate_token();
    assert_eq!(a.len(), 32);
    assert_ne!(a, b);
}

#[test]
fn constant_time_eq_matches_only_equal_strings() {
    assert!(constant_time_eq("abc", "abc"));
    assert!(!constant_time_eq("abc", "abd"));
    assert!(!constant_time_eq("abc", "abcd"));
}

#[test]
fn host_header_is_validated_only_for_loopback_servers() {
    let local = Auth { token: "t".into(), loopback_only: true };
    assert!(local.host_header_allowed("127.0.0.1:8642"));
    assert!(local.host_header_allowed("localhost:8642"));
    assert!(local.host_header_allowed("[::1]:8642"));
    // DNS rebinding: un dominio externo que resuelve a 127.0.0.1.
    assert!(!local.host_header_allowed("evil.example.com:8642"));

    let open = Auth { token: "t".into(), loopback_only: false };
    assert!(open.host_header_allowed("192.168.1.10:8642"));
}
