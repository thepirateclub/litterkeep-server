//! Черновики: создание, замена и удаление по UID.
use super::auth::Auth;
use super::send::{MessageRequest, prepare_message};
use super::upstream::{blocking_failed, with_client};
use crate::api::AppState;
use crate::error::ApiError;
use axum::Json;
use axum::extract::{Path, State, rejection::JsonRejection};
use axum::http::StatusCode;
use serde::Serialize;
const DRAFTS: &str = "Drafts";
#[derive(Serialize)]
pub(crate) struct DraftResponse {
    pub(crate) mailbox: String,
    pub(crate) uid: u32,
}
pub(crate) async fn create_draft(
    State(state): State<AppState>,
    Auth(session): Auth,
    body: Result<Json<MessageRequest>, JsonRejection>,
) -> Result<(StatusCode, Json<DraftResponse>), ApiError> {
    let Json(request) = body?;
    let account = session.account.clone();
    let limit = state.config.max_body_bytes;
    let prepared =
        tokio::task::spawn_blocking(move || prepare_message(request, &account, limit, false))
            .await
            .map_err(blocking_failed)??;
    let message = prepared.message;
    let uid = with_client(&state, &session, move |client| {
        client.append(DRAFTS, &[], &message)
    })
    .await?;
    Ok((
        StatusCode::CREATED,
        Json(DraftResponse {
            mailbox: DRAFTS.to_owned(),
            uid,
        }),
    ))
}
pub(crate) async fn update_draft(
    State(state): State<AppState>,
    Auth(session): Auth,
    Path((mailbox, uid_text)): Path<(String, String)>,
    body: Result<Json<MessageRequest>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let uid = super::messages::parse_uid(&uid_text)?;
    let Json(request) = body?;
    let account = session.account.clone();
    let limit = state.config.max_body_bytes;
    let prepared =
        tokio::task::spawn_blocking(move || prepare_message(request, &account, limit, false))
            .await
            .map_err(blocking_failed)??;
    let message = prepared.message;
    with_client(&state, &session, move |client| {
        client.select(&mailbox)?;
        client.append(&mailbox, &[], &message)?;
        client.store_flags(uid, &[], &["\\Deleted".to_owned()])?;
        client.expunge()
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
pub(crate) async fn delete_draft(
    State(state): State<AppState>,
    Auth(session): Auth,
    Path((mailbox, uid_text)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let uid = super::messages::parse_uid(&uid_text)?;
    with_client(&state, &session, move |client| {
        client.select(&mailbox)?;
        client.store_flags(uid, &[], &["\\Deleted".to_owned()])?;
        client.expunge()
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
