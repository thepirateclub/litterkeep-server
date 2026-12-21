# Задача T2: Конфигурация

Часть плана реализации веб-почты. Сначала прочитайте [README.md](README.md): в нём изложены глобальные ограничения, общий контракт, формы JSON и факты о сервере.

**Файлы:**
- Создать: `webmail/src/config.rs`, `webmail/src/config_tests.rs`
- Изменить: `webmail/src/lib.rs`, `webmail/src/main.rs`

**Интерфейсы:**
- Использует: `litterkeep_webmail::api::router()` из T1.
- Предоставляет: `config::{TlsMode, Endpoint, Timeouts, Config, ConfigError, from_lookup, from_env}` как в общем контракте.

- [ ] **Шаг 1: Написать падающие тесты**

Создайте `webmail/src/config_tests.rs`:

```rust
use super::*;
use std::collections::HashMap;
use std::io;

fn lookup(values: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let map: HashMap<String, String> = values
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
    move |name| map.get(name).cloned()
}

const TEST_CA_PEM: &str = "-----BEGIN CERTIFICATE-----\nMIIBXjCCAQSgAwIBAgIUZ0u0pQT0IMEgsj7nps91u566Lx4wCgYIKoZIzj0EAwIw\nGjEYMBYGA1UEAwwPd2VibWFpbCB0ZXN0IGNhMCAXDTIwMDEwMTAwMDAwMFoYDzIw\nOTkxMjEyMDAwMDAwWjAaMRgwFgYDVQQDDA93ZWJtYWlsIHRlc3QgY2EwWTATBgcq\nhkjOPQIBBggqhkjOPQMBBwNCAATHfVt8HXktvicf3L+RatYyEoT+9UQNdzDfmxaU\ncDpEgn1XjjXff/4k79W6UJ2AvOO7bICa2mRJXQAKkVIPC3uVoyYwJDASBgNVHRMB\nAf8ECDAGAQH/AgEAMA4GA1UdDwEB/wQEAwIChDAKBggqhkjOPQQDAgNIADBFAiA1\npyrxp8R8PJTrzOF3xYV7u5nzQwmay8EQLwvID2qQlAIhAM3oa/3eiwovXbF2HWwr\ngbXwnm9/1/mQ/VfoG383h3lM\n-----END CERTIFICATE-----\n";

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
    assert!(matches!(error, ConfigError::Invalid { name: "WEBMAIL_BIND", .. }));
}

#[test]
fn invalid_tls_mode_is_reported() {
    let error = from_lookup(lookup(&[("WEBMAIL_SMTP_TLS", "maybe")]), read_ca)
        .expect_err("invalid mode");
    assert!(matches!(error, ConfigError::Invalid { name: "WEBMAIL_SMTP_TLS", .. }));
}

#[test]
fn unreadable_ca_is_an_io_error() {
    let error = from_lookup(lookup(&[]), |_path| {
        Err(io::Error::new(io::ErrorKind::NotFound, "no ca"))
    })
    .expect_err("ca");
    assert!(matches!(error, ConfigError::Io(_)));
}
```

- [ ] **Шаг 2: Запустить тесты и убедиться, что они падают**

Добавьте `pub mod config;` в `webmail/src/lib.rs` и `#[cfg(test)] #[path = "config_tests.rs"] mod config_tests;` в `webmail/src/config.rs`, затем создайте `webmail/src/config.rs` только с объявлением модуля.

Запуск: `cargo test --locked -p litterkeep-webmail --lib config`
Ожидается: FAIL, неразрешённые имена `from_lookup`, `TlsMode`, `Config`.

- [ ] **Шаг 3: Написать реализацию**

```rust
//! Конфигурация веб-почты: переменные окружения через подставляемый lookup.

use std::io;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

/// Защита соединения с почтовым сервером.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TlsMode {
    StartTls,
    Implicit,
}

/// Адрес и режим TLS одного протокола.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Endpoint {
    pub address: String,
    pub tls: TlsMode,
}

/// Таймауты сокета.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Timeouts {
    pub connect: Duration,
    pub read: Duration,
    pub write: Duration,
}

/// Полная конфигурация процесса.
#[derive(Clone, Debug)]
pub struct Config {
    pub bind: SocketAddr,
    pub imap: Endpoint,
    pub smtp: Endpoint,
    pub sieve: Endpoint,
    pub server_name: String,
    pub ca_der: Vec<Vec<u8>>,
    pub static_dir: PathBuf,
    pub session_ttl: Duration,
    pub max_body_bytes: usize,
    pub timeouts: Timeouts,
}

/// Ошибка разбора конфигурации.
#[derive(Debug)]
pub enum ConfigError {
    Missing(&'static str),
    Invalid { name: &'static str, value: String },
    Io(io::Error),
}

fn text<S: Fn(&str) -> Option<String>>(lookup: &S, name: &str, default: &str) -> String {
    lookup(name).unwrap_or_else(|| default.to_owned())
}

fn endpoint<S: Fn(&str) -> Option<String>>(
    lookup: &S,
    address_name: &'static str,
    tls_name: &'static str,
    default_address: &str,
) -> Result<Endpoint, ConfigError> {
    let address = text(lookup, address_name, default_address);
    let mode = text(lookup, tls_name, "starttls");
    let tls = match mode.as_str() {
        "starttls" => TlsMode::StartTls,
        "implicit" => TlsMode::Implicit,
        _ => return Err(ConfigError::Invalid { name: tls_name, value: mode }),
    };
    Ok(Endpoint { address, tls })
}

fn invalid_ca(error: impl ToString) -> ConfigError {
    ConfigError::Invalid {
        name: "WEBMAIL_CA_PATH",
        value: error.to_string(),
    }
}

fn number<S: Fn(&str) -> Option<String>>(
    lookup: &S,
    name: &'static str,
    default: u64,
) -> Result<u64, ConfigError> {
    match lookup(name) {
        None => Ok(default),
        Some(value) => value
            .parse()
            .map_err(|_| ConfigError::Invalid { name, value }),
    }
}

/// Собирает конфигурацию из lookup и читает CA через переданную функцию.
pub fn from_lookup<S, R>(lookup: S, read_ca: R) -> Result<Config, ConfigError>
where
    S: Fn(&str) -> Option<String>,
    R: Fn(&Path) -> io::Result<Vec<u8>>,
{
    let bind_text = text(&lookup, "WEBMAIL_BIND", "127.0.0.1:8080");
    let bind: SocketAddr = bind_text
        .parse()
        .map_err(|_| ConfigError::Invalid { name: "WEBMAIL_BIND", value: bind_text.clone() })?;
    let imap = endpoint(&lookup, "WEBMAIL_IMAP_ADDR", "WEBMAIL_IMAP_TLS", "127.0.0.1:143")?;
    let smtp = endpoint(&lookup, "WEBMAIL_SMTP_ADDR", "WEBMAIL_SMTP_TLS", "127.0.0.1:25")?;
    let sieve = endpoint(&lookup, "WEBMAIL_SIEVE_ADDR", "WEBMAIL_SIEVE_TLS", "127.0.0.1:4190")?;
    let server_name = text(&lookup, "WEBMAIL_SERVER_NAME", "mail.litterkeep.test");
    let ca_path = PathBuf::from(text(&lookup, "WEBMAIL_CA_PATH", "ca.pem"));
    let ca_file = read_ca(&ca_path).map_err(ConfigError::Io)?;
    let ca_der = litterkeep_server::tls::ca_certificates(&ca_file).map_err(invalid_ca)?;
    litterkeep_server::outbound_tls::client_config_with_roots(&ca_der).map_err(invalid_ca)?;
    let static_dir = PathBuf::from(text(&lookup, "WEBMAIL_STATIC_DIR", "webmail-ui/dist"));
    let session_ttl = Duration::from_secs(number(&lookup, "WEBMAIL_SESSION_TTL_SECS", 28_800)?);
    let max_body_bytes = number(&lookup, "WEBMAIL_MAX_BODY_BYTES", 26_214_400)? as usize;
    Ok(Config {
        bind,
        imap,
        smtp,
        sieve,
        server_name,
        ca_der,
        static_dir,
        session_ttl,
        max_body_bytes,
        timeouts: Timeouts {
            connect: Duration::from_secs(10),
            read: Duration::from_secs(60),
            write: Duration::from_secs(60),
        },
    })
}

/// Читает конфигурацию из окружения процесса.
pub fn from_env() -> Result<Config, ConfigError> {
    from_lookup(|name| std::env::var(name).ok(), |path| std::fs::read(path))
}

#[cfg(test)]
#[path = "config_tests.rs"]
mod config_tests;
```

- [ ] **Шаг 4: Использовать конфигурацию в исполняемом файле**

Замените разбор адреса привязки в `webmail/src/main.rs`:

```rust
use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    let config = match litterkeep_webmail::config::from_env() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("litterkeep-webmail: configuration error: {error:?}");
            return ExitCode::FAILURE;
        }
    };
    let listener = match tokio::net::TcpListener::bind(config.bind).await {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("litterkeep-webmail: cannot bind {}: {error}", config.bind);
            return ExitCode::FAILURE;
        }
    };
    if let Err(error) = axum::serve(listener, litterkeep_webmail::api::router()).await {
        eprintln!("litterkeep-webmail: server stopped: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
```

- [ ] **Шаг 5: Запустить тесты и проверки**

Запуск: `cargo test --locked -p litterkeep-webmail --lib` - Ожидается: PASS, 6 тестов.
Запуск: `cargo fmt --all`, `cargo fmt --all -- --check`, `cargo clippy --locked -p litterkeep-webmail --all-targets -- -D warnings`.

- [ ] **Шаг 6: Коммит**

```powershell
git add webmail
git commit -m "feat: add webmail configuration"
```
