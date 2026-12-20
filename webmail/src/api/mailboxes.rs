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
pub struct ListParams {
    pub page: Option<String>,
    pub query: Option<String>,
}

/// Разобранные страница и строка поиска.
#[derive(Debug, Eq, PartialEq)]
pub struct ParsedList {
    pub page: u32,
    pub query: String,
}

/// Разбирает page и query; отсутствующая страница равна первой.
pub fn parse_list_params(page: Option<&str>, query: Option<&str>) -> Result<ParsedList, ApiError> {
    let page = match page.unwrap_or("") {
        "" => 1,
        text => text
            .parse::<u32>()
            .ok()
            .filter(|value| *value >= 1)
            .ok_or_else(|| ApiError::BadRequest("page must be a positive integer".to_owned()))?,
    };
    Ok(ParsedList {
        page,
        query: query.unwrap_or("").trim().to_owned(),
    })
}

/// Число пропускаемых новых писем и размер окна для страницы.
pub fn page_window(page: u32) -> (u32, u32) {
    (page.saturating_sub(1).saturating_mul(PAGE_SIZE), PAGE_SIZE)
}

/// Строит критерий поиска по теме, отправителю, получателю и телу.
pub fn search_criteria(query: &str) -> String {
    let text = query.trim();
    if text.is_empty() {
        return "ALL".to_owned();
    }
    let escaped = text
        .replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace(char::is_control, "");
    format!(
        "OR (OR SUBJECT \"{escaped}\" FROM \"{escaped}\") (OR TO \"{escaped}\" BODY \"{escaped}\")"
    )
}

/// Собирает ответ списка писем; письма упорядочены по убыванию UID.
pub fn build_message_list(
    mailbox: &str,
    page: u32,
    total: u32,
    mut summaries: Vec<MessageSummary>,
) -> Value {
    summaries.sort_by_key(|item| std::cmp::Reverse(item.uid));
    let messages: Vec<Value> = summaries
        .iter()
        .map(|item| {
            json!({
                "uid": item.uid,
                "from": format_addresses(&item.envelope.from),
                "to": format_addresses(&item.envelope.to),
                "subject": item.envelope.subject,
                "date": item.envelope.date,
                "flags": item.flags,
                "hasAttachment": item.has_attachment,
            })
        })
        .collect();
    json!({
        "mailbox": mailbox,
        "page": page,
        "pageSize": PAGE_SIZE,
        "total": total,
        "messages": messages,
    })
}

fn format_addresses(addresses: &[Address]) -> String {
    addresses
        .iter()
        .map(|address| {
            let plain = if address.host.is_empty() {
                address.mailbox.clone()
            } else {
                format!("{}@{}", address.mailbox, address.host)
            };
            if address.name.is_empty() {
                plain
            } else {
                format!("{} <{plain}>", address.name)
            }
        })
        .collect::<Vec<_>>()
        .join(", ")
}

fn mailbox_json(mailbox: Mailbox) -> Value {
    json!({
        "name": mailbox.name,
        "attributes": mailbox.attributes,
        "messages": mailbox.messages,
        "unseen": mailbox.unseen,
    })
}

/// Маршруты папок и списка писем.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/api/mailboxes", get(list_mailboxes))
        .route("/api/mailboxes/{name}/messages", get(list_messages))
}

async fn list_mailboxes(
    State(state): State<AppState>,
    Auth(session): Auth,
) -> Result<Json<Value>, ApiError> {
    let mailboxes = with_client(&state, &session, |client| client.list_mailboxes()).await?;
    Ok(Json(json!({
        "mailboxes": mailboxes.into_iter().map(mailbox_json).collect::<Vec<Value>>(),
    })))
}

async fn list_messages(
    State(state): State<AppState>,
    Auth(session): Auth,
    Path(name): Path<String>,
    Query(params): Query<ListParams>,
) -> Result<Json<Value>, ApiError> {
    let list = parse_list_params(params.page.as_deref(), params.query.as_deref())?;
    let (skip, count) = page_window(list.page);
    let criteria = search_criteria(&list.query);
    let mailbox = name.clone();
    let (total, summaries) = with_client(&state, &session, move |client| {
        client.select_readonly(&mailbox)?;
        let found = client.search_uids(&criteria, skip, count)?;
        let summaries = if found.uids.is_empty() {
            Vec::new()
        } else {
            client.fetch_summaries(&found.uids)?
        };
        Ok((found.total, summaries))
    })
    .await?;
    Ok(Json(build_message_list(&name, list.page, total, summaries)))
}

#[cfg(test)]
#[path = "mailboxes_tests.rs"]
mod mailboxes_tests;
