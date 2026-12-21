//! Карточка письма и вложения.

use super::AppState;
use super::auth::Auth;
use super::flags;
use super::upstream::with_client;
use crate::error::ApiError;
use crate::imap::ImapError;
use crate::mime_view::{self, Attachment, MessageView};
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{HeaderValue, header};
use axum::response::Response;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};

/// Разбирает UID из пути; ноль и нечисловые значения отклоняются.
pub fn parse_uid(text: &str) -> Result<u32, ApiError> {
    text.parse::<u32>()
        .ok()
        .filter(|uid| *uid > 0)
        .ok_or_else(|| ApiError::BadRequest("uid must be a positive integer".to_owned()))
}

/// Проверяет MIME-секцию: положительные числа через точку.
pub fn parse_section(text: &str) -> Result<String, ApiError> {
    let valid = !text.is_empty()
        && text.split('.').all(|part| {
            !part.is_empty()
                && part.bytes().all(|byte| byte.is_ascii_digit())
                && matches!(part.parse::<u32>(), Ok(number) if number > 0)
        });
    if valid {
        Ok(text.to_owned())
    } else {
        Err(ApiError::BadRequest("invalid section".to_owned()))
    }
}

/// Собирает карточку письма из представления и флагов.
pub fn build_message_detail(uid: u32, flags: Vec<String>, view: MessageView) -> Value {
    let MessageView {
        headers,
        from,
        to,
        cc,
        subject,
        date,
        text,
        html,
        attachments,
    } = view;
    json!({
        "uid": uid,
        "headers": headers
            .into_iter()
            .map(|(name, value)| json!({ "name": name, "value": value }))
            .collect::<Vec<_>>(),
        "attachments": attachments
            .into_iter()
            .map(|item| json!({
                "section": item.section,
                "filename": item.filename,
                "mediaType": item.media_type,
                "size": item.size,
            }))
            .collect::<Vec<_>>(),
        "from": from,
        "to": to,
        "cc": cc,
        "subject": subject,
        "date": date,
        "text": text,
        "html": html,
        "flags": flags,
    })
}

/// Собирает Content-Disposition с экранированным именем файла.
pub fn content_disposition(filename: &str) -> String {
    let escaped = filename
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace(char::is_control, "");
    format!("attachment; filename=\"{escaped}\"")
}

/// Заголовки вложения по секции; неизвестная секция дает 404.
pub fn attachment_headers(
    attachments: &[Attachment],
    section: &str,
) -> Result<(String, String), ApiError> {
    let item = attachments
        .iter()
        .find(|item| item.section == section)
        .ok_or(ApiError::NotFound)?;
    Ok((item.media_type.clone(), content_disposition(&item.filename)))
}

/// Маршруты письма и вложений.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/mailboxes/{name}/messages/{uid}",
            get(get_message).delete(flags::delete_message),
        )
        .route(
            "/api/mailboxes/{name}/messages/{uid}/parts/{section}",
            get(get_attachment),
        )
}

async fn get_message(
    State(state): State<AppState>,
    Auth(session): Auth,
    Path((name, uid_text)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    let uid = parse_uid(&uid_text)?;
    let found = with_client(&state, &session, move |client| {
        client.select_readonly(&name)?;
        let Some(summary) = client.fetch_summaries(&[uid])?.into_iter().next() else {
            return Ok(None);
        };
        let raw = client.fetch_message(uid)?;
        let view = mime_view::build(&raw)
            .map_err(|_| ImapError::Protocol("message cannot be parsed".to_owned()))?;
        Ok(Some((summary.flags, view)))
    })
    .await?;
    let Some((flags, view)) = found else {
        return Err(ApiError::NotFound);
    };
    Ok(Json(build_message_detail(uid, flags, view)))
}

async fn get_attachment(
    State(state): State<AppState>,
    Auth(session): Auth,
    Path((name, uid_text, section_text)): Path<(String, String, String)>,
) -> Result<Response, ApiError> {
    let uid = parse_uid(&uid_text)?;
    let section = parse_section(&section_text)?;
    let part_section = section.clone();
    let found = with_client(&state, &session, move |client| {
        client.select_readonly(&name)?;
        if client.fetch_summaries(&[uid])?.is_empty() {
            return Ok(None);
        }
        let raw = client.fetch_message(uid)?;
        let view = mime_view::build(&raw)
            .map_err(|_| ImapError::Protocol("message cannot be parsed".to_owned()))?;
        // Неизвестная секция дает 404 до декодирования: список секций приходит из разбора письма.
        if !view
            .attachments
            .iter()
            .any(|item| item.section == part_section)
        {
            return Ok(None);
        }
        let bytes = mime_view::attachment_body(&raw, &part_section)
            .map_err(|_| ImapError::Protocol("attachment cannot be decoded".to_owned()))?
            .ok_or_else(|| ImapError::Protocol("attachment body is missing".to_owned()))?;
        Ok(Some((view, bytes)))
    })
    .await?;
    let Some((view, bytes)) = found else {
        return Err(ApiError::NotFound);
    };
    let (content_type, disposition) = attachment_headers(&view.attachments, &section)?;
    let mut response = Response::new(Body::from(bytes));
    let headers = response.headers_mut();
    let _ = headers.insert(
        header::CONTENT_TYPE,
        HeaderValue::from_bytes(content_type.as_bytes())
            .unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")),
    );
    let _ = headers.insert(
        header::CONTENT_DISPOSITION,
        HeaderValue::from_bytes(disposition.as_bytes())
            .unwrap_or_else(|_| HeaderValue::from_static("attachment")),
    );
    let _ = headers.insert(
        "x-content-type-options",
        HeaderValue::from_static("nosniff"),
    );
    Ok(response)
}

#[cfg(test)]
#[path = "messages_tests.rs"]
mod messages_tests;
