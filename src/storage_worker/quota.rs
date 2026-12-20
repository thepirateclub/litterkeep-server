//! Проверка персональной квоты до публикации сообщения.
//!
//! Квота применяется к владельцу ящика. Явная квота записи реестра важнее
//! значения по умолчанию из конфигурации процесса.

use crate::accounts::Accounts;
use crate::store::Store;
use std::io;

/// Возвращает действующую квоту ключа владельца в октетах.
pub(super) fn account_quota(accounts: &Accounts, key: &str) -> u64 {
    let explicit = accounts
        .registry()
        .account_by_key(key)
        .map(|account| account.quota_bytes)
        .unwrap_or(0);
    match explicit {
        0 => crate::limits::current().default_account_quota,
        value => value,
    }
}

/// Собирает отчёт одного quota root; None означает отсутствие настроенной квоты.
pub(super) fn report(
    store: &mut Store,
    accounts: &Accounts,
    key: &str,
) -> io::Result<Option<super::message::QuotaReport>> {
    let limit_bytes = account_quota(accounts, key);
    if limit_bytes == 0 {
        return Ok(None);
    }
    Ok(Some(super::message::QuotaReport {
        usage_bytes: store.account_usage(key)?,
        limit_bytes,
    }))
}

/// Отказывает до публикации, если сообщение не помещается в квоту владельца.
pub(super) fn ensure_account_quota(
    store: &mut Store,
    accounts: &Accounts,
    key: &str,
    incoming: u64,
) -> io::Result<()> {
    let quota = account_quota(accounts, key);
    if quota == 0 {
        return Ok(());
    }
    let usage = store.account_usage(key)?;
    match usage.checked_add(incoming) {
        Some(total) if total <= quota => Ok(()),
        Some(_) | None => Err(io::Error::new(
            io::ErrorKind::StorageFull,
            "account quota exceeded",
        )),
    }
}
