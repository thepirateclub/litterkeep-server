//! Режим входящего MX-приёма процесса.
//!
//! Включается только бинарной командой `serve-mx`: listener принимает почту
//! для локальных получателей без AUTH и не релеит чужие домены.

use std::sync::{OnceLock, PoisonError, RwLock};

static CURRENT: OnceLock<RwLock<bool>> = OnceLock::new();

fn slot() -> &'static RwLock<bool> {
    CURRENT.get_or_init(|| RwLock::new(false))
}

/// Устанавливает режим входящего приёма до открытия listener-а.
pub fn install(inbound: bool) {
    *slot().write().unwrap_or_else(PoisonError::into_inner) = inbound;
}

/// Сообщает, что процесс работает как входящий MX.
pub fn enabled() -> bool {
    *slot().read().unwrap_or_else(PoisonError::into_inner)
}
