//! Проверки строгого разбора server.conf.

use super::*;

#[test]
fn empty_configuration_keeps_defaults() {
    let config = parse(
        "# comment

",
    )
    .expect("parse");
    assert_eq!(config, Config::default());
}

#[test]
fn sizes_accept_binary_suffixes() {
    let config = parse(
        "max_message_size = 64M
blob_quota = 20G
default_account_quota = 1G
",
    )
    .expect("parse");
    assert_eq!(config.limits.max_message_size, 64 * 1024 * 1024);
    assert_eq!(config.limits.blob_quota, 20 * 1024 * 1024 * 1024);
    assert_eq!(config.limits.default_account_quota, 1024 * 1024 * 1024);
}

#[test]
fn unknown_and_duplicate_keys_are_rejected() {
    assert!(
        parse(
            "unknown = 1
"
        )
        .is_err()
    );
    assert!(
        parse(
            "blob_quota = 1G
blob_quota = 2G
"
        )
        .is_err()
    );
    assert!(
        parse(
            "blob_quota 1G
"
        )
        .is_err()
    );
    assert!(
        parse(
            "blob_quota = many
"
        )
        .is_err()
    );
}

#[test]
fn inconsistent_limits_are_rejected() {
    assert!(
        parse(
            "max_message_size = 64M
blob_quota = 32M
"
        )
        .is_err()
    );
}

#[test]
fn dkim_keys_are_accepted_only_as_a_complete_group() {
    let config =
        parse("dkim_key = dkim/sel.pem\ndkim_selector = sel\ndkim_domain = example.test\n")
            .expect("parse");
    let dkim = config.dkim.expect("dkim");
    assert_eq!(dkim.key_path, "dkim/sel.pem");
    assert_eq!(dkim.selector, "sel");
    assert_eq!(dkim.domain, "example.test");
    assert!(parse("dkim_key = dkim/sel.pem\n").is_err());
    assert!(parse("dkim_selector = two words\n").is_err());
}

#[test]
fn tls_paths_are_accepted_only_as_a_complete_group() {
    let config = parse("tls_certificate = tls/cert.pem\ntls_key = tls/key.pem\n").expect("parse");
    let tls = config.tls.expect("tls");
    assert_eq!(tls.certificate, "tls/cert.pem");
    assert_eq!(tls.key, "tls/key.pem");
    assert!(parse("tls_certificate = tls/cert.pem\n").is_err());
    assert!(parse("tls_key = tls/key.pem\n").is_err());
}

#[test]
fn log_settings_are_parsed_and_validated() {
    let config =
        parse("log_file = logs/server.log\nlog_level = debug\nlog_max_size = 1M\nlog_keep = 3\n")
            .expect("parse");
    let log = config.log.expect("log");
    assert_eq!(log.file.as_deref(), Some("logs/server.log"));
    assert_eq!(log.level, crate::log::Level::Debug);
    assert_eq!(log.max_bytes, 1024 * 1024);
    assert_eq!(log.keep, 3);
    assert!(parse("log_keep = 0\n").is_err());
    assert!(parse("log_keep = 101\n").is_err());
    assert!(parse("log_level = trace\n").is_err());
    assert!(parse("log_max_size = many\n").is_err());
}

#[test]
fn imap_utf8_only_profile_is_parsed_strictly() {
    let utf8_only = parse("imap_utf8_only = true\n").expect("parse");
    assert_eq!(
        utf8_only.imap_profile,
        crate::imap::profile::Profile::Utf8Only
    );
    let standard = parse("imap_utf8_only = false\n").expect("parse");
    assert_eq!(
        standard.imap_profile,
        crate::imap::profile::Profile::Standard
    );
    for value in ["yes", "1", "TRUE", "true extra", ""] {
        let line = format!("imap_utf8_only = {value}\n");
        assert!(parse(&line).is_err(), "{line:?}");
    }
}

#[test]
fn missing_file_is_not_an_error() {
    let path = std::env::temp_dir().join("litterkeep-config-missing.conf");
    let _ = fs::remove_file(&path);
    assert!(load_optional(&path).expect("load").is_none());
}
