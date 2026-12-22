# Задача T17: эндпоинты письма и вложений

Часть плана реализации веб-почты. Сначала прочитайте [README.md](README.md): в нём изложены глобальные ограничения, общий контракт, формы JSON и факты о сервере.

**Файлы:**
- Создать: `webmail/src/api/messages.rs`, `webmail/src/api/messages_tests.rs`
- Изменить: `webmail/src/api/mod.rs`
**Интерфейсы:**
- Использует: `api::auth::Auth` и `api::upstream::with_client` из T15, `mime_view::{Attachment, MessageView, build}` из T11, `Client::{fetch_message, fetch_part, fetch_summaries}` из T7.
- Предоставляет: `api::messages::{routes, build_message_detail, parse_uid, parse_section, content_disposition, attachment_headers}`; обработчики используют правило T15 для работы с IMAP. В обработчиках этой задачи вместо `serde_json::Value` разрешены типизированные DTO с `#[derive(Serialize)]`, если форма JSON остаётся такой же, как в разделе README, а тесты этой задачи проходят без изменений.
- [ ] **Шаг 1: Написать падающие тесты**
Создайте `webmail/src/api/messages_tests.rs`:
```rust
use super::*;
#[test]
fn attachment_headers_escape_names_and_reject_unknown_sections() {
    let item = Attachment { section: "2".to_owned(), filename: "we\"ird\\a.pdf".to_owned(), media_type: "application/pdf".to_owned(), size: Some(1024) };
    let (kind, disposition) = attachment_headers(std::slice::from_ref(&item), "2").expect("headers");
    assert_eq!(kind, "application/pdf");
    assert_eq!(disposition, "attachment; filename=\"we\\\"ird\\\\a.pdf\"");
    assert_eq!(content_disposition("a\r\nb.txt"), "attachment; filename=\"ab.txt\"");
    assert_eq!(attachment_headers(std::slice::from_ref(&item), "9"), Err(ApiError::NotFound));
    assert_eq!(parse_uid("12"), Ok(12));
    assert!(matches!(parse_uid("0"), Err(ApiError::BadRequest(_))));
    assert_eq!(parse_section("1.2"), Ok("1.2".to_owned()));
    assert!(matches!(parse_section("1..2"), Err(ApiError::BadRequest(_))));
}
```
Создайте `webmail/src/api/messages.rs` только с комментарием модуля и объявлением тестового модуля; добавьте `mod messages;` в `webmail/src/api/mod.rs`.
- [ ] **Шаг 2: Запустить тесты и убедиться, что они падают**
Запуск: `cargo test --locked -p litterkeep-webmail --lib messages`
Ожидается: FAIL, неразрешённые имена `attachment_headers`, `content_disposition`, `parse_uid`, `parse_section`.
- [ ] **Шаг 3: Написать реализацию**
Замените `webmail/src/api/messages.rs`:
```rust
//! Карточка письма и вложения.
use super::AppState;
use super::auth::Auth;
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
    text.parse::<u32>().ok().filter(|uid| *uid > 0).ok_or_else(|| ApiError::BadRequest("uid must be a positive integer".to_owned()))
}
/// Проверяет MIME-секцию: положительные числа через точку.
pub fn parse_section(text: &str) -> Result<String, ApiError> {
    let valid = !text.is_empty() && text.split('.').all(|part| !part.is_empty() && part.bytes().all(|byte| byte.is_ascii_digit())
        && matches!(part.parse::<u32>(), Ok(number) if number > 0));
    if valid { Ok(text.to_owned()) } else { Err(ApiError::BadRequest("invalid section".to_owned())) }
}
/// Собирает карточку письма из представления и флагов.
pub fn build_message_detail(uid: u32, flags: Vec<String>, view: MessageView) -> Value {
    let MessageView { headers, from, to, cc, subject, date, text, html, attachments } = view;
    json!({
        "uid": uid, "headers": headers.into_iter().map(|(name, value)| json!({ "name": name, "value": value })).collect::<Vec<_>>(),
        "attachments": attachments.into_iter().map(|item| json!({ "section": item.section, "filename": item.filename, "mediaType": item.media_type, "size": item.size })).collect::<Vec<_>>(),
        "from": from, "to": to, "cc": cc, "subject": subject, "date": date, "text": text, "html": html, "flags": flags,
    })
}
/// Собирает Content-Disposition с экранированным именем файла.
pub fn content_disposition(filename: &str) -> String {
    let escaped = filename.replace('\\', "\\\\").replace('"', "\\\"").replace(char::is_control, "");
    format!("attachment; filename=\"{escaped}\"")
}
/// Заголовки вложения по секции; неизвестная секция дает 404.
pub fn attachment_headers(attachments: &[Attachment], section: &str) -> Result<(String, String), ApiError> {
    let item = attachments.iter().find(|item| item.section == section).ok_or(ApiError::NotFound)?;
    Ok((item.media_type.clone(), content_disposition(&item.filename)))
}
/// Маршруты письма и вложений.
pub fn routes() -> Router<AppState> {
    Router::new().route("/api/mailboxes/{name}/messages/{uid}", get(get_message))
        .route("/api/mailboxes/{name}/messages/{uid}/parts/{section}", get(get_attachment))
}
async fn get_message(
    State(state): State<AppState>, Auth(session): Auth, Path((name, uid_text)): Path<(String, String)>,
) -> Result<Json<Value>, ApiError> {
    let uid = parse_uid(&uid_text)?;
    let found = with_client(&state, &session, move |client| {
        client.select_readonly(&name)?;
        let Some(summary) = client.fetch_summaries(&[uid])?.into_iter().next() else { return Ok(None) };
        let raw = client.fetch_message(uid)?;
        let view = mime_view::build(&raw).map_err(|_| ImapError::Protocol("message cannot be parsed".to_owned()))?;
        Ok(Some((summary.flags, view)))
    }).await?;
    let Some((flags, view)) = found else { return Err(ApiError::NotFound) };
    Ok(Json(build_message_detail(uid, flags, view)))
}
async fn get_attachment(
    State(state): State<AppState>, Auth(session): Auth, Path((name, uid_text, section_text)): Path<(String, String, String)>,
) -> Result<Response, ApiError> {
    let uid = parse_uid(&uid_text)?;
    let section = parse_section(&section_text)?;
    let part_section = section.clone();
    let found = with_client(&state, &session, move |client| {
        client.select_readonly(&name)?;
        if client.fetch_summaries(&[uid])?.is_empty() { return Ok(None); }
        let raw = client.fetch_message(uid)?;
        let view = mime_view::build(&raw).map_err(|_| ImapError::Protocol("message cannot be parsed".to_owned()))?;
        // Неизвестная секция даёт 404 до обращения к серверу: на отсутствующую секцию он отвечает NO.
        if !view.attachments.iter().any(|item| item.section == part_section) { return Ok(None); }
        Ok(Some((view, client.fetch_part(uid, &part_section)?)))
    }).await?;
    let Some((view, bytes)) = found else { return Err(ApiError::NotFound) };
    let (content_type, disposition) = attachment_headers(&view.attachments, &section)?;
    let mut response = Response::new(Body::from(bytes));
    let headers = response.headers_mut();
    let _ = headers.insert(header::CONTENT_TYPE, HeaderValue::from_bytes(content_type.as_bytes()).unwrap_or_else(|_| HeaderValue::from_static("application/octet-stream")));
    let _ = headers.insert(header::CONTENT_DISPOSITION, HeaderValue::from_bytes(disposition.as_bytes()).unwrap_or_else(|_| HeaderValue::from_static("attachment")));
    let _ = headers.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    Ok(response)
}
#[cfg(test)]
#[path = "messages_tests.rs"]
mod messages_tests;
```
В `webmail/src/api/mod.rs` добавьте `.merge(messages::routes())` рядом с остальными объединениями маршрутов.
- [ ] **Шаг 4: Запустить тесты и проверки**
Запуск: `cargo test --locked -p litterkeep-webmail --lib messages` - Ожидается: PASS, 1 тест.
Запуск: `cargo test --locked -p litterkeep-webmail --lib` - Ожидается: PASS, все тесты webmail; итог равен итогу T14 плюс 5.
Запуск: `cargo fmt --all`, `cargo fmt --all -- --check`, `cargo clippy --locked -p litterkeep-webmail --all-targets -- -D warnings`.
- [ ] **Шаг 5: Коммит**
Запустите `git add webmail` и `git commit -m "feat: add webmail message endpoints"`.
