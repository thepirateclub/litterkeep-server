//! Регрессионные проверки базовых LIST и LIST-EXTENDED форм.

use super::folder::{ListPattern, ListReturnOptions, ListSelection};
use super::{Command, parse};

/// Повтор selection option не меняет семантику команды.
#[test]
fn recursive_subscribed_selection_is_typed_and_deduplicated() {
    assert_eq!(
        parse("a LIST (RECURSIVEMATCH SUBSCRIBED SUBSCRIBED) \"\" \"%\"\r\n").command,
        Command::ListSelection {
            pattern: ListPattern::OneLevel,
            selection: ListSelection {
                subscribed: true,
                special_use: false,
                recursive_match: true,
            },
            returns: ListReturnOptions::default(),
        }
    );
}

/// RECURSIVEMATCH без фильтрующей selection option отклоняется.
#[test]
fn recursive_match_alone_is_rejected() {
    assert_eq!(
        parse("a LIST (RECURSIVEMATCH) \"\" \"%\"\r\n").command,
        Command::Unsupported
    );
}

/// Пустой базовый pattern продолжает обозначать root delimiter discovery.
#[test]
fn empty_basic_pattern_requests_root() {
    assert_eq!(
        parse("a LIST \"\" \"\"\r\n").command,
        Command::List {
            pattern: ListPattern::Root,
            returns: ListReturnOptions::default(),
        }
    );
}

/// RETURN CHILDREN и SUBSCRIBED являются отдельными typed options.
#[test]
fn list_return_options_are_typed_and_deduplicated() {
    assert_eq!(
        parse("a LIST \"\" \"*\" RETURN (CHILDREN SUBSCRIBED CHILDREN)\r\n").command,
        Command::List {
            pattern: ListPattern::All,
            returns: ListReturnOptions {
                subscribed: true,
                special_use: false,
                children: true,
                status: Vec::new(),
            },
        }
    );
}

/// LIST-EXTENDED принимает несколько шаблонов и отвергает пустой список.
#[test]
fn list_extended_multi_pattern_is_unioned() {
    assert_eq!(
        parse("a LIST \"\" (INBOX \"Sent/%\") RETURN (SUBSCRIBED)\r\n").command,
        Command::List {
            pattern: ListPattern::Union(vec![
                ListPattern::Exact("INBOX".into()),
                ListPattern::Wildcard("Sent/%".into()),
            ]),
            returns: ListReturnOptions {
                subscribed: true,
                ..ListReturnOptions::default()
            },
        }
    );
    assert_eq!(
        parse("a LIST \"\" (\"\" \"INBOX\" \"\")\r\n").command,
        Command::List {
            pattern: ListPattern::Union(vec![ListPattern::Exact("INBOX".into())]),
            returns: ListReturnOptions::default(),
        }
    );
    assert_eq!(parse("a LIST \"\" ()\r\n").command, Command::Unsupported);
    assert_eq!(
        parse("a LSUB \"\" (INBOX Drafts)\r\n").command,
        Command::Unsupported
    );
}

/// Недекодируемый legacy pattern молча игнорируется, а не валит команду в BAD.
#[test]
fn legacy_list_undecodable_pattern_is_silently_ignored() {
    assert_eq!(
        parse("a LIST \"\" \"&A-\"\r\n").command,
        Command::List {
            pattern: ListPattern::Union(Vec::new()),
            returns: ListReturnOptions::default(),
        }
    );
    assert_eq!(
        parse("a LIST \"\" (\"&A-\" \"INBOX\")\r\n").command,
        Command::List {
            pattern: ListPattern::Union(vec![
                ListPattern::Union(Vec::new()),
                ListPattern::Exact("INBOX".into()),
            ]),
            returns: ListReturnOptions::default(),
        }
    );
}

/// Не реализованные return data items отвергаются, а не игнорируются.
#[test]
fn unsupported_list_return_option_is_rejected() {
    assert_eq!(
        parse("a LIST \"\" \"*\" RETURN (UNKNOWN)\r\n").command,
        Command::Unsupported
    );
}

/// STATUS return items типизированы, deduplicated и включают RFC 3501 RECENT.
#[test]
fn list_status_return_items_are_typed_and_deduplicated() {
    assert_eq!(
        parse(
            "a LIST () \"\" \"*\" RETURN (STATUS (MESSAGES UNSEEN MESSAGES SIZE APPENDLIMIT))\r\n"
        )
        .command,
        Command::List {
            pattern: ListPattern::All,
            returns: ListReturnOptions {
                status: vec![
                    super::status::StatusAttribute::Messages,
                    super::status::StatusAttribute::Unseen,
                    super::status::StatusAttribute::Size,
                    super::status::StatusAttribute::AppendLimit,
                ],
                ..ListReturnOptions::default()
            },
        }
    );
    assert_eq!(
        parse("a LIST \"\" \"*\" RETURN (STATUS (RECENT))\r\n").command,
        Command::List {
            pattern: ListPattern::All,
            returns: ListReturnOptions {
                status: vec![super::status::StatusAttribute::Recent],
                ..ListReturnOptions::default()
            },
        }
    );
}
