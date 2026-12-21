use super::*;
use std::collections::HashMap;
use std::io;

const TEST_CA_PEM: &str = "-----BEGIN CERTIFICATE-----
MIIBXjCCAQSgAwIBAgIUZ0u0pQT0IMEgsj7nps91u566Lx4wCgYIKoZIzj0EAwIw
GjEYMBYGA1UEAwwPd2VibWFpbCB0ZXN0IGNhMCAXDTIwMDEwMTAwMDAwMFoYDzIw
OTkxMjEyMDAwMDAwWjAaMRgwFgYDVQQDDA93ZWJtYWlsIHRlc3QgY2EwWTATBgcq
hkjOPQIBBggqhkjOPQMBBwNCAATHfVt8HXktvicf3L+RatYyEoT+9UQNdzDfmxaU
cDpEgn1XjjXff/4k79W6UJ2AvOO7bICa2mRJXQAKkVIPC3uVoyYwJDASBgNVHRMB
Af8ECDAGAQH/AgEAMA4GA1UdDwEB/wQEAwIChDAKBggqhkjOPQQDAgNIADBFAiA1
pyrxp8R8PJTrzOF3xYV7u5nzQwmay8EQLwvID2qQlAIhAM3oa/3eiwovXbF2HWwr
gbXwnm9/1/mQ/VfoG383h3lM
-----END CERTIFICATE-----
";

fn lookup(values: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let map: HashMap<String, String> = values
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
    move |name| map.get(name).cloned()
}

fn ca_der() -> Vec<u8> {
    litterkeep_server::tls::ca_certificates(TEST_CA_PEM.as_bytes())
        .expect("test ca")
        .remove(0)
}

fn read_ca(_path: &Path) -> io::Result<Vec<u8>> {
    Ok(TEST_CA_PEM.as_bytes().to_vec())
}

fn read_bytes(bytes: Vec<u8>) -> impl Fn(&Path) -> io::Result<Vec<u8>> {
    move |_path| Ok(bytes.clone())
}

#[test]
fn defaults_are_loopback_with_starttls() {
    let config = from_lookup(lookup(&[]), read_ca).expect("config");
    assert_eq!(config.bind, "127.0.0.1:8080".parse().expect("address"));
    assert_eq!(config.imap.address, "127.0.0.1:143");
    assert_eq!(config.imap.tls, TlsMode::StartTls);
    assert_eq!(config.smtp.address, "127.0.0.1:25");
    assert_eq!(config.sieve.address, "127.0.0.1:4190");
    assert_eq!(config.timeouts.connect, Duration::from_secs(10));
    assert_eq!(config.timeouts.read, Duration::from_secs(60));
    assert_eq!(config.session_ttl, Duration::from_secs(28800));
    assert_eq!(config.max_body_bytes, 26_214_400);
    assert_eq!(config.ca_der, vec![ca_der()]);
}

#[test]
fn overrides_are_applied() {
    let config = from_lookup(
        lookup(&[
            ("WEBMAIL_BIND", "0.0.0.0:9000"),
            ("WEBMAIL_IMAP_ADDR", "mail.test:993"),
            ("WEBMAIL_IMAP_TLS", "implicit"),
            ("WEBMAIL_SMTP_ADDR", "mail.test:465"),
            ("WEBMAIL_SMTP_TLS", "implicit"),
            ("WEBMAIL_SERVER_NAME", "mail.test"),
            ("WEBMAIL_STATIC_DIR", "/srv/webmail"),
            ("WEBMAIL_SESSION_TTL_SECS", "600"),
            ("WEBMAIL_MAX_BODY_BYTES", "1024"),
        ]),
        read_ca,
    )
    .expect("config");
    assert_eq!(config.bind, "0.0.0.0:9000".parse().expect("address"));
    assert_eq!(config.imap.tls, TlsMode::Implicit);
    assert_eq!(config.smtp.address, "mail.test:465");
    assert_eq!(config.server_name, "mail.test");
    assert_eq!(config.static_dir, PathBuf::from("/srv/webmail"));
    assert_eq!(config.session_ttl, Duration::from_secs(600));
    assert_eq!(config.max_body_bytes, 1024);
}

#[test]
fn pem_ca_certificate_is_loaded() {
    let config = from_lookup(lookup(&[]), read_ca).expect("config");
    assert_eq!(config.ca_der, vec![ca_der()]);
}

#[test]
fn pem_ca_bundle_loads_every_certificate() {
    let bundle = format!("{TEST_CA_PEM}{TEST_CA_PEM}");
    let config = from_lookup(lookup(&[]), read_bytes(bundle.into_bytes())).expect("config");
    assert_eq!(config.ca_der, vec![ca_der(), ca_der()]);
}

#[test]
fn der_ca_certificate_is_loaded() {
    let config = from_lookup(lookup(&[]), read_bytes(ca_der())).expect("config");
    assert_eq!(config.ca_der, vec![ca_der()]);
}

#[test]
fn malformed_ca_files_are_rejected() {
    let rejected = [
        Vec::new(),
        b"not a certificate".to_vec(),
        b"-----BEGIN PRIVATE KEY-----\nYQ==\n-----END PRIVATE KEY-----\n".to_vec(),
        b"-----BEGIN CERTIFICATE-----\nYQ==\n".to_vec(),
        b"-----BEGIN CERTIFICATE-----\n!!!\n-----END CERTIFICATE-----\n".to_vec(),
        b"-----BEGIN CERTIFICATE-----\nYQ==\n-----END CERTIFICATE-----\n".to_vec(),
    ];
    for bytes in rejected {
        let error = from_lookup(lookup(&[]), read_bytes(bytes)).expect_err("bad ca");
        assert!(matches!(
            error,
            ConfigError::Invalid {
                name: "WEBMAIL_CA_PATH",
                ..
            }
        ));
    }
}

#[test]
fn invalid_bind_is_reported_with_the_variable_name() {
    let error = from_lookup(lookup(&[("WEBMAIL_BIND", "not-an-address")]), read_ca)
        .expect_err("invalid bind");
    assert!(matches!(
        error,
        ConfigError::Invalid {
            name: "WEBMAIL_BIND",
            ..
        }
    ));
}

#[test]
fn invalid_tls_mode_is_reported() {
    let error =
        from_lookup(lookup(&[("WEBMAIL_SMTP_TLS", "maybe")]), read_ca).expect_err("invalid mode");
    assert!(matches!(
        error,
        ConfigError::Invalid {
            name: "WEBMAIL_SMTP_TLS",
            ..
        }
    ));
}

#[test]
fn unreadable_ca_is_an_io_error() {
    let error = from_lookup(lookup(&[]), |_path| {
        Err(io::Error::new(io::ErrorKind::NotFound, "no ca"))
    })
    .expect_err("ca");
    assert!(matches!(error, ConfigError::Io(_)));
}
