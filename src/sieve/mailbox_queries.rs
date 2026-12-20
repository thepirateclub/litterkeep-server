//! Порт доступа Sieve к каталогу папок и mailbox metadata владельца Store.

/// Запросы состояния mailstore, разрешённые RFC 5490 tests.
pub trait MailboxQueries {
    /// RFC 5490 `mailboxexists`: папка существует в каталоге владельца.
    fn mailbox_exists(&mut self, name: &str) -> bool;

    /// RFC 5490 `metadata`: значения существующих аннотаций указанного ящика.
    fn mailbox_metadata(&mut self, mailbox: &str, entries: &[String]) -> Vec<(String, Vec<u8>)>;
}

/// Пустой порт для автономного исполнения без владельца mailstore.
#[derive(Debug, Default)]
pub struct NoMailboxQueries;

impl MailboxQueries for NoMailboxQueries {
    fn mailbox_exists(&mut self, _name: &str) -> bool {
        false
    }

    fn mailbox_metadata(&mut self, _mailbox: &str, _entries: &[String]) -> Vec<(String, Vec<u8>)> {
        Vec::new()
    }
}
