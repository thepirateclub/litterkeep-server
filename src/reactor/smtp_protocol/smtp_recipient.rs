//! Проверка MAIL/RCPT и сохранение recipient-scoped SMTP DSN параметров.

use super::super::*;
use crate::local_route::{local_mailbox, local_recipient};

/// Принимает MAIL только после sequence, authentication и sender policy checks.
#[allow(clippy::too_many_arguments)]
pub(super) fn mail(
    session: &mut Session,
    mail: smtp::MailFrom,
    dsn: Option<smtp::MailDsn>,
    slot: usize,
    generation: u64,
    worker: &mut WakingStorageWorker,
    owners: &mut HashMap<u64, (usize, u64, Pending)>,
    request_id: &mut u64,
) -> io::Result<()> {
    match mail_can_start_transaction(&session.smtp) {
        true => {}
        false => return session.push(b"503 5.5.1 mail transaction already open\r\n"),
    }
    let policy = sender_policy(
        session.tls.is_some(),
        session.authenticated_account.as_deref(),
        session.smtp_role,
    );
    match policy {
        SenderPolicy::RequireAuthentication => {
            session.push(b"530 5.7.0 authentication required\r\n")
        }
        SenderPolicy::Accept => consult_or_apply_mail(
            session, mail, dsn, slot, generation, worker, owners, request_id,
        ),
        SenderPolicy::CheckOwner => {
            let account = session.authenticated_account.as_deref().unwrap_or_default();
            match sender_is_authorized(&mail.reverse_path, account) {
                true => consult_or_apply_mail(
                    session, mail, dsn, slot, generation, worker, owners, request_id,
                ),
                false => session.push(b"550 5.7.1 sender not authorized\r\n"),
            }
        }
    }
}

/// Перед применением MAIL советуется с фильтром, если хуки включены.
#[allow(clippy::too_many_arguments)]
fn consult_or_apply_mail(
    session: &mut Session,
    mail: smtp::MailFrom,
    dsn: Option<smtp::MailDsn>,
    slot: usize,
    generation: u64,
    worker: &mut WakingStorageWorker,
    owners: &mut HashMap<u64, (usize, u64, Pending)>,
    request_id: &mut u64,
) -> io::Result<()> {
    if crate::hooks::enabled() {
        let pending = Pending::HookMail {
            mail: mail.clone(),
            dsn: dsn.clone(),
        };
        let consulted = super::super::smtp_hook::consult(
            session,
            crate::hooks::Point::MailFrom,
            Some(&mail.reverse_path),
            None,
            pending,
            slot,
            generation,
            worker,
            owners,
            request_id,
        );
        if consulted {
            return Ok(());
        }
    }
    super::apply_mail(session, mail, dsn)
}

/// Проверяет локального получателя до изменения SMTP transaction envelope.
#[allow(clippy::too_many_arguments)]
pub(super) fn recipient(
    session: &mut Session,
    address: String,
    dsn: Option<smtp::RcptTo>,
    slot: usize,
    generation: u64,
    worker: &mut WakingStorageWorker,
    owners: &mut HashMap<u64, (usize, u64, Pending)>,
    request_id: &mut u64,
) -> io::Result<()> {
    if session.authenticated_account.is_none()
        && session
            .smtp_role
            .requires_authentication(session.tls.is_some())
    {
        return session.push(b"530 5.7.0 authentication required\r\n");
    }
    let sender = match &session.smtp {
        SmtpState::Command(transaction) => {
            if !transaction.can_accept_recipient() {
                return session.push(b"503 5.5.1 bad sequence\r\n");
            }
            if !transaction.has_recipient_capacity() {
                return session.push(b"452 4.5.3 too many recipients\r\n");
            }
            transaction.sender().map(str::to_owned)
        }
        _ => return session.push(b"503 5.5.1 bad sequence\r\n"),
    };
    if smtp::requires_smtp_utf8(&address) && !session.smtp_utf8 {
        return session.push(b"553 5.6.7 SMTPUTF8 required for recipient address\r\n");
    }
    let Some(mailbox) = local_recipient(&address) else {
        return session.push(b"550 5.1.1 unknown local recipient\r\n");
    };
    if crate::hooks::enabled() {
        let pending = Pending::HookRecipient {
            address: address.clone(),
            dsn: dsn.clone(),
        };
        let consulted = super::super::smtp_hook::consult(
            session,
            crate::hooks::Point::RcptTo,
            sender.as_deref(),
            Some(&address),
            pending,
            slot,
            generation,
            worker,
            owners,
            request_id,
        );
        if consulted {
            return Ok(());
        }
    }
    let id = super::next_request(request_id);
    super::super::protocol::submit(
        session,
        Request::ValidateRecipient {
            request_id: id,
            mailbox,
        },
        Pending::ValidateRecipient { address, dsn },
        slot,
        generation,
        worker,
        owners,
    );
    Ok(())
}

/// Политика приёма MAIL для комбинации TLS, AUTH и режима входящего MX.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SenderPolicy {
    /// Принять от любого отправителя: plaintext или входящий MX.
    Accept,
    /// Защищённая submission-сессия без AUTH.
    RequireAuthentication,
    /// Отправитель обязан совпадать с аутентифицированной учётной записью.
    CheckOwner,
}

/// Входящий MX и общий режим принимают почту без AUTH, submission требует владельца.
fn sender_policy(tls: bool, account: Option<&str>, role: SmtpRole) -> SenderPolicy {
    match (account, role) {
        (Some(_), SmtpRole::Submission | SmtpRole::Combined) => SenderPolicy::CheckOwner,
        (None, SmtpRole::Submission) if tls => SenderPolicy::RequireAuthentication,
        _ => SenderPolicy::Accept,
    }
}

/// Проверяет командный порядок до mutation открытого SMTP envelope.
fn mail_can_start_transaction(state: &SmtpState) -> bool {
    match state {
        SmtpState::Command(transaction) => transaction.can_start_mail(),
        SmtpState::Data { .. }
        | SmtpState::BdatDiscard { .. }
        | SmtpState::BdatReady(_)
        | SmtpState::BdatFailed
        | SmtpState::BdatReceiving(_) => false,
    }
}

/// Проверяет envelope sender, сохраняя разрешённый RFC 6409 null reverse-path.
fn sender_is_authorized(reverse_path: &str, account: &str) -> bool {
    match reverse_path.is_empty() {
        true => true,
        false => {
            matches!(local_mailbox(reverse_path).as_deref(), Some(mailbox) if mailbox == account)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inbound_mx_accepts_mail_without_authentication_over_tls() {
        assert_eq!(
            sender_policy(true, None, SmtpRole::Inbound),
            SenderPolicy::Accept
        );
        assert_eq!(
            sender_policy(false, None, SmtpRole::Inbound),
            SenderPolicy::Accept
        );
        assert_eq!(
            sender_policy(true, Some("alice"), SmtpRole::Inbound),
            SenderPolicy::Accept
        );
        assert_eq!(
            sender_policy(true, None, SmtpRole::Combined),
            SenderPolicy::Accept
        );
        assert_eq!(
            sender_policy(false, None, SmtpRole::Combined),
            SenderPolicy::Accept
        );
        assert_eq!(
            sender_policy(true, Some("alice"), SmtpRole::Combined),
            SenderPolicy::CheckOwner
        );
    }

    #[test]
    fn submission_still_requires_authentication_and_owner() {
        assert_eq!(
            sender_policy(true, None, SmtpRole::Submission),
            SenderPolicy::RequireAuthentication
        );
        assert_eq!(
            sender_policy(true, Some("alice"), SmtpRole::Submission),
            SenderPolicy::CheckOwner
        );
        assert_eq!(
            sender_policy(false, None, SmtpRole::Submission),
            SenderPolicy::Accept
        );
    }
}
