//! RFC 9208 QUOTA: грамматика GETQUOTAROOT, GETQUOTA и SETQUOTA.

use super::*;

#[test]
fn getquotaroot_requires_exactly_one_mailbox() {
    assert_eq!(
        parse("a1 GETQUOTAROOT INBOX").command,
        Command::GetQuotaRoot {
            mailbox: MailboxName::Inbox
        }
    );
    assert_eq!(
        parse("a2 getquotaroot \"Projects/2026\"").command,
        Command::GetQuotaRoot {
            mailbox: MailboxName::Named("Projects/2026".into())
        }
    );
    assert_eq!(parse("a3 GETQUOTAROOT").command, Command::Unsupported);
    assert_eq!(
        parse("a4 GETQUOTAROOT INBOX extra").command,
        Command::Unsupported
    );
}

#[test]
fn getquota_requires_exactly_one_quota_root() {
    assert_eq!(
        parse("a1 GETQUOTA \"\"").command,
        Command::GetQuota {
            root: String::new()
        }
    );
    assert_eq!(
        parse("a2 GETQUOTA root").command,
        Command::GetQuota {
            root: "root".into()
        }
    );
    assert_eq!(parse("a3 GETQUOTA").command, Command::Unsupported);
    assert_eq!(
        parse("a4 GETQUOTA \"\" extra").command,
        Command::Unsupported
    );
}

#[test]
fn setquota_requires_root_and_a_resource_list() {
    assert_eq!(
        parse("a1 SETQUOTA \"\" (STORAGE 512)").command,
        Command::SetQuota {
            root: String::new()
        }
    );
    assert_eq!(
        parse("a2 SETQUOTA \"\" (STORAGE 512 MESSAGE 100)").command,
        Command::SetQuota {
            root: String::new()
        }
    );
    assert_eq!(parse("a3 SETQUOTA \"\"").command, Command::Unsupported);
    assert_eq!(
        parse("a4 SETQUOTA \"\" (STORAGE 512").command,
        Command::Unsupported
    );
}
