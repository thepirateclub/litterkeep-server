# Задача T16: эндпоинты папок и списка писем

Часть плана реализации веб-почты. Сначала прочитайте [README.md](README.md): в нём изложены глобальные ограничения, общий контракт, формы JSON и факты о сервере.

**Файлы:**
- Создать: `webmail/src/api/mailboxes.rs`, `webmail/src/api/mailboxes_tests.rs`
- Изменить: `webmail/src/api/mod.rs`
**Интерфейсы:**
- Использует: `api::auth::Auth` и `api::upstream::with_client` из T15, `imap::mailbox::Mailbox` из T6, `imap::fetch::{Address, MessageSummary}` из T5, `Client::{select_readonly, search_uids, fetch_summaries}` из T6 и T7.
- Предоставляет: `api::mailboxes::{routes, PAGE_SIZE, ListParams, ParsedList, parse_list_params, page_window, search_criteria, build_message_list}`. `page_window(page) -> (skip, count)` при `skip = (page - 1) * PAGE_SIZE`; `search_uids(criteria, skip, count)` возвращает `SearchPage { uids, total }` с UID по возрастанию и `total` из ESEARCH COUNT; `build_message_list` сортирует письма по UID по убыванию; `Path<String>` уже декодирует имя папки из percent-кодирования. В обработчиках этой задачи вместо `serde_json::Value` разрешены типизированные DTO с `#[derive(Serialize)]`, если форма JSON остаётся такой же, как в разделе README, а тесты этой задачи проходят без изменений.
- [ ] **Шаг 1: Написать падающие тесты**
Создайте `webmail/src/api/mailboxes_tests.rs`:
```rust
use super::*;
use crate::api::test_state;
use crate::imap::fetch::Envelope;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use std::path::PathBuf;
use std::time::Duration;
use tower::ServiceExt;
fn summary(uid: u32, name: &str) -> MessageSummary {
    let address = |name: &str, mailbox: &str| Address { name: name.to_owned(), mailbox: mailbox.to_owned(), host: "litterkeep.test".to_owned() };
    MessageSummary {
        uid, flags: vec!["\\Seen".to_owned()],
        envelope: Envelope {
            date: "2026-12-20T14:05:00Z".to_owned(), subject: format!("Subject {uid}"), from: vec![address(name, "peer")], to: vec![address("", "alice")],
            cc: Vec::new(), bcc: Vec::new(), in_reply_to: String::new(), message_id: String::new(),
        },
        has_attachment: false,
    }
}
#[test]
fn list_parameters_window_and_message_list() {
    assert_eq!(parse_list_params(None, None), Ok(ParsedList { page: 1, query: String::new() }));
    assert_eq!(parse_list_params(Some("3"), Some(" invoice ")), Ok(ParsedList { page: 3, query: "invoice".to_owned() }));
    assert!(matches!(parse_list_params(Some("0"), None), Err(ApiError::BadRequest(_))));
    assert_eq!(page_window(1), (0, 50));
    assert_eq!(page_window(3), (100, 50));
    assert_eq!(search_criteria(""), "ALL");
    assert_eq!(search_criteria("invoice"), "OR (OR SUBJECT \"invoice\" FROM \"invoice\") (OR TO \"invoice\" BODY \"invoice\")");
    assert!(search_criteria("a\"b\r\nc").contains("SUBJECT \"a\\\"bc\""));
    let list = build_message_list("INBOX", 2, 12, vec![summary(3, "Peer"), summary(5, "")]);
    assert_eq!(list["pageSize"], 50);
    assert_eq!(list["total"], 12);
    assert_eq!(list["messages"][0]["uid"], 5);
    assert_eq!(list["messages"][0]["from"], "peer@litterkeep.test");
    assert_eq!(list["messages"][1]["from"], "Peer <peer@litterkeep.test>");
    assert_eq!(list["messages"][0]["to"], "alice@litterkeep.test");
}
#[tokio::test]
async fn mailboxes_without_session_are_unauthorized() {
    let state = test_state(PathBuf::new(), Duration::from_secs(60));
    for uri in ["/api/mailboxes", "/api/mailboxes/INBOX/messages?page=1"] {
        let request = Request::builder().uri(uri).body(Body::empty()).expect("request");
        let response = crate::api::router(state.clone()).oneshot(request).await.expect("response");
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }
}
```
Создайте `webmail/src/api/mailboxes.rs` только с комментарием модуля и объявлением тестового модуля; добавьте `mod mailboxes;` в `webmail/src/api/mod.rs`.
- [ ] **Шаг 2: Запустить тесты и убедиться, что они падают**
Запуск: `cargo test --locked -p litterkeep-webmail --lib mailboxes`
Ожидается: FAIL, неразрешённые имена `parse_list_params`, `ParsedList`, `page_window`, `search_criteria`, `build_message_list`.
- [ ] **Шаг 3: Написать реализацию**
Замените `webmail/src/api/mailboxes.rs`:
```rust
//! Папки и список писем.
use super::AppState;
use super::auth::Auth;
use super::upstream::with_client;
use crate::error::ApiError;
use crate::imap::fetch::{Address, MessageSummary};
use crate::imap::mailbox::Mailbox;
use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
/// Размер страницы списка писем.
pub const PAGE_SIZE: u32 = 50;
/// Параметры списка из строки запроса.
#[derive(Deserialize)]
pub struct ListParams { pub page: Option<String>, pub query: Option<String> }
/// Разобранные страница и строка поиска.
#[derive(Debug, Eq, PartialEq)]
pub struct ParsedList { pub page: u32, pub query: String }
/// Разбирает page и query; отсутствующая страница равна первой.
pub fn parse_list_params(page: Option<&str>, query: Option<&str>) -> Result<ParsedList, ApiError> {
    let page = match page.unwrap_or("") {
        "" => 1,
        text => text.parse::<u32>().ok().filter(|value| *value >= 1)
            .ok_or_else(|| ApiError::BadRequest("page must be a positive integer".to_owned()))?,
    };
    Ok(ParsedList { page, query: query.unwrap_or("").trim().to_owned() })
}
/// Число пропускаемых новых писем и размер окна для страницы.
pub fn page_window(page: u32) -> (u32, u32) { (page.saturating_sub(1).saturating_mul(PAGE_SIZE), PAGE_SIZE) }
/// Строит критерий поиска по теме, отправителю, получателю и телу.
pub fn search_criteria(query: &str) -> String {
    let text = query.trim();
    if text.is_empty() { return "ALL".to_owned(); }
    let escaped = text.replace('\\', "\\\\").replace('"', "\\\"").replace(char::is_control, "");
    format!("OR (OR SUBJECT \"{escaped}\" FROM \"{escaped}\") (OR TO \"{escaped}\" BODY \"{escaped}\")")
}
/// Собирает ответ списка писем; письма упорядочены по убыванию UID.
pub fn build_message_list(mailbox: &str, page: u32, total: u32, mut summaries: Vec<MessageSummary>) -> Value {
    summaries.sort_by(|left, right| right.uid.cmp(&left.uid));
    let messages: Vec<Value> = summaries.iter().map(|item| json!({
        "uid": item.uid, "from": format_addresses(&item.envelope.from), "to": format_addresses(&item.envelope.to),
        "subject": item.envelope.subject, "date": item.envelope.date, "flags": item.flags, "hasAttachment": item.has_attachment,
    })).collect();
    json!({ "mailbox": mailbox, "page": page, "pageSize": PAGE_SIZE, "total": total, "messages": messages })
}
fn format_addresses(addresses: &[Address]) -> String {
    addresses.iter().map(|address| {
        let plain = if address.host.is_empty() { address.mailbox.clone() } else { format!("{}@{}", address.mailbox, address.host) };
        if address.name.is_empty() { plain } else { format!("{} <{plain}>", address.name) }
    }).collect::<Vec<_>>().join(", ")
}
fn mailbox_json(mailbox: Mailbox) -> Value { json!({ "name": mailbox.name, "attributes": mailbox.attributes, "messages": mailbox.messages, "unseen": mailbox.unseen }) }
/// Маршруты папок и списка писем.
pub fn routes() -> Router<AppState> {
    Router::new().route("/api/mailboxes", get(list_mailboxes)).route("/api/mailboxes/{name}/messages", get(list_messages))
}
async fn list_mailboxes(State(state): State<AppState>, Auth(session): Auth) -> Result<Json<Value>, ApiError> {
    let mailboxes = with_client(&state, &session, |client| client.list_mailboxes()).await?;
    Ok(Json(json!({ "mailboxes": mailboxes.into_iter().map(mailbox_json).collect::<Vec<Value>>() })))
}
async fn list_messages(
    State(state): State<AppState>, Auth(session): Auth, Path(name): Path<String>, Query(params): Query<ListParams>,
) -> Result<Json<Value>, ApiError> {
    let list = parse_list_params(params.page.as_deref(), params.query.as_deref())?;
    let (skip, count) = page_window(list.page);
    let criteria = search_criteria(&list.query);
    let mailbox = name.clone();
    let (total, summaries) = with_client(&state, &session, move |client| {
        client.select_readonly(&mailbox)?;
        let found = client.search_uids(&criteria, skip, count)?;
        let summaries = if found.uids.is_empty() { Vec::new() } else { client.fetch_summaries(&found.uids)? };
        Ok((found.total, summaries))
    }).await?;
    Ok(Json(build_message_list(&name, list.page, total, summaries)))
}
#[cfg(test)]
#[path = "mailboxes_tests.rs"]
mod mailboxes_tests;
```
В `webmail/src/api/mod.rs` добавьте `.merge(mailboxes::routes())` рядом с объединением маршрутов auth.
- [ ] **Шаг 4: Запустить тесты и проверки**
Запуск: `cargo test --locked -p litterkeep-webmail --lib mailboxes` - Ожидается: PASS, 2 теста.
Запуск: `cargo test --locked -p litterkeep-webmail --lib` - Ожидается: PASS, все тесты webmail; итог равен итогу T14 плюс 4.
Запуск: `cargo fmt --all`, `cargo fmt --all -- --check`, `cargo clippy --locked -p litterkeep-webmail --all-targets -- -D warnings`.
- [ ] **Шаг 5: Коммит**
Запустите `git add webmail` и `git commit -m "feat: add webmail mailbox and list endpoints"`.
