//! Флаги, перенос и удаление писем в выбранной папке.
use super::auth::Auth;
use super::upstream::with_client;
use crate::api::AppState;
use crate::error::ApiError;
use axum::Json;
use axum::extract::{Path, State, rejection::JsonRejection};
use axum::http::StatusCode;
use serde::Deserialize;
#[derive(Deserialize)]
pub(crate) struct FlagsRequest {
    #[serde(default)]
    pub(crate) add: Vec<String>,
    #[serde(default)]
    pub(crate) remove: Vec<String>,
}
#[derive(Deserialize)]
pub(crate) struct MoveRequest {
    pub(crate) destination: String,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DeletePlan {
    MoveToTrash,
    Expunge,
}
pub(crate) fn delete_plan(mailbox: &str) -> DeletePlan {
    if mailbox.eq_ignore_ascii_case("Trash") {
        DeletePlan::Expunge
    } else {
        DeletePlan::MoveToTrash
    }
}
pub(crate) async fn set_flags(
    State(state): State<AppState>,
    Auth(session): Auth,
    Path((mailbox, uid_text)): Path<(String, String)>,
    body: Result<Json<FlagsRequest>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let uid = super::messages::parse_uid(&uid_text)?;
    let Json(request) = body?;
    with_client(&state, &session, move |client| {
        client.select(&mailbox)?;
        client.store_flags(uid, &request.add, &request.remove)
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
pub(crate) async fn move_message(
    State(state): State<AppState>,
    Auth(session): Auth,
    Path((mailbox, uid_text)): Path<(String, String)>,
    body: Result<Json<MoveRequest>, JsonRejection>,
) -> Result<StatusCode, ApiError> {
    let uid = super::messages::parse_uid(&uid_text)?;
    let Json(request) = body?;
    let destination = request.destination.trim().to_owned();
    if destination.is_empty() {
        return Err(ApiError::BadRequest("destination is required".to_owned()));
    }
    with_client(&state, &session, move |client| {
        client.select(&mailbox)?;
        client.move_message(uid, &destination)
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
pub(crate) async fn delete_message(
    State(state): State<AppState>,
    Auth(session): Auth,
    Path((mailbox, uid_text)): Path<(String, String)>,
) -> Result<StatusCode, ApiError> {
    let uid = super::messages::parse_uid(&uid_text)?;
    let plan = delete_plan(&mailbox);
    with_client(&state, &session, move |client| match plan {
        DeletePlan::MoveToTrash => {
            client.select(&mailbox)?;
            client.move_message(uid, "Trash")
        }
        DeletePlan::Expunge => {
            client.select(&mailbox)?;
            client.store_flags(uid, &[], &["\\Deleted".to_owned()])?;
            client.expunge()
        }
    })
    .await?;
    Ok(StatusCode::NO_CONTENT)
}
