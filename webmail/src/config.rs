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
        _ => {
            return Err(ConfigError::Invalid {
                name: tls_name,
                value: mode,
            });
        }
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
    let bind: SocketAddr = bind_text.parse().map_err(|_| ConfigError::Invalid {
        name: "WEBMAIL_BIND",
        value: bind_text.clone(),
    })?;
    let imap = endpoint(
        &lookup,
        "WEBMAIL_IMAP_ADDR",
        "WEBMAIL_IMAP_TLS",
        "127.0.0.1:143",
    )?;
    let smtp = endpoint(
        &lookup,
        "WEBMAIL_SMTP_ADDR",
        "WEBMAIL_SMTP_TLS",
        "127.0.0.1:25",
    )?;
    let sieve = endpoint(
        &lookup,
        "WEBMAIL_SIEVE_ADDR",
        "WEBMAIL_SIEVE_TLS",
        "127.0.0.1:4190",
    )?;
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
