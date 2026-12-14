use super::*;

#[test]
fn detects_tls_errors_case_insensitively() {
    assert!(is_tls_error("ERROR: [SSL: CERTIFICATE_VERIFY_FAILED] certificate verify failed"));
    assert!(is_tls_error("error: Unable to get local issuer certificate"));
    assert!(is_tls_error("self signed certificate in certificate chain"));
    assert!(is_tls_error("TLS handshake failure"));
    assert!(is_tls_error("urlopen error [ssl: wrong_version_number]"));
}

#[test]
fn does_not_flag_non_tls_errors() {
    assert!(!is_tls_error("ERROR: Video unavailable"));
    assert!(!is_tls_error("HTTP Error 403: Forbidden"));
    assert!(!is_tls_error("Unable to download webpage: timed out"));
    assert!(!is_tls_error(""));
}

#[test]
fn secure_args_force_utf8_and_keep_verification() {
    let args = build_args(&os_args(["--dump-single-json", "--", "ytsearch3:x"]), false);
    let s: Vec<String> = args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
    assert_eq!(&s[..2], ["--encoding", "utf-8"]);
    assert!(!s.contains(&"--no-check-certificates".to_string()));
    assert_eq!(&s[2..], ["--dump-single-json", "--", "ytsearch3:x"]);
}

#[test]
fn insecure_args_add_no_check_certificates_before_caller_args() {
    let args = build_args(&os_args(["--", "ytsearch3:x"]), true);
    let s: Vec<String> = args.iter().map(|a| a.to_string_lossy().into_owned()).collect();
    assert_eq!(s, ["--encoding", "utf-8", "--no-check-certificates", "--", "ytsearch3:x"]);
}
