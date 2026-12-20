//! Точки консультации хуков в SMTP-сессии без блокировки реактора.
//!
//! Реактор не обращается к сокету фильтра: он передаёт типизированный запрос
//! владельцу Store и продолжает работу после completion.

use super::*;

/// Передаёт консультацию хука владельцу Store; `false` означает выключенные хуки.
#[allow(clippy::too_many_arguments)]
pub(super) fn consult(
    session: &mut Session,
    point: crate::hooks::Point,
    mail_from: Option<&str>,
    rcpt_to: Option<&str>,
    pending: Pending,
    slot: usize,
    generation: u64,
    worker: &mut WakingStorageWorker,
    owners: &mut HashMap<u64, (usize, u64, Pending)>,
    request_id: &mut u64,
) -> bool {
    if !crate::hooks::enabled() {
        return false;
    }
    let mut envelope = session.hook_envelope();
    envelope.mail_from = mail_from.map(str::to_owned);
    envelope.rcpt_to = rcpt_to.map(str::to_owned);
    let id = smtp_protocol::next_request(request_id);
    protocol::submit(
        session,
        Request::Hook {
            request_id: id,
            point,
            envelope,
        },
        pending,
        slot,
        generation,
        worker,
        owners,
    );
    true
}

/// Продолжает обычную проверку получателя после принятого хуком RCPT.
pub(super) fn follow_up(
    pending: &Pending,
    response: &Response,
    next_request: &mut u64,
) -> Option<(Request, Pending)> {
    let (
        Pending::HookRecipient { address, dsn },
        Response::Hook {
            outcome: crate::hooks::Outcome::Accept,
            ..
        },
    ) = (pending, response)
    else {
        return None;
    };
    let mailbox = crate::local_route::local_recipient(address)?;
    let id = smtp_protocol::next_request(next_request);
    Some((
        Request::ValidateRecipient {
            request_id: id,
            mailbox,
        },
        Pending::ValidateRecipient {
            address: address.clone(),
            dsn: dsn.clone(),
        },
    ))
}

/// Отказ фильтра в виде SMTP-строки; `None` означает продолжение работы.
pub(super) fn refusal(outcome: &crate::hooks::Outcome) -> Option<String> {
    match outcome {
        crate::hooks::Outcome::Accept | crate::hooks::Outcome::Quarantine => None,
        crate::hooks::Outcome::Reject { code, reason } => {
            Some(line(*code, reason, "rejected by policy"))
        }
        crate::hooks::Outcome::Tempfail { code, reason } => {
            Some(line(*code, reason, "temporarily rejected"))
        }
        crate::hooks::Outcome::Unavailable => Some("451 4.7.1 filter unavailable\r\n".to_owned()),
    }
}

/// Причина уже очищена фильтром до печатных ASCII-символов без переводов строк.
pub(super) fn line(code: u16, reason: &str, fallback: &str) -> String {
    let text = match reason.is_empty() {
        true => fallback,
        false => reason,
    };
    format!("{code} {text}\r\n")
}
