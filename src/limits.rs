//! Процессные лимиты, устанавливаемые один раз до открытия listener-ов.
//!
//! Значения по умолчанию совпадают с прежними константами, поэтому старые
//! каталоги данных и проверки работают без файла конфигурации.

use std::io;
use std::sync::{OnceLock, PoisonError, RwLock};

/// Прежний предел одного сообщения.
pub const DEFAULT_MAX_MESSAGE_SIZE: u64 = 25 * 1024 * 1024;
/// Прежний общий budget каталога неизменяемых blob-ов.
pub const DEFAULT_BLOB_QUOTA: u64 = 25 * 1024 * 1024;
/// Верхняя граница одного сообщения, защищающая от опечатки в конфигурации.
pub const HARD_MAX_MESSAGE_SIZE: u64 = 1024 * 1024 * 1024;

/// Лимиты, действующие в пределах одного процесса.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Limits {
    pub max_message_size: u64,
    pub blob_quota: u64,
    /// Квота учётной записи без явного значения. Ноль означает отсутствие квоты.
    pub default_account_quota: u64,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            max_message_size: DEFAULT_MAX_MESSAGE_SIZE,
            blob_quota: DEFAULT_BLOB_QUOTA,
            default_account_quota: 0,
        }
    }
}

impl Limits {
    /// Проверяет значения до их установки в процесс.
    pub fn validate(&self) -> io::Result<()> {
        if self.max_message_size == 0 || self.max_message_size > HARD_MAX_MESSAGE_SIZE {
            return Err(invalid("max_message_size is out of range"));
        }
        if self.blob_quota == 0 {
            return Err(invalid("blob_quota must be positive"));
        }
        if self.max_message_size > self.blob_quota {
            return Err(invalid("max_message_size exceeds blob_quota"));
        }
        Ok(())
    }
}

static CURRENT: OnceLock<RwLock<Limits>> = OnceLock::new();

fn slot() -> &'static RwLock<Limits> {
    CURRENT.get_or_init(|| RwLock::new(Limits::default()))
}

/// Возвращает действующие лимиты процесса.
pub fn current() -> Limits {
    *slot().read().unwrap_or_else(PoisonError::into_inner)
}

/// Устанавливает лимиты процесса после проверки значений.
pub fn install(limits: Limits) -> io::Result<()> {
    limits.validate()?;
    *slot().write().unwrap_or_else(PoisonError::into_inner) = limits;
    Ok(())
}

/// Действующий предел одного сообщения в октетах.
pub fn max_message_size() -> u64 {
    current().max_message_size
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_match_previous_constants() {
        let limits = Limits::default();
        assert_eq!(limits.max_message_size, DEFAULT_MAX_MESSAGE_SIZE);
        assert_eq!(limits.blob_quota, DEFAULT_BLOB_QUOTA);
        assert_eq!(limits.default_account_quota, 0);
        assert!(limits.validate().is_ok());
    }

    #[test]
    fn invalid_limits_are_rejected() {
        assert!(
            Limits {
                max_message_size: 0,
                ..Limits::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            Limits {
                blob_quota: 0,
                ..Limits::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            Limits {
                max_message_size: HARD_MAX_MESSAGE_SIZE + 1,
                ..Limits::default()
            }
            .validate()
            .is_err()
        );
        assert!(
            Limits {
                max_message_size: 64 * 1024 * 1024,
                blob_quota: 32 * 1024 * 1024,
                default_account_quota: 0,
            }
            .validate()
            .is_err()
        );
    }

    #[test]
    fn larger_limits_are_accepted() {
        let limits = Limits {
            max_message_size: 64 * 1024 * 1024,
            blob_quota: 20 * 1024 * 1024 * 1024,
            default_account_quota: 1024 * 1024 * 1024,
        };
        assert!(limits.validate().is_ok());
    }
}
