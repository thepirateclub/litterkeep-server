//! Сериализация MIME-отчёта RFC 3464 с параметрами RFC 3461.

use crate::{
    dsn::{Failure, ReportOutcome},
    queue::DsnDeliveryMetadata,
    smtp::{OriginalAddressType, ReturnContent},
    smtp_reply_diagnostic::SmtpReplyDiagnostic,
};

#[path = "dsn_report_fields.rs"]
mod fields;
use fields::report_fields;

#[path = "dsn_returned_content.rs"]
mod returned_content;
use recipient::final_recipient_type;
use returned_content::{returned_content_contains, returned_message_type};

#[path = "dsn_recipient.rs"]
mod recipient;

/// Формирует RFC 3464 multipart/report для одного исходного RCPT.
pub(super) fn render(
    reverse_path: &str,
    recipient: &str,
    transaction_id: u64,
    original: &[u8],
    outcome: ReportOutcome,
    metadata: Option<&DsnDeliveryMetadata>,
) -> Vec<u8> {
    render_with_diagnostic(
        reverse_path,
        recipient,
        transaction_id,
        original,
        outcome,
        metadata,
        None,
    )
}

/// Формирует отчёт с последним SMTP ответом, сохранённым в durable job.
pub(super) fn render_with_diagnostic(
    reverse_path: &str,
    recipient: &str,
    transaction_id: u64,
    original: &[u8],
    outcome: ReportOutcome,
    metadata: Option<&DsnDeliveryMetadata>,
    diagnostic: Option<&SmtpReplyDiagnostic>,
) -> Vec<u8> {
    let (subject, summary, action, status) = report_fields(outcome);
    let first_part = format!("{summary} <{recipient}>.");
    assemble(
        reverse_path,
        recipient,
        transaction_id,
        original,
        outcome,
        metadata,
        diagnostic,
        (subject, &first_part, action, status),
        b"",
    )
}

/// Формирует RFC 5429 failure report с точной причиной Sieve reject/ereject.
pub(super) fn render_sieve_rejection(
    reverse_path: &str,
    recipient: &str,
    transaction_id: u64,
    original: &[u8],
    metadata: Option<&DsnDeliveryMetadata>,
    reason: &str,
) -> Vec<u8> {
    let reason = rejection_reason_text(reason);
    let first_part = format!(
        "Your message was refused by the recipient's mail filtering program.\r\n\
         The reason given is as follows:\r\n\r\n{reason}\r\n\r\n\
         Recipient: <{recipient}>."
    );
    assemble(
        reverse_path,
        recipient,
        transaction_id,
        original,
        ReportOutcome::Failure(Failure::RoutePolicy),
        metadata,
        None,
        ("Failure", &first_part, "failed", "5.7.1"),
        reason.as_bytes(),
    )
}

#[allow(clippy::too_many_arguments)]
fn assemble(
    reverse_path: &str,
    recipient: &str,
    transaction_id: u64,
    original: &[u8],
    outcome: ReportOutcome,
    metadata: Option<&DsnDeliveryMetadata>,
    diagnostic: Option<&SmtpReplyDiagnostic>,
    text: (&str, &str, &str, &str),
    extra_boundary_avoid: &[u8],
) -> Vec<u8> {
    let (subject, first_part, action, status) = text;
    let returned = returned_content(original, outcome, metadata);
    let boundary = boundary(transaction_id, returned, extra_boundary_avoid);
    let status_type = delivery_status_type(recipient, metadata);
    let message_type = returned_message_type(returned, outcome, metadata);
    let mut output = Vec::with_capacity(returned.len().saturating_add(1024));
    append(
        &mut output,
        &format!(
            "From: MAILER-DAEMON <postmaster@litterkeep.test>\r\nTo: <{reverse_path}>\r\n\
         Subject: Delivery Status Notification ({subject})\r\nAuto-Submitted: auto-replied\r\n\
         MIME-Version: 1.0\r\nContent-Type: multipart/report; report-type=delivery-status; boundary=\"{boundary}\"\r\n\r\n\
         --{boundary}\r\nContent-Type: text/plain; charset=utf-8\r\n\r\n\
         {first_part}\r\n\r\n--{boundary}\r\n\
         Content-Type: {status_type}\r\n\r\nReporting-MTA: dns; litterkeep.test\r\n{}\r\n",
            envelope_id(metadata),
        ),
    );
    append_recipient_groups(
        &mut output,
        recipient,
        (action, status),
        metadata,
        (outcome, diagnostic),
    );
    match outcome {
        ReportOutcome::Delayed => {}
        ReportOutcome::Delivered | ReportOutcome::Relayed | ReportOutcome::Failure(_) => {
            append(&mut output, &returned_part_header(&boundary, message_type));
            output.extend_from_slice(returned);
        }
    }
    append(&mut output, &format!("\r\n--{boundary}--\r\n"));
    output
}

/// Нормализует причину в CRLF-текст без управляющих символов кроме табуляции.
fn rejection_reason_text(reason: &str) -> String {
    let mut normalized = String::with_capacity(reason.len().saturating_add(32));
    let mut chars = reason.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                normalized.push_str("\r\n");
            }
            '\n' => normalized.push_str("\r\n"),
            '\t' => normalized.push('\t'),
            value if value.is_control() => normalized.push(' '),
            value => normalized.push(value),
        }
    }
    normalized
}

/// Создаёт заголовок третьей части multipart/report для возвращённых данных.
fn returned_part_header(boundary: &str, media_type: &str) -> String {
    format!("--{boundary}\r\nContent-Type: {media_type}\r\n\r\n")
}

/// Ограничивает RET=HDRS первым MIME-разделителем и не возвращает тело.
fn returned_content<'a>(
    original: &'a [u8],
    outcome: ReportOutcome,
    metadata: Option<&DsnDeliveryMetadata>,
) -> &'a [u8] {
    let headers_only = match outcome {
        ReportOutcome::Delivered | ReportOutcome::Relayed | ReportOutcome::Delayed => true,
        ReportOutcome::Failure(_) => metadata
            .and_then(|value| value.mail.return_content)
            .is_some_and(|value| value == ReturnContent::Headers),
    };
    match headers_only {
        true => original
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .and_then(|position| original.get(..position.saturating_add(4)))
            .unwrap_or(&[]),
        false => original,
    }
}

/// Формирует Orig-Recipient из сохранённого типизированного ORCPT.
fn original_recipient(recipient: Option<&crate::smtp::RecipientDsn>) -> String {
    let Some(value) = recipient.and_then(|item| item.original_recipient.as_ref()) else {
        return String::new();
    };
    let address_type = match value.address_type {
        OriginalAddressType::Rfc822 => "rfc822",
        OriginalAddressType::Utf8 => "utf-8",
    };
    format!(
        "Original-Recipient: {address_type}; {}\r\n",
        String::from_utf8_lossy(&value.address)
    )
}

/// Сериализует отдельную recipient-группу для каждого исходного SMTP RCPT.
fn append_recipient_groups(
    output: &mut Vec<u8>,
    recipient: &str,
    fields: (&str, &str),
    metadata: Option<&DsnDeliveryMetadata>,
    context: (ReportOutcome, Option<&SmtpReplyDiagnostic>),
) {
    let (action, status) = fields;
    let (outcome, diagnostic) = context;
    let Some(metadata) = metadata else {
        append_recipient_group(output, recipient, None, action, status, diagnostic);
        return;
    };
    match metadata.origin_recipients.is_empty() {
        true => append_recipient_group(
            output,
            recipient,
            metadata.recipient.as_ref(),
            action,
            status,
            diagnostic,
        ),
        false => metadata
            .origin_recipients
            .iter()
            .filter(|origin| origin_notification_allowed(origin.as_ref(), outcome))
            .for_each(|origin| {
                append_recipient_group(
                    output,
                    recipient,
                    origin.as_ref(),
                    action,
                    status,
                    diagnostic,
                )
            }),
    }
}

/// Применяет NOTIFY конкретного RCPT к результату формируемого DSN.
fn origin_notification_allowed(
    recipient: Option<&crate::smtp::RecipientDsn>,
    outcome: ReportOutcome,
) -> bool {
    let condition = match outcome {
        ReportOutcome::Delivered | ReportOutcome::Relayed => crate::smtp::NotifyCondition::Success,
        ReportOutcome::Delayed => crate::smtp::NotifyCondition::Delay,
        ReportOutcome::Failure(_) => crate::smtp::NotifyCondition::Failure,
    };
    crate::dsn::notification_allowed_for_recipient(recipient, condition)
}

/// Добавляет полный Recipient block без слияния сведений двух alias-ов.
fn append_recipient_group(
    output: &mut Vec<u8>,
    recipient: &str,
    origin: Option<&crate::smtp::RecipientDsn>,
    action: &str,
    status: &str,
    diagnostic: Option<&SmtpReplyDiagnostic>,
) {
    let recipient_type = final_recipient_type(recipient);
    let status = diagnostic
        .and_then(SmtpReplyDiagnostic::enhanced_status_code)
        .unwrap_or(status);
    append(output, &original_recipient(origin));
    append(
        output,
        &format!(
            "Final-Recipient: {recipient_type}; {recipient}\r\nAction: {action}\r\nStatus: {status}\r\n"
        ),
    );
    append(output, &recipient_diagnostic_fields(diagnostic));
    append(output, "\r\n");
}

/// Формирует необязательные поля peer в текущем RFC 3464 recipient block.
fn recipient_diagnostic_fields(diagnostic: Option<&SmtpReplyDiagnostic>) -> String {
    let Some(diagnostic) = diagnostic else {
        return String::new();
    };
    let mut fields = String::new();
    if let Some(remote) = diagnostic.remote_mta.as_ref() {
        fields.push_str(&format!("Remote-MTA: dns; {}\r\n", remote.dsn_value()));
    }
    fields.push_str(&format!(
        "Diagnostic-Code: smtp; {} {}\r\n",
        diagnostic.code, diagnostic.text
    ));
    fields
}

/// Возвращает ENVID в виде декодированного RFC 3461 opaque value.
fn envelope_id(metadata: Option<&DsnDeliveryMetadata>) -> String {
    metadata
        .and_then(|value| value.mail.envelope_id.as_ref())
        .map(|value| {
            format!(
                "Original-Envelope-ID: {}\r\n",
                String::from_utf8_lossy(value)
            )
        })
        .unwrap_or_default()
}

/// Выбирает глобальный DSN subtype, если адреса требуют UTF-8.
fn delivery_status_type(recipient: &str, metadata: Option<&DsnDeliveryMetadata>) -> &'static str {
    let original_is_utf8 = metadata.is_some_and(|value| {
        value.origin_recipients.iter().any(|recipient| {
            recipient
                .as_ref()
                .and_then(|value| value.original_recipient.as_ref())
                .is_some_and(|value| value.address_type == OriginalAddressType::Utf8)
        }) || value
            .recipient
            .as_ref()
            .and_then(|value| value.original_recipient.as_ref())
            .is_some_and(|value| value.address_type == OriginalAddressType::Utf8)
    });
    match original_is_utf8 || !recipient.is_ascii() {
        true => "message/global-delivery-status",
        false => "message/delivery-status",
    }
}

/// Выбирает boundary, отсутствующий в возвращаемой части и тексте причины.
fn boundary(transaction_id: u64, original: &[u8], extra: &[u8]) -> String {
    for attempt in 0_u8..32 {
        let candidate = format!("litterkeep-dsn-{transaction_id:x}-{attempt:x}");
        let needle = format!("--{candidate}");
        if !returned_content_contains(original, needle.as_bytes())
            && !returned_content_contains(extra, needle.as_bytes())
        {
            return candidate;
        }
    }
    format!("litterkeep-dsn-{transaction_id:x}-terminal")
}

/// Ищет последовательность байтов без индексации и дополнительных буферов.
/// Добавляет уже проверенный текстовый фрагмент в байтовый MIME-буфер.
fn append(output: &mut Vec<u8>, value: &str) {
    output.extend_from_slice(value.as_bytes());
}

#[cfg(test)]
#[path = "dsn_report_diagnostic_tests.rs"]
mod diagnostic_tests;
#[cfg(test)]
#[path = "dsn_report_tests.rs"]
mod tests;
