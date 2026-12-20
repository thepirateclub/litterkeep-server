//! Декодирование IMAP-команд: текст сети преобразуется в типизированные варианты.

pub mod append;
#[cfg(test)]
#[path = "imap/append_tests.rs"]
mod append_tests;
pub mod authenticate;
#[cfg(test)]
#[path = "imap/command_structure_tests.rs"]
mod command_structure_tests;
pub(crate) mod command_verb;
pub mod copy;
#[cfg(test)]
#[path = "imap/copy_tests.rs"]
mod copy_tests;
#[path = "imap/date_zone.rs"]
mod date_zone;
pub mod enable;
pub mod fetch;
mod fetch_section;
#[cfg(test)]
#[path = "imap/fetch_tests.rs"]
mod fetch_tests;
#[cfg(test)]
#[path = "imap/flag_grammar_tests.rs"]
mod flag_grammar_tests;
pub mod flags;
pub mod folder;
pub mod id;
pub mod idle;
#[cfg(any(target_os = "linux", test))]
#[path = "imap/invalid_utf8_tag.rs"]
pub(crate) mod invalid_utf8_tag;
pub mod list;
#[cfg(test)]
#[path = "imap/list_mailbox_tests.rs"]
mod list_mailbox_tests;
#[path = "imap/list_reference.rs"]
mod list_reference;
#[cfg(test)]
#[path = "imap/list_tests.rs"]
mod list_tests;
pub mod literal;
pub mod mailbox_utf8;
pub mod metadata;
pub mod modified_utf7;
mod parser;
pub mod partial_range;
pub mod profile;
pub mod quota;
pub mod search;
pub mod search_charset;
#[path = "imap/search_date.rs"]
pub mod search_date;
#[cfg(test)]
#[path = "imap/search_parser_tests.rs"]
mod search_parser_tests;
pub mod search_result;
#[path = "imap/sent_date.rs"]
pub mod sent_date;
pub mod sequence_set;
pub mod status;
#[cfg(test)]
#[path = "imap/store_tests.rs"]
mod store_tests;
mod token_values;
pub mod tokenizer;
pub(crate) mod unicode_17;
pub use authenticate::{AuthenticationMechanism, InitialResponse};
pub use fetch::{BodySection, FetchAttribute, Partial};
pub use idle::{IdleContinuation, parse_idle_continuation};
#[cfg(test)]
use sequence_set::SequenceSet;
/// Команда вместе с тегом, которым сервер обязан завершить ответ.
#[derive(Debug, Eq, PartialEq)]
pub struct TaggedCommand {
    pub tag: String,
    pub command: Command,
}
/// Поддерживаемый на текущем этапе набор IMAP-команд.
#[derive(Debug, Eq, PartialEq)]
pub enum Command {
    Capability,
    Id,
    Namespace,
    Enable {
        capabilities: Vec<enable::Capability>,
    },
    StartTls,
    Login {
        username: String,
        password: Vec<u8>,
    },
    Authenticate {
        mechanism: AuthenticationMechanism,
        initial_response: InitialResponse,
    },
    AppendStart {
        mailbox: MailboxName,
        literal_size: usize,
        literal_mode: literal::Mode,
        flags: crate::mail_flags::MessageFlags,
        keywords: std::collections::BTreeSet<crate::mail_flags::KeywordFlag>,
        internal_date: Option<crate::mail_date::MailDate>,
    },
    Append {
        mailbox: MailboxName,
        messages: Vec<append::AppendMessage>,
    },
    Logout,
    Noop,
    Idle,
    Create {
        mailbox: MailboxName,
        special_use: Option<crate::store::SpecialUse>,
    },
    Delete {
        mailbox: MailboxName,
    },
    Rename {
        source: MailboxName,
        destination: MailboxName,
    },
    Subscribe {
        mailbox: MailboxName,
    },
    Unsubscribe {
        mailbox: MailboxName,
    },
    Lsub {
        pattern: folder::ListPattern,
    },
    Status {
        mailbox: MailboxName,
        attributes: Vec<status::StatusAttribute>,
    },
    /// RFC 5464 GETMETADATA без options.
    GetMetadata {
        mailbox: MailboxName,
        entries: Vec<String>,
    },
    /// RFC 5464 SETMETADATA: None означает удаление entry.
    SetMetadata {
        mailbox: MailboxName,
        changes: Vec<(String, Option<Vec<u8>>)>,
    },
    /// RFC 9208 GETQUOTAROOT: quota roots одного mailbox.
    GetQuotaRoot {
        mailbox: MailboxName,
    },
    /// RFC 9208 GETQUOTA: ресурсы одного quota root.
    GetQuota {
        root: String,
    },
    /// RFC 9208 SETQUOTA: разбирается, но изменение квоты не исполняется.
    SetQuota {
        root: String,
    },
    Check,
    Close,
    Unselect,
    Copy {
        transfer: Transfer,
        addressing: Addressing,
        sequence_set: sequence_set::MessageSet,
        destination: MailboxName,
    },
    Expunge,
    UidExpunge {
        sequence_set: sequence_set::MessageSet,
    },
    List {
        pattern: folder::ListPattern,
        returns: folder::ListReturnOptions,
    },
    /// Критерии отбора extended LIST после сетевого разбора.
    ListSelection {
        pattern: folder::ListPattern,
        selection: folder::ListSelection,
        returns: folder::ListReturnOptions,
    },
    Select {
        mailbox: MailboxName,
        oldname: Option<String>,
    },
    Examine {
        mailbox: MailboxName,
        oldname: Option<String>,
    },
    Fetch {
        addressing: Addressing,
        sequence_set: sequence_set::MessageSet,
        attributes: Vec<FetchAttribute>,
        partial: Option<partial_range::PartialRange>,
    },
    Store {
        addressing: Addressing,
        sequence_set: sequence_set::MessageSet,
        mutation: crate::mail_flags::FlagMutation,
        silent: bool,
        flags: crate::mail_flags::MessageFlags,
        keywords: std::collections::BTreeSet<crate::mail_flags::KeywordFlag>,
    },
    Search {
        addressing: Addressing,
        key: search::SearchKey,
        charset: search_charset::Charset,
        charset_explicit: bool,
        result: search_result::ResultRequest,
    },
    Unsupported,
}
/// Типизированное имя mailbox после обработки специального имени INBOX.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum MailboxName {
    Inbox,
    Named(String),
}
/// Пространство номеров, в котором интерпретируется sequence-set.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Addressing {
    Sequence,
    Uid,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Transfer {
    Copy,
    Move,
}
/// Разбирает одну CRLF-строку и не оставляет строковые команды в reactor.
pub fn parse(line: &str) -> TaggedCommand {
    parser::parse(line)
}

/// Parser entry point для проверки команд в явно согласованном string mode.
pub fn parse_with_mode(line: &str, mode: tokenizer::StringMode) -> TaggedCommand {
    parser::parse_with_mode(line, mode)
}

/// Разбирает внутренне собранную команду в выбранном session string mode.
#[cfg(any(target_os = "linux", test))]
pub(crate) fn parse_literals_with_mode(
    line: &str,
    literals: Vec<Vec<u8>>,
    mode: tokenizer::StringMode,
) -> TaggedCommand {
    parser::parse_literals_with_mode(line, literals, mode)
}

#[cfg(test)]
#[path = "imap/mailbox_mode_tests.rs"]
mod mailbox_mode_tests;
#[cfg(test)]
#[path = "imap/metadata_tests.rs"]
mod metadata_tests;
#[cfg(test)]
#[path = "imap/quota_tests.rs"]
mod quota_tests;
#[cfg(test)]
#[path = "imap/simple_command_tests.rs"]
mod simple_command_tests;
#[cfg(test)]
#[path = "imap/tests.rs"]
mod tests;
