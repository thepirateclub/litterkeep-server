//! Аутентификация: cookie сессии, вход, проверка сессии и выход.
use super::AppState;
use super::upstream::{blocking_failed, tls_of};
use crate::error::ApiError;
use crate::imap::{Client, ImapError};
use crate::session::{Session, SessionId};
use axum::extract::{FromRequestParts, State, rejection::JsonRejection};
use axum::http::request::Parts;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use std::sync::{Arc, PoisonError};
/// Имя cookie с идентификатором сессии.
pub const COOKIE_NAME: &str = "lk_session";
/// Сессия, извлеченная из cookie запроса.
pub struct Auth(pub Arc<Session>);
impl FromRequestParts<AppState> for Auth {
    type Rejection = ApiError;
    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let id = session_id(&parts.headers).ok_or(ApiError::Unauthorized)?;
        let session = state.sessions.get(&id).ok_or(ApiError::Unauthorized)?;
        state.sessions.touch(&id);
        Ok(Self(session))
    }
}
/// Ищет идентификатор сессии среди cookie заголовка Cookie.
pub fn session_id(headers: &HeaderMap) -> Option<SessionId> {
    for value in headers.get_all(header::COOKIE) {
        let Ok(text) = value.to_str() else { continue };
        for pair in text.split(';') {
            let Some((name, value)) = pair.trim().split_once('=') else {
                continue;
            };
            if name == COOKIE_NAME {
                return SessionId::parse(value);
            }
        }
    }
    None
}
/// Значение Set-Cookie с атрибутами сессии; max_age = 0 удаляет cookie.
pub fn cookie_text(value: &str, max_age: u64, secure: bool) -> String {
    format!(
        "{COOKIE_NAME}={value}; HttpOnly; SameSite=Strict; Path=/; Max-Age={max_age}{}",
        if secure { "; Secure" } else { "" }
    )
}
/// Проверяет, что запрос пришел по HTTPS за обратным прокси.
pub fn is_https(headers: &HeaderMap) -> bool {
    headers
        .get("x-forwarded-proto")
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.eq_ignore_ascii_case("https"))
}
fn set_cookie(response: &mut Response, cookie: &str) -> Result<(), ApiError> {
    let value = HeaderValue::from_str(cookie)
        .map_err(|_| ApiError::BadGateway("session cookie".to_owned()))?;
    response.headers_mut().insert(header::SET_COOKIE, value);
    Ok(())
}
/// Маршруты аутентификации.
pub fn routes() -> Router<AppState> {
    Router::new().route(
        "/api/session",
        get(get_session).post(create_session).delete(delete_session),
    )
}
async fn get_session(Auth(session): Auth) -> Json<serde_json::Value> {
    Json(serde_json::json!({ "account": session.account }))
}
async fn create_session(
    State(state): State<AppState>,
    headers: HeaderMap,
    body: Result<Json<serde_json::Value>, JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(body) = body?;
    let account = body["account"].as_str().unwrap_or("").to_owned();
    let password = body["password"]
        .as_str()
        .unwrap_or("")
        .to_owned()
        .into_bytes();
    if account.is_empty() || password.is_empty() {
        return Err(ApiError::BadRequest(
            "account and password are required".to_owned(),
        ));
    }
    // Просроченные сессии удаляются до подключения: их соединения освобождают лимит сервера.
    state.sessions.sweep();
    let attempt = password.clone();
    let login_account = account.clone();
    let config = Arc::clone(&state.config);
    let client = tokio::task::spawn_blocking(move || -> Result<Client, ImapError> {
        let mut client = Client::connect(&config.imap, &tls_of(&config), config.timeouts)?;
        client.login(&login_account, &attempt)?;
        Ok(client)
    })
    .await
    .map_err(blocking_failed)?
    .map_err(|_| ApiError::Unauthorized)?;
    let id = state
        .sessions
        .insert(account.clone(), password)
        .map_err(|_| ApiError::BadGateway("session id generation failed".to_owned()))?;
    let Some(session) = state.sessions.get(&id) else {
        return Err(ApiError::Unauthorized);
    };
    let mut slot = session.imap.lock().unwrap_or_else(PoisonError::into_inner);
    *slot = Some(client);
    let mut response = Json(serde_json::json!({ "account": account })).into_response();
    set_cookie(
        &mut response,
        &cookie_text(
            id.as_str(),
            state.config.session_ttl.as_secs(),
            is_https(&headers),
        ),
    )?;
    Ok(response)
}
async fn delete_session(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    let id = session_id(&headers).ok_or(ApiError::Unauthorized)?;
    let session = state.sessions.get(&id).ok_or(ApiError::Unauthorized)?;
    state.sessions.remove(&id);
    let turn = session.imap_turn.lock().await;
    let owned = Arc::clone(&session);
    let _ = tokio::task::spawn_blocking(move || {
        let mut slot = owned.imap.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(mut client) = slot.take() {
            let _ = client.logout();
        }
    })
    .await;
    drop(turn);
    let mut response = StatusCode::NO_CONTENT.into_response();
    set_cookie(&mut response, &cookie_text("", 0, is_https(&headers)))?;
    Ok(response)
}
#[cfg(test)]
#[path = "auth_tests.rs"]
mod auth_tests;
