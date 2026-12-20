//! Карантинная доставка: письмо попадает только в Junk без исполнения Sieve.
//!
//! Карантин не запускает скрипт владельца и не создаёт redirect или vacation:
//! решение фильтра уже принято, а Sieve не должен иметь возможность отменить
//! его. Получатели карантина не получают SUCCESS DSN.

use super::{Store, append::SieveAppend};
use std::collections::HashSet;
use std::io;

/// Папка карантина по умолчанию из стандартного набора special-use.
const QUARANTINE_FOLDER: &str = "Junk";

impl Store {
    /// Публикует сообщение в Junk каждого уникального получателя одной транзакцией.
    pub fn deliver_quarantine_many(
        &mut self,
        accounts: &[String],
        envelope_sender: &str,
        envelope_recipients: &[String],
        raw: &[u8],
        smtp_dsn: Option<&crate::smtp::DsnEnvelope>,
    ) -> io::Result<u64> {
        if accounts.len() != envelope_recipients.len() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "recipient envelope count mismatch",
            ));
        }
        if !accounts
            .iter()
            .zip(envelope_recipients)
            .all(|(account, address)| {
                crate::local_route::local_recipient(address).as_deref() == Some(account)
            })
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "recipient envelope does not match local mailbox",
            ));
        }
        if let Some(envelope) = smtp_dsn
            && !super::sieve_delivery::smtp_dsn_validation::matches(
                envelope,
                envelope_sender,
                envelope_recipients,
            )
        {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "DSN envelope does not match SMTP transaction",
            ));
        }
        let mut mailboxes = Vec::new();
        let mut seen = HashSet::with_capacity(accounts.len());
        for account in accounts {
            if seen.insert(account.as_str()) {
                mailboxes.push(self.resolve_folder(account, QUARANTINE_FOLDER)?);
            }
        }
        self.append_many_with_sieve_and_success(SieveAppend {
            mailboxes: &mailboxes,
            raw,
            outbound: &[],
            diagnostics: &[],
            smtp_dsn,
            outbound_origins: &[],
            dsn_success_recipient_indices: &[],
            mailbox_metadata: &[],
        })
    }
}
