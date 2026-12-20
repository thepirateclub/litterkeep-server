//! Отправка письма: сборка MIME, SMTP и копия в Sent.
use super::auth::Auth;
use super::upstream::{blocking_failed, tls_of, with_client};
use crate::api::AppState;
use crate::compose::{Outgoing, OutgoingAttachment, build, build_draft};
use crate::error::ApiError;
use crate::smtp::{SmtpClient, SmtpError};
use axum::Json;
use axum::extract::{State, rejection::JsonRejection};
use axum::http::StatusCode;
use litterkeep_server::mime::decode_base64;
use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};
#[derive(Deserialize)]
pub(crate) struct AttachmentRequest {
    pub(crate) filename: String,
    #[serde(rename = "mediaType")]
    pub(crate) media_type: String,
    pub(crate) content: String,
}
#[derive(Deserialize)]
pub(crate) struct MessageRequest {
    pub(crate) to: Vec<String>,
    #[serde(default)]
    pub(crate) cc: Vec<String>,
    #[serde(default)]
    pub(crate) bcc: Vec<String>,
    pub(crate) subject: String,
    pub(crate) text: String,
    #[serde(rename = "inReplyTo", default)]
    pub(crate) in_reply_to: Option<String>,
    #[serde(default)]
    pub(crate) references: Vec<String>,
    #[serde(default)]
    pub(crate) attachments: Vec<AttachmentRequest>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct SentResponse {
    pub(crate) sent_uid: u32,
}
pub(crate) struct Prepared {
    pub(crate) outgoing: Outgoing,
    pub(crate) message: Vec<u8>,
}
/// Переводит запрос в исходящее письмо, декодируя вложения из Base64.
pub(crate) fn outgoing_from(
    request: MessageRequest,
    account: &str,
    limit: usize,
    require_recipients: bool,
) -> Result<Outgoing, ApiError> {
    if require_recipients
        && request.to.is_empty()
        && request.cc.is_empty()
        && request.bcc.is_empty()
    {
        return Err(ApiError::BadRequest("no recipients".to_owned()));
    }
    let mut total = request.text.len();
    let mut attachments = Vec::with_capacity(request.attachments.len());
    for attachment in request.attachments {
        let bytes = decode_base64(attachment.content.as_bytes()).map_err(|message| {
            ApiError::BadRequest(format!("invalid attachment base64: {message}"))
        })?;
        total = total.saturating_add(bytes.len());
        if total > limit {
            return Err(ApiError::PayloadTooLarge);
        }
        attachments.push(OutgoingAttachment {
            filename: attachment.filename,
            media_type: attachment.media_type,
            bytes,
        });
    }
    Ok(Outgoing {
        from: account.to_owned(),
        to: request.to,
        cc: request.cc,
        bcc: request.bcc,
        subject: request.subject,
        text: request.text,
        in_reply_to: request.in_reply_to,
        references: request.references,
        attachments,
    })
}
fn boundary_seed(account: &str) -> String {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_nanos())
        .unwrap_or(0);
    format!("{account}-{nanos}")
}
/// Собирает исходящее письмо и проверяет лимит размера готовых байтов.
pub(crate) fn prepare_message(
    request: MessageRequest,
    account: &str,
    limit: usize,
    require_recipients: bool,
) -> Result<Prepared, ApiError> {
    let outgoing = outgoing_from(request, account, limit, require_recipients)?;
    let assembled = match require_recipients {
        true => build(&outgoing, &boundary_seed(account)),
        false => build_draft(&outgoing, &boundary_seed(account)),
    };
    let message = assembled
        .map_err(|error| ApiError::BadRequest(format!("cannot assemble message: {error:?}")))?;
    if message.len() > limit {
        return Err(ApiError::PayloadTooLarge);
    }
    Ok(Prepared { outgoing, message })
}
fn recipients_of(outgoing: &Outgoing) -> Vec<String> {
    let mut recipients = outgoing.to.clone();
    recipients.extend(outgoing.cc.iter().cloned());
    recipients.extend(outgoing.bcc.iter().cloned());
    recipients
}
fn smtp_gateway(error: SmtpError) -> ApiError {
    match error {
        SmtpError::Rejected { code, text } => ApiError::BadGateway(format!("{code} {text}")),
        SmtpError::Protocol(message) => ApiError::BadGateway(message),
        SmtpError::Io(error) => ApiError::BadGateway(error.to_string()),
    }
}
pub(crate) async fn send_message(
    State(state): State<AppState>,
    Auth(session): Auth,
    body: Result<Json<MessageRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<SentResponse>), ApiError> {
    let Json(request) = body?;
    let account = session.account.clone();
    let limit = state.config.max_body_bytes;
    let prepared =
        tokio::task::spawn_blocking(move || prepare_message(request, &account, limit, true))
            .await
            .map_err(blocking_failed)??;
    let from = prepared.outgoing.from.clone();
    let recipients = recipients_of(&prepared.outgoing);
    let payload = prepared.message.clone();
    let config = state.config.clone();
    let password = session.password.clone();
    let sender = session.account.clone();
    tokio::task::spawn_blocking(move || -> Result<(), ApiError> {
        let tls = tls_of(&config);
        let mut smtp =
            SmtpClient::connect(&config.smtp, &tls, config.timeouts, &config.server_name)
                .map_err(smtp_gateway)?;
        let outcome = smtp
            .authenticate(&sender, &password)
            .and_then(|()| smtp.send(&from, &recipients, &payload));
        let _ = smtp.quit();
        outcome.map_err(smtp_gateway)
    })
    .await
    .map_err(blocking_failed)??;
    let message = prepared.message;
    let sent_uid = with_client(&state, &session, move |client| {
        client.append("Sent", &["\\Seen".to_owned()], &message)
    })
    .await?;
    Ok((StatusCode::CREATED, Json(SentResponse { sent_uid })))
}
