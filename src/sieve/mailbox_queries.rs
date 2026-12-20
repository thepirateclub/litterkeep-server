//! Порт доступа Sieve к каталогу папок и mailbox metadata владельца Store.

/// Запросы состояния mailstore, разрешённые RFC 5490 tests.
pub trait MailboxQueries {
    /// RFC 5490 `mailboxexists`: папка существует в каталоге владельца.
    fn mailbox_exists(&mut self, name: &str) -> bool;

    /// RFC 9042: каноническое имя личного ящика с указанным MAILBOXID.
    fn mailbox_by_id(&mut self, object_id: &str) -> Option<String>;

    /// RFC 5490 `metadata`: значения существующих аннотаций указанного ящика.
    fn mailbox_metadata(&mut self, mailbox: &str, entries: &[String]) -> Vec<(String, Vec<u8>)>;

    /// RFC 8579 атрибуты существующего ящика владельца.
    fn mailbox_attributes(&mut self, mailbox: &str) -> Vec<String>;

    /// RFC 8579 ящики владельца, несущие указанный special-use атрибут.
    fn special_use_mailboxes(&mut self, attribute: &str) -> Vec<String>;
}

/// Пустой порт для автономного исполнения без владельца mailstore.
#[derive(Debug, Default)]
pub struct NoMailboxQueries;

impl MailboxQueries for NoMailboxQueries {
    fn mailbox_exists(&mut self, _name: &str) -> bool {
        false
    }

    fn mailbox_by_id(&mut self, _object_id: &str) -> Option<String> {
        None
    }

    fn mailbox_metadata(&mut self, _mailbox: &str, _entries: &[String]) -> Vec<(String, Vec<u8>)> {
        Vec::new()
    }

    fn mailbox_attributes(&mut self, _mailbox: &str) -> Vec<String> {
        Vec::new()
    }

    fn special_use_mailboxes(&mut self, _attribute: &str) -> Vec<String> {
        Vec::new()
    }
}
