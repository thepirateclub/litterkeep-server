//! Отказ команд до ENABLE UTF8=ACCEPT в профиле UTF8=ONLY (RFC 9755 §7).

use super::*;
use crate::reactor::imap_search_literal::LiteralCommand;

/// Отвечает NO [CANNOT] на команды, которым нужна UTF-8, до ENABLE UTF8=ACCEPT.
pub(super) fn reject_before_enable(
    session: &mut Session,
    tag: &str,
    command: &imap::Command,
) -> io::Result<bool> {
    if !(locked(session) && might_require_utf8(command)) {
        return Ok(false);
    }
    session.push(format!("{tag} NO [CANNOT] ENABLE UTF8=ACCEPT required\r\n").as_bytes())?;
    Ok(true)
}

/// Запрещает синхронный literal до ENABLE, чтобы не выдать continuation.
pub(in crate::reactor) fn blocks_literal(session: &Session, command: LiteralCommand) -> bool {
    locked(session)
        && matches!(
            command,
            LiteralCommand::Append | LiteralCommand::Search | LiteralCommand::Mailbox
        )
}

fn locked(session: &Session) -> bool {
    session.imap_utf8_only
        && session.imap_string_mode != imap::tokenizer::StringMode::Utf8Accept
        && session.authenticated_account.is_some()
}

fn might_require_utf8(command: &imap::Command) -> bool {
    match command {
        imap::Command::Capability
        | imap::Command::Id
        | imap::Command::Enable { .. }
        | imap::Command::StartTls
        | imap::Command::Login { .. }
        | imap::Command::Authenticate { .. }
        | imap::Command::Logout
        | imap::Command::Noop
        | imap::Command::AppendStart { .. }
        | imap::Command::Unsupported => false,
        imap::Command::Namespace
        | imap::Command::Append { .. }
        | imap::Command::Idle
        | imap::Command::Create { .. }
        | imap::Command::Delete { .. }
        | imap::Command::Rename { .. }
        | imap::Command::Subscribe { .. }
        | imap::Command::Unsubscribe { .. }
        | imap::Command::Lsub { .. }
        | imap::Command::Status { .. }
        | imap::Command::GetMetadata { .. }
        | imap::Command::SetMetadata { .. }
        | imap::Command::GetQuotaRoot { .. }
        | imap::Command::GetQuota { .. }
        | imap::Command::SetQuota { .. }
        | imap::Command::Check
        | imap::Command::Close
        | imap::Command::Unselect
        | imap::Command::Copy { .. }
        | imap::Command::Expunge
        | imap::Command::UidExpunge { .. }
        | imap::Command::List { .. }
        | imap::Command::ListSelection { .. }
        | imap::Command::Select { .. }
        | imap::Command::Examine { .. }
        | imap::Command::Fetch { .. }
        | imap::Command::Store { .. }
        | imap::Command::Search { .. } => true,
    }
}

#[cfg(test)]
#[path = "imap_utf8_only_tests.rs"]
mod tests;
