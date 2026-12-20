//! Атомарная локальная публикация SMTP recipients владельцем Store.

use super::{Response, SmtpDeliveryRequest};
use crate::hooks::{Envelope as HookEnvelope, Outcome, Point};
use crate::{
    accounts::Accounts,
    store::{SieveDeliveryOutcome, Store},
};
use std::io;

/// Итог локальной публикации для SMTP-ответа: принято или отклонено политикой Sieve.
enum DeliveryReply {
    Accepted(u64),
    Refused { code: u16, reason: String },
}

/// Формирует completion для единичного атомарного SMTP local-delivery запроса.
pub(super) fn append_many_response(
    store: &mut Store,
    accounts: &Accounts,
    request: SmtpDeliveryRequest,
) -> Response {
    let request_id = request.request_id;
    let envelope = hook_envelope(&request);
    match crate::hooks::consult_message(Point::DataEnd, &envelope, &request.bytes) {
        Outcome::Accept => match append_many(store, accounts, &request) {
            Ok(DeliveryReply::Accepted(transaction_id)) => Response::Appended {
                request_id,
                result: Ok(transaction_id),
            },
            Ok(DeliveryReply::Refused { code, reason }) => Response::DeliveryRefused {
                request_id,
                code,
                reason,
            },
            Err(error) => Response::Appended {
                request_id,
                result: Err(error),
            },
        },
        Outcome::Quarantine => Response::Appended {
            request_id,
            result: quarantine_many(store, accounts, &request),
        },
        Outcome::Reject { code, reason } | Outcome::Tempfail { code, reason } => {
            Response::DeliveryRefused {
                request_id,
                code,
                reason,
            }
        }
        Outcome::Unavailable => Response::DeliveryRefused {
            request_id,
            code: 451,
            reason: "filter unavailable".to_owned(),
        },
    }
}

/// Контекст сессии для фильтра: только конверт и признаки транспорта.
fn hook_envelope(request: &SmtpDeliveryRequest) -> HookEnvelope {
    let mut envelope = request.context.clone();
    envelope.mail_from = Some(request.envelope_sender.clone());
    envelope.rcpt_to = request.envelope_recipients.first().cloned();
    envelope
}

/// Сначала проверяет весь список получателей, затем публикует сообщение.
///
/// Предварительная проверка не допускает частичной доставки из-за опечатки в
/// последнем получателе. Ошибка ввода возвращается reactor-у без SMTP success.
fn append_many(
    store: &mut Store,
    accounts: &Accounts,
    request: &SmtpDeliveryRequest,
) -> io::Result<DeliveryReply> {
    validate(store, accounts, request)?;
    let outcome = store.deliver_sieve_many_outcome(
        &request.mailboxes,
        &request.envelope_sender,
        &request.envelope_recipients,
        &request.bytes,
        dsn_parameters(request),
    )?;
    match outcome {
        SieveDeliveryOutcome::Refused { rejections } => Ok(DeliveryReply::Refused {
            code: 550,
            reason: super::reject_reply::smtp_reason(&rejections),
        }),
        SieveDeliveryOutcome::Accepted {
            transaction_id,
            rejected,
        } => {
            super::dsn_delivery::append_sieve_rejections(
                store,
                accounts,
                request,
                transaction_id,
                &rejected,
            )?;
            Ok(DeliveryReply::Accepted(transaction_id))
        }
    }
}

/// Карантин не исполняет Sieve и не создаёт SUCCESS DSN получателям.
fn quarantine_many(
    store: &mut Store,
    accounts: &Accounts,
    request: &SmtpDeliveryRequest,
) -> io::Result<u64> {
    validate(store, accounts, request)?;
    store.deliver_quarantine_many(
        &request.mailboxes,
        &request.envelope_sender,
        &request.envelope_recipients,
        &request.bytes,
        dsn_parameters(request),
    )
}

/// Проверяет получателей и квоту до первой записи.
fn validate(
    store: &mut Store,
    accounts: &Accounts,
    request: &SmtpDeliveryRequest,
) -> io::Result<()> {
    if request.mailboxes.is_empty() {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "no recipients"));
    }
    if request.mailboxes.len() != request.envelope_recipients.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "recipient envelope count mismatch",
        ));
    }
    if !request
        .mailboxes
        .iter()
        .all(|mailbox| crate::local_route::known_recipient(mailbox, |name| accounts.exists(name)))
    {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "unknown local recipient",
        ));
    }
    // Квота проверяется для всех получателей до первой записи, чтобы отказ не
    // оставлял частично доставленное сообщение.
    for mailbox in &request.mailboxes {
        super::quota::ensure_account_quota(store, accounts, mailbox, request.bytes.len() as u64)?;
    }
    Ok(())
}

fn dsn_parameters(request: &SmtpDeliveryRequest) -> Option<&crate::smtp::DsnEnvelope> {
    match request.dsn.has_dsn_parameters() {
        true => Some(&request.dsn),
        false => None,
    }
}
