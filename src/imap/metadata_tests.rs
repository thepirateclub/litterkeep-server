//! RFC 5464 METADATA: грамматика GETMETADATA и SETMETADATA.

use super::*;

#[test]
fn getmetadata_requires_mailbox_and_a_non_empty_entry_list() {
    assert_eq!(
        parse("a1 GETMETADATA INBOX (/private/comment /shared/label)").command,
        Command::GetMetadata {
            mailbox: MailboxName::Inbox,
            entries: vec!["/private/comment".into(), "/shared/label".into()],
        }
    );
    assert_eq!(
        parse("a2 GETMETADATA INBOX ()").command,
        Command::Unsupported
    );
    assert_eq!(parse("a3 GETMETADATA INBOX").command, Command::Unsupported);
    assert_eq!(
        parse("a4 GETMETADATA (MAXSIZE 1024) INBOX (/private/comment)").command,
        Command::Unsupported
    );
    assert_eq!(
        parse("a5 GETMETADATA INBOX (/private/comment) extra").command,
        Command::Unsupported
    );
}

#[test]
fn setmetadata_accepts_values_and_nil_deletion() {
    assert_eq!(
        parse("a1 SETMETADATA INBOX (/private/comment \"hello\")").command,
        Command::SetMetadata {
            mailbox: MailboxName::Inbox,
            changes: vec![("/private/comment".to_owned(), Some(b"hello".to_vec()))],
        }
    );
    assert_eq!(
        parse("a2 SETMETADATA \"Projects\" (/private/comment NIL /shared/label \"x\")").command,
        Command::SetMetadata {
            mailbox: MailboxName::Named("Projects".into()),
            changes: vec![
                ("/private/comment".to_owned(), None),
                ("/shared/label".to_owned(), Some(b"x".to_vec())),
            ],
        }
    );
    assert_eq!(
        parse("a3 SETMETADATA INBOX ()").command,
        Command::Unsupported
    );
    assert_eq!(
        parse("a4 SETMETADATA INBOX (/private/comment)").command,
        Command::Unsupported
    );
    assert_eq!(
        parse("a5 SETMETADATA INBOX (/private/comment \"v\"").command,
        Command::Unsupported
    );
}
