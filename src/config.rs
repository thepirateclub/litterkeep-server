//! Строгий разбор файла конфигурации сервера.
//!
//! Формат: строки `key = value`, комментарии с `#`, пустые строки
//! игнорируются. Неизвестный или повторный ключ отвергается целиком, чтобы
//! опечатка не превращалась в молчаливо применённое значение по умолчанию.

use crate::abuse::AbuseConfig;
use crate::limits::Limits;
use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::Path;
use std::time::Duration;

/// Имя файла конфигурации внутри каталога данных.
pub const CONFIG_FILE_NAME: &str = "server.conf";
/// Переменная окружения, переопределяющая путь к файлу конфигурации.
pub const CONFIG_ENV: &str = "LITTERKEEP_CONFIG";
const MAX_CONFIG_BYTES: usize = 64 * 1024;

/// Параметры DKIM-подписи исходящих сообщений.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DkimConfig {
    /// Путь к PEM-ключу: абсолютный либо относительно каталога данных.
    pub key_path: String,
    pub selector: String,
    pub domain: String,
}

/// Параметры протокола хуков v1.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HooksConfig {
    /// Путь к Unix-сокету фильтра: абсолютный либо относительно каталога данных.
    pub socket: String,
    /// Таймаут одного обмена в миллисекундах.
    pub timeout_ms: u64,
}

/// Пути к PEM или DER материалу TLS для listener-ов и горячей ротации.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TlsConfig {
    /// Путь к цепочке сертификатов: абсолютный либо относительно каталога данных.
    pub certificate: String,
    /// Путь к закрытому ключу: абсолютный либо относительно каталога данных.
    pub key: String,
}

/// Политика структурного журнала процесса.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LogSettings {
    /// Путь к файлу журнала; None означает вывод в stderr.
    pub file: Option<String>,
    pub level: crate::log::Level,
    pub max_bytes: u64,
    pub keep: usize,
}

/// Разобранная конфигурация процесса.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Config {
    pub limits: Limits,
    pub abuse: AbuseConfig,
    pub dkim: Option<DkimConfig>,
    pub hooks: Option<HooksConfig>,
    pub tls: Option<TlsConfig>,
    pub log: Option<LogSettings>,
}

/// Читает файл конфигурации, если он существует.
pub fn load_optional(path: &Path) -> io::Result<Option<Config>> {
    match fs::read(path) {
        Ok(bytes) => {
            if bytes.len() > MAX_CONFIG_BYTES {
                return Err(invalid("configuration file is too large"));
            }
            let text = std::str::from_utf8(&bytes)
                .map_err(|_| invalid("configuration file is not utf8"))?;
            parse(text).map(Some)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error),
    }
}

/// Разбирает текст конфигурации.
pub fn parse(text: &str) -> io::Result<Config> {
    let mut config = Config::default();
    let mut seen = BTreeSet::new();
    let mut dkim_key = None;
    let mut dkim_selector = None;
    let mut dkim_domain = None;
    let mut hook_socket = None;
    let mut hook_timeout = None;
    let mut tls_certificate = None;
    let mut tls_key = None;
    let mut log_file = None;
    let mut log_level = None;
    let mut log_max_size = None;
    let mut log_keep = None;
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            return Err(invalid_at(index, "line is not key = value"));
        };
        let key = key.trim();
        let value = value.trim();
        if !seen.insert(key.to_owned()) {
            return Err(invalid_at(index, "duplicate key"));
        }
        match key {
            "max_message_size" => config.limits.max_message_size = size(value, index)?,
            "blob_quota" => config.limits.blob_quota = size(value, index)?,
            "default_account_quota" => config.limits.default_account_quota = size(value, index)?,
            "max_sessions" => {
                config.abuse.max_sessions = bounded(value, index, crate::abuse::MAX_SESSIONS)?
            }
            "max_sessions_per_ip" => {
                config.abuse.max_sessions_per_ip =
                    bounded(value, index, crate::abuse::MAX_SESSIONS_PER_IP)?
            }
            "connection_rate_limit" => {
                config.abuse.connection_rate_limit =
                    bounded(value, index, crate::abuse::MAX_CONNECTION_RATE_LIMIT)?
            }
            "connection_rate_window_seconds" => {
                config.abuse.connection_rate_window =
                    seconds(value, index, crate::abuse::MAX_WINDOW_SECONDS)?
            }
            "auth_failure_limit" => {
                config.abuse.auth_failure_limit =
                    bounded(value, index, crate::abuse::MAX_AUTH_FAILURE_LIMIT)?
            }
            "auth_failure_window_seconds" => {
                config.abuse.auth_failure_window =
                    seconds(value, index, crate::abuse::MAX_WINDOW_SECONDS)?
            }
            "auth_block_seconds" => {
                config.abuse.auth_block_duration =
                    seconds(value, index, crate::abuse::MAX_BLOCK_SECONDS)?
            }
            "dkim_key" => dkim_key = Some(word(value, index)?),
            "dkim_selector" => dkim_selector = Some(word(value, index)?),
            "dkim_domain" => dkim_domain = Some(word(value, index)?),
            "hook_socket" => hook_socket = Some(word(value, index)?),
            "hook_timeout_ms" => hook_timeout = Some(milliseconds(value, index)?),
            "tls_certificate" => tls_certificate = Some(word(value, index)?),
            "tls_key" => tls_key = Some(word(value, index)?),
            "log_file" => log_file = Some(word(value, index)?),
            "log_level" => {
                log_level = Some(
                    crate::log::Level::parse(value)
                        .ok_or_else(|| invalid_at(index, "value is not a log level"))?,
                )
            }
            "log_max_size" => log_max_size = Some(size(value, index)?),
            "log_keep" => log_keep = Some(count(value, index)?),
            _ => return Err(invalid_at(index, "unknown key")),
        }
    }
    config.dkim = match (dkim_key, dkim_selector, dkim_domain) {
        (None, None, None) => None,
        (Some(key_path), Some(selector), Some(domain)) => Some(DkimConfig {
            key_path,
            selector,
            domain,
        }),
        _ => {
            return Err(invalid(
                "dkim_key, dkim_selector and dkim_domain must be set together",
            ));
        }
    };
    config.hooks = match (hook_socket, hook_timeout) {
        (None, None) => None,
        (Some(socket), timeout) => Some(HooksConfig {
            socket,
            timeout_ms: timeout.unwrap_or(crate::hooks::DEFAULT_TIMEOUT_MS),
        }),
        (None, Some(_)) => {
            return Err(invalid("hook_timeout_ms requires hook_socket"));
        }
    };
    config.tls = match (tls_certificate, tls_key) {
        (None, None) => None,
        (Some(certificate), Some(key)) => Some(TlsConfig { certificate, key }),
        _ => {
            return Err(invalid("tls_certificate and tls_key must be set together"));
        }
    };
    config.log = match (log_file, log_level, log_max_size, log_keep) {
        (None, None, None, None) => None,
        (file, level, max_size, keep) => Some(LogSettings {
            file,
            level: level.unwrap_or(crate::log::Level::Info),
            max_bytes: max_size.unwrap_or(16 * 1024 * 1024),
            keep: keep.unwrap_or(5),
        }),
    };
    config.limits.validate()?;
    config.abuse.validate()?;
    Ok(config)
}

/// Разбирает размер в октетах с необязательным двоичным суффиксом.
fn size(value: &str, index: usize) -> io::Result<u64> {
    let trimmed = value.trim();
    let (digits, multiplier) = match trimmed.chars().last() {
        Some('k') | Some('K') => (&trimmed[..trimmed.len() - 1], 1024_u64),
        Some('m') | Some('M') => (&trimmed[..trimmed.len() - 1], 1024_u64 * 1024),
        Some('g') | Some('G') => (&trimmed[..trimmed.len() - 1], 1024_u64 * 1024 * 1024),
        _ => (trimmed, 1),
    };
    digits
        .trim()
        .parse::<u64>()
        .ok()
        .and_then(|value| value.checked_mul(multiplier))
        .ok_or_else(|| invalid_at(index, "value is not a byte size"))
}

/// Разбирает длительность в миллисекундах.
fn milliseconds(value: &str, index: usize) -> io::Result<u64> {
    value
        .trim()
        .parse::<u64>()
        .ok()
        .filter(|value| *value > 0 && *value <= crate::hooks::MAX_TIMEOUT_MS)
        .ok_or_else(|| invalid_at(index, "value is not a duration in milliseconds"))
}

/// Разбирает целое положительное значение в заданной верхней границе.
fn bounded(value: &str, index: usize, max: usize) -> io::Result<usize> {
    value
        .trim()
        .parse::<usize>()
        .ok()
        .filter(|value| (1..=max).contains(value))
        .ok_or_else(|| invalid_at(index, "value is out of range"))
}

/// Разбирает длительность в секундах в заданной верхней границе.
fn seconds(value: &str, index: usize, max: u64) -> io::Result<Duration> {
    value
        .trim()
        .parse::<u64>()
        .ok()
        .filter(|value| *value > 0 && *value <= max)
        .map(Duration::from_secs)
        .ok_or_else(|| invalid_at(index, "value is not a duration in seconds"))
}

/// Разбирает число поколений ротации журнала в допустимых границах.
fn count(value: &str, index: usize) -> io::Result<usize> {
    value
        .trim()
        .parse::<usize>()
        .ok()
        .filter(|value| (1..=100).contains(value))
        .ok_or_else(|| invalid_at(index, "value is not a rotation count"))
}

/// Принимает непробельное значение конфигурации.
fn word(value: &str, index: usize) -> io::Result<String> {
    match value.is_empty() || value.chars().any(char::is_whitespace) {
        true => Err(invalid_at(index, "value must be a single word")),
        false => Ok(value.to_owned()),
    }
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn invalid_at(index: usize, message: &'static str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("configuration line {}: {message}", index + 1),
    )
}

#[cfg(test)]
mod tests {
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
        let config =
            parse("tls_certificate = tls/cert.pem\ntls_key = tls/key.pem\n").expect("parse");
        let tls = config.tls.expect("tls");
        assert_eq!(tls.certificate, "tls/cert.pem");
        assert_eq!(tls.key, "tls/key.pem");
        assert!(parse("tls_certificate = tls/cert.pem\n").is_err());
        assert!(parse("tls_key = tls/key.pem\n").is_err());
    }

    #[test]
    fn log_settings_are_parsed_and_validated() {
        let config = parse(
            "log_file = logs/server.log\nlog_level = debug\nlog_max_size = 1M\nlog_keep = 3\n",
        )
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
    fn missing_file_is_not_an_error() {
        let path = std::env::temp_dir().join("litterkeep-config-missing.conf");
        let _ = fs::remove_file(&path);
        assert!(load_optional(&path).expect("load").is_none());
    }
}
