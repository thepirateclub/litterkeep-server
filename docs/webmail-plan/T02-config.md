# Task T2: Configuration

Part of the webmail implementation plan. Read [README.md](README.md) first: it holds the global constraints, the shared contract, the JSON shapes and the server facts.

**Files:**
- Create: `webmail/src/config.rs`, `webmail/src/config_tests.rs`
- Modify: `webmail/src/lib.rs`, `webmail/src/main.rs`

**Interfaces:**
- Consumes: `litterkeep_webmail::api::router()` from T1.
- Produces: `config::{TlsMode, Endpoint, Timeouts, Config, ConfigError, from_lookup, from_env}` as in the shared contract.

- [ ] **Step 1: Write the failing tests**

Create `webmail/src/config_tests.rs`:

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

fn read_ca(_path: &Path) -> io::Result<Vec<u8>> {
    Ok(vec![1, 2, 3])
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
    assert_eq!(config.ca_der, vec![1, 2, 3]);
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

- [ ] **Step 2: Run the tests to verify they fail**

Add `pub mod config;` to `webmail/src/lib.rs` and `#[cfg(test)] #[path = "config_tests.rs"] mod config_tests;` to `webmail/src/config.rs`, then create `webmail/src/config.rs` with only the module declaration.

Run: `cargo test --locked -p litterkeep-webmail --lib config`
Expected: FAIL, unresolved names `from_lookup`, `TlsMode`, `Config`.

- [ ] **Step 3: Write the implementation**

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
    pub ca_der: Vec<u8>,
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
    let ca_der = read_ca(&ca_path).map_err(ConfigError::Io)?;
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

- [ ] **Step 4: Use the configuration in the binary**

Replace the bind parsing in `webmail/src/main.rs`:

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

- [ ] **Step 5: Run the tests and the gate**

Run: `cargo test --locked -p litterkeep-webmail --lib` - Expected: PASS, 6 tests.
Run: `cargo fmt --all`, `cargo fmt --all -- --check`, `cargo clippy --locked -p litterkeep-webmail --all-targets -- -D warnings`.

- [ ] **Step 6: Commit**

```powershell
git add webmail
git commit -m "feat: add webmail configuration"
```
