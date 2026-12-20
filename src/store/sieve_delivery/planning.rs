//! Подготовка безопасного Sieve delivery plan и его fallback диагностики.

use super::super::{SpecialUse, Store, sieve_diagnostics};
use crate::sieve;
use std::io;

/// Читает active revision и исполняет скрипт без частичной публикации.
pub(super) fn delivery_plan(
    store: &mut Store,
    account: &str,
    headers: &[(String, String)],
    raw: &[u8],
    envelope_from: &str,
    envelope_to: &str,
) -> io::Result<(
    sieve::DeliveryPlan,
    Option<sieve_diagnostics::PendingDiagnostic>,
)> {
    let Some((version, source)) = store.active_sieve_script(account)? else {
        return Ok((implicit_keep(), None));
    };
    let script = sieve::parse(&source).map_err(io::Error::other)?;
    let mut queries = StoreMailboxQueries { store, account };
    match sieve::execute_with_context(
        &script,
        headers,
        raw.len(),
        envelope_from,
        envelope_to,
        Some(raw),
        &mut queries,
    ) {
        Ok(mut plan) => match apply_redirect_policy(&mut plan, headers) {
            Some(error) => Ok(failed_plan(account, version, error)),
            None => Ok((plan, None)),
        },
        Err(error) => Ok(failed_plan(account, version, error)),
    }
}

/// Адаптер Sieve-порта к каталогу папок и metadata владельца Store.
struct StoreMailboxQueries<'a> {
    store: &'a mut Store,
    account: &'a str,
}

impl sieve::MailboxQueries for StoreMailboxQueries<'_> {
    fn mailbox_exists(&mut self, name: &str) -> bool {
        self.store.folder_exists(self.account, name)
    }

    fn mailbox_by_id(&mut self, object_id: &str) -> Option<String> {
        self.store
            .folder_name_by_mailbox_id(self.account, object_id)
    }

    fn mailbox_metadata(&mut self, mailbox: &str, entries: &[String]) -> Vec<(String, Vec<u8>)> {
        if !self.store.folder_exists(self.account, mailbox) {
            return Vec::new();
        }
        self.store
            .mailbox_metadata(self.account, mailbox, entries)
            .unwrap_or_default()
    }

    fn mailbox_attributes(&mut self, mailbox: &str) -> Vec<String> {
        self.store
            .folder_special_use(self.account, mailbox)
            .and_then(SpecialUse::wire_attribute)
            .map(|attribute| vec![attribute.to_owned()])
            .unwrap_or_default()
    }

    fn special_use_mailboxes(&mut self, attribute: &str) -> Vec<String> {
        let Some(wanted) = SpecialUse::parse_attribute(attribute) else {
            return Vec::new();
        };
        match self.store.folders(self.account) {
            Ok(folders) => folders
                .into_iter()
                .filter(|folder| folder.special_use == Some(wanted))
                .map(|folder| folder.name)
                .collect(),
            Err(_) => Vec::new(),
        }
    }
}

/// Превращает runtime error в implicit keep и durable typed diagnostic.
fn failed_plan(
    account: &str,
    script_version: u64,
    error: sieve::ExecutionError,
) -> (
    sieve::DeliveryPlan,
    Option<sieve_diagnostics::PendingDiagnostic>,
) {
    (
        implicit_keep(),
        Some(sieve_diagnostics::PendingDiagnostic {
            account: account.to_owned(),
            script_version,
            error,
        }),
    )
}

/// Проверяет redirect allowlist и ограничивает число последовательных hops.
fn apply_redirect_policy(
    plan: &mut sieve::DeliveryPlan,
    headers: &[(String, String)],
) -> Option<sieve::ExecutionError> {
    let mut canonical = Vec::with_capacity(plan.redirects.len());
    for address in &plan.redirects {
        match crate::redirect_policy::Recipient::parse(address) {
            Ok(recipient) => canonical.push(recipient.canonical()),
            Err(_) => return Some(sieve::ExecutionError::RedirectRouteDenied),
        }
    }
    plan.redirects = canonical;
    match (
        plan.redirects.is_empty(),
        crate::redirect_policy::hop_limit_reached(headers),
    ) {
        (false, true) => Some(sieve::ExecutionError::RedirectLoop),
        _ => None,
    }
}

/// RFC-safe fallback не исполняет частично построенный план после ошибки.
fn implicit_keep() -> sieve::DeliveryPlan {
    sieve::DeliveryPlan {
        keep: true,
        keep_flags: sieve::FlagSet::default(),
        discard: false,
        folders: Vec::new(),
        redirects: Vec::new(),
        vacations: Vec::new(),
        reject: None,
    }
}

/// Извлекает UTF-8 заголовки для Sieve без срыва SMTP при malformed MIME.
pub(super) fn delivery_headers(raw: &[u8]) -> Vec<(String, String)> {
    match crate::mime::header_block::parse(raw) {
        Ok(block) => block
            .fields
            .into_iter()
            .filter_map(|field| {
                String::from_utf8(field.value)
                    .ok()
                    .map(|value| (field.name, value))
            })
            .collect(),
        Err(_) => Vec::new(),
    }
}
