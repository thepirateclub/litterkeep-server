//! Долговечная локальная публикация DSN владельцем Store.

use super::SmtpDeliveryRequest;
use crate::{
    accounts::Accounts,
    dsn, local_route,
    store::{RecipientRejection, Store},
};
use std::io;

/// Формирует и публикует DSN через единственного владельца Store.
///
/// Внешний sender и пустой reverse-path не дают локальную запись. Проверка
/// account происходит перед `Store::append`, поэтому DSN не создаёт mailbox
/// для произвольного local-part и не подменяет policy submission reactor-а.
pub(super) fn append(
    store: &mut Store,
    accounts: &Accounts,
    request: dsn::ReportRequest<'_>,
    report_key: &crate::queue::DsnReportKey,
) -> io::Result<Option<u64>> {
    let target = match (
        local_route::local_mailbox(request.reverse_path),
        request.reverse_path.is_empty(),
    ) {
        (Some(mailbox), _) if accounts.exists(&mailbox) => {
            crate::dsn_target::DsnTarget::LocalMailbox(mailbox)
        }
        (Some(_), _) | (None, true) => return Ok(None),
        (None, false) => {
            crate::dsn_target::DsnTarget::OutboundAddress(request.reverse_path.to_owned())
        }
    };
    let Some(report) = dsn::render_request(request) else {
        return Ok(None);
    };
    store.append_dsn_report_once(target, &report, report_key)
}

/// Публикует один committed local SUCCESS intent через Store owner.
pub(super) fn append_success(
    store: &mut Store,
    accounts: &Accounts,
    key: crate::queue::DsnSuccessKey,
) -> io::Result<Option<u64>> {
    let report_key = crate::queue::DsnSuccessReportKey {
        source_transaction_id: key.transaction_id,
        recipient_index: key.recipient_index,
    };
    if let Some(transaction_id) = store.dsn_success_report_transaction(&report_key) {
        return Ok(Some(transaction_id));
    }
    let context = store.dsn_success_context(key)?;
    let target = match (
        local_route::local_mailbox(&context.reverse_path),
        context.reverse_path.is_empty(),
    ) {
        (Some(mailbox), _) if accounts.exists(&mailbox) => {
            crate::dsn_target::DsnTarget::LocalMailbox(mailbox)
        }
        (Some(_), _) | (None, true) => return Ok(None),
        (None, false) => {
            crate::dsn_target::DsnTarget::OutboundAddress(context.reverse_path.clone())
        }
    };
    let Some(report) = dsn::render_delivery_success(
        &context.reverse_path,
        &context.recipient,
        key.transaction_id,
        &context.original,
        Some(&context.metadata),
    ) else {
        return Ok(None);
    };
    store
        .append_dsn_success_report_once(target, &report, report_key)
        .map(Some)
}

/// Обрабатывает ограниченную пачку durable pending intents.
pub(super) fn append_pending_successes(
    store: &mut Store,
    accounts: &Accounts,
    cursor: &mut Option<crate::queue::DsnSuccessKey>,
) -> io::Result<usize> {
    let notices = store.pending_dsn_success_notices_after(*cursor, 100);
    if let Some(last) = notices.last() {
        *cursor = Some(*last);
    }
    let mut published = 0_usize;
    for key in notices {
        if append_success(store, accounts, key)?.is_some() {
            published = published.saturating_add(1);
        }
    }
    Ok(published)
}

/// Публикует failure DSN каждому отказанному recipients Sieve reject.
pub(super) fn append_sieve_rejections(
    store: &mut Store,
    accounts: &Accounts,
    request: &SmtpDeliveryRequest,
    source_transaction: u64,
    rejected: &[RecipientRejection],
) -> io::Result<()> {
    for rejection in rejected {
        match append_sieve_rejection(store, accounts, request, source_transaction, rejection) {
            Ok(_) => {}
            Err(error) if source_transaction == 0 => {
                // Без принятой доставки DSN это единственный след отказа:
                // ошибка публикации не должна превращаться в молчаливый 250.
                return Err(error);
            }
            Err(error) => {
                eprintln!("Sieve rejection DSN was not queued: {error}");
            }
        }
    }
    Ok(())
}

/// Формирует и публикует один DSN только для разрешённого NOTIFY и sender.
fn append_sieve_rejection(
    store: &mut Store,
    accounts: &Accounts,
    request: &SmtpDeliveryRequest,
    source_transaction: u64,
    rejection: &RecipientRejection,
) -> io::Result<bool> {
    let recipient = request
        .envelope_recipients
        .get(rejection.recipient_index)
        .ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "sieve rejection recipient index out of range",
            )
        })?;
    let metadata = request
        .dsn
        .has_dsn_parameters()
        .then(|| crate::queue::DsnDeliveryMetadata {
            mail: request.dsn.mail.clone(),
            recipient: request
                .dsn
                .recipients
                .get(rejection.recipient_index)
                .map(|item| item.dsn.clone()),
            origin_recipients: Vec::new(),
        });
    let Some(report) = dsn::render_sieve_rejection(
        &request.envelope_sender,
        recipient,
        source_transaction,
        &request.bytes,
        metadata.as_ref(),
        &rejection.reason,
    ) else {
        return Ok(false);
    };
    let target = match (
        local_route::local_mailbox(&request.envelope_sender),
        request.envelope_sender.is_empty(),
    ) {
        (Some(mailbox), _) if accounts.exists(&mailbox) => {
            crate::dsn_target::DsnTarget::LocalMailbox(mailbox)
        }
        (Some(_), _) | (None, true) => return Ok(false),
        (None, false) => {
            crate::dsn_target::DsnTarget::OutboundAddress(request.envelope_sender.clone())
        }
    };
    store.append_generated_dsn_report(target, &report)?;
    Ok(true)
}
