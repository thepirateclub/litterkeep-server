//! Процессный профиль IMAP: обычный или строгий UTF8=ONLY по RFC 9755.

use std::sync::{OnceLock, PoisonError, RwLock};

/// Режим, который сервер объявляет в CAPABILITY для всех IMAP-сессий.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum Profile {
    /// IMAP4rev1, IMAP4rev2 и UTF8=ACCEPT.
    #[default]
    Standard,
    /// Только IMAP4rev1 и UTF8=ONLY; IMAP4rev2 не объявляется.
    Utf8Only,
}

impl Profile {
    /// Сообщает, требует ли профиль UTF-8 от каждого клиента.
    pub fn is_utf8_only(self) -> bool {
        matches!(self, Self::Utf8Only)
    }

    /// Токен UTF-8 capability; UTF8=ACCEPT и UTF8=ONLY взаимоисключающие.
    pub fn utf8_capability(self) -> &'static str {
        match self {
            Self::Standard => "UTF8=ACCEPT",
            Self::Utf8Only => "UTF8=ONLY",
        }
    }

    /// IMAP4rev2 объявляется только в стандартном профиле.
    pub fn advertises_rev2(self) -> bool {
        matches!(self, Self::Standard)
    }
}

static CURRENT: OnceLock<RwLock<Profile>> = OnceLock::new();

fn slot() -> &'static RwLock<Profile> {
    CURRENT.get_or_init(|| RwLock::new(Profile::default()))
}

/// Возвращает профиль, установленный из server.conf до открытия listener-ов.
pub fn current() -> Profile {
    *slot().read().unwrap_or_else(PoisonError::into_inner)
}

/// Устанавливает профиль после разбора конфигурации.
pub fn install(profile: Profile) {
    *slot().write().unwrap_or_else(PoisonError::into_inner) = profile;
}

#[cfg(test)]
#[path = "profile_tests.rs"]
mod tests;
