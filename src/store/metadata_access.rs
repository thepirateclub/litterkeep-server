//! Store facade для RFC 5464 metadata entries одного mailbox.

use super::{Store, metadata};
use std::io;

impl Store {
    /// Возвращает значения запрошенных entry в порядке запроса.
    pub fn mailbox_metadata(
        &mut self,
        account: &str,
        mailbox: &str,
        entries: &[String],
    ) -> io::Result<Vec<(String, Vec<u8>)>> {
        self.ensure_writable()?;
        let name = crate::unicode::nfc::normalize(mailbox);
        self.metadata.get(account, &name, entries)
    }

    /// Записывает или удаляет entry; None означает удаление по RFC 5464.
    ///
    /// Все имена и значения проверяются до первой записи, поэтому отказ
    /// не оставляет частично применённый набор и не отравляет writer.
    pub fn set_mailbox_metadata(
        &mut self,
        account: &str,
        mailbox: &str,
        changes: &[(String, Option<Vec<u8>>)],
    ) -> io::Result<()> {
        self.ensure_writable()?;
        let name = crate::unicode::nfc::normalize(mailbox);
        for (entry, value) in changes {
            metadata::validate_entry(entry)?;
            if value
                .as_ref()
                .is_some_and(|bytes| bytes.len() > metadata::MAX_VALUE_LENGTH)
            {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "metadata value is too long",
                ));
            }
        }
        for (entry, value) in changes {
            self.metadata.set(account, &name, entry, value.as_deref())?;
        }
        Ok(())
    }
}
