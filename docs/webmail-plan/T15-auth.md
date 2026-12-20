# Task T15: Auth endpoints

Part of the webmail implementation plan. Read [README.md](README.md) first: it holds the global constraints, the shared contract, the JSON shapes and the server facts.

**Files:**
- Create: `webmail/src/api/upstream.rs`, `webmail/src/api/auth.rs`, `webmail/src/api/auth_tests.rs`
- Modify: `webmail/src/api/mod.rs`
**Interfaces:**
- Consumes: `api::{AppState, router, test_state}` from T14, `imap::{Client, ImapError, Status}` from T4, `net::TlsConfig` from T3, `session::{Session, SessionId}` from T13.
- Produces: `api::upstream::{with_client, map_imap_error, tls_of, blocking_failed}`, `api::auth::{Auth, COOKIE_NAME, session_id, cookie_text, is_https, routes}`. IMAP rule reused by T16 to T18: the work runs in `spawn_blocking`, the client is taken from `session.imap`, and without a client or after `ImapError::Io` a new `Client::connect` plus `login` runs with the session credentials, the command is repeated once, and a failed repeat answers 401; `ImapError::Rejected` whose text contains `nonexistent` or `does not exist` gives 404.
- [ ] **Step 1: Write the failing tests**
Create `webmail/src/api/auth_tests.rs`:
```rust
use super::*;
use crate::api::{test_state, upstream::{blocking_failed, map_imap_error, tls_of}};
use crate::imap::{ImapError, Status};
use axum::body::Body;
use axum::extract::FromRequestParts;
use axum::http::Request;
use std::path::PathBuf;
use tower::ServiceExt;
fn request(method: &str, uri: &str, cookie: Option<&str>) -> Request<Body> {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(cookie) = cookie { builder = builder.header(header::COOKIE, cookie); }
    builder.body(Body::empty()).expect("request")
}
#[test]
fn cookies_and_errors_follow_the_contract() {
    let value = SessionId::parse("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef").expect("id");
    assert_eq!(cookie_text(value.as_str(), 28800, false), format!("lk_session={}; HttpOnly; SameSite=Strict; Path=/; Max-Age=28800", value.as_str()));
    assert!(cookie_text(value.as_str(), 28800, true).ends_with("; Secure"));
    assert_eq!(cookie_text("", 0, false), "lk_session=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0");
    let mut headers = HeaderMap::new();
    assert_eq!(session_id(&headers), None);
    headers.insert(header::COOKIE, HeaderValue::from_str(&format!("theme=dark; lk_session={}; x=1", value.as_str())).expect("cookie"));
    assert_eq!(session_id(&headers), Some(value));
    headers.insert("x-forwarded-proto", HeaderValue::from_static("https"));
    assert!(is_https(&headers));
    let missing = ImapError::Rejected { status: Status::No, text: "mailbox does not exist".to_owned() };
    assert_eq!(map_imap_error(missing), ApiError::NotFound);
    assert_eq!(tls_of(&test_state(PathBuf::new(), std::time::Duration::ZERO).config).server_name, "mail.litterkeep.test");
}
#[tokio::test]
async fn extractor_and_session_endpoints_follow_the_session_state() {
    let state = test_state(PathBuf::new(), std::time::Duration::from_secs(60));
    let id = state.sessions.insert("alice@litterkeep.test".to_owned(), b"secret".to_vec()).expect("session id");
    let cookie = format!("lk_session={}", id.as_str());
    let (mut parts, _) = request("GET", "/", Some(&cookie)).into_parts();
    let Auth(account) = Auth::from_request_parts(&mut parts, &state).await.expect("auth");
    assert_eq!(account.account, "alice@litterkeep.test");
    let response = crate::api::router(state.clone()).oneshot(request("GET", "/api/session", None)).await.expect("response");
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let response = crate::api::router(state.clone()).oneshot(request("DELETE", "/api/session", Some(&cookie))).await.expect("response");
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let cleared = response.headers().get(header::SET_COOKIE).and_then(|value| value.to_str().ok()).unwrap_or("");
    assert_eq!(cleared, "lk_session=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0");
    assert!(state.sessions.get(&id).is_none());
    let expired = test_state(PathBuf::new(), std::time::Duration::ZERO);
    let id = expired.sessions.insert("alice@litterkeep.test".to_owned(), b"secret".to_vec()).expect("session id");
    let (mut parts, _) = request("GET", "/", Some(&format!("lk_session={}", id.as_str()))).into_parts();
    assert_eq!(Auth::from_request_parts(&mut parts, &expired).await.err(), Some(ApiError::Unauthorized));
    let task = tokio::spawn(std::future::pending::<()>()); task.abort(); let failed = task.await.expect_err("cancelled"); assert!(matches!(blocking_failed(failed), ApiError::BadGateway(_)));
}
```
Create `webmail/src/api/upstream.rs` and `webmail/src/api/auth.rs` with only module comments and the test module declaration in `auth.rs`; add `mod auth;` and `pub mod upstream;` to `webmail/src/api/mod.rs`.
- [ ] **Step 2: Run the tests to verify they fail**
Run: `cargo test --locked -p litterkeep-webmail --lib auth`
Expected: FAIL, unresolved names `Auth`, `cookie_text`, `session_id`, `is_https`, `map_imap_error`, `tls_of`, `blocking_failed`.
- [ ] **Step 3: Write the implementation**
Replace `webmail/src/api/upstream.rs`:
```rust
//! Вызовы IMAP из обработчиков: клиент сессии и однократное переподключение.
use super::AppState;
use crate::config::Config;
use crate::error::ApiError;
use crate::imap::{Client, ImapError};
use crate::net::TlsConfig;
use crate::session::Session;
use std::sync::{Arc, PoisonError};
/// Операция IMAP в пуле: клиент из сессии; без клиента или после `ImapError::Io` новое соединение и вход, повтор один раз.
pub async fn with_client<T: Send + 'static>(
    state: &AppState, session: &Arc<Session>, mut command: impl FnMut(&mut Client) -> Result<T, ImapError> + Send + 'static,
) -> Result<T, ApiError> {
    let config = Arc::clone(&state.config);
    let session = Arc::clone(session);
    tokio::task::spawn_blocking(move || {
        let mut retried = false;
        loop {
            let mut client = match take_client(&session) {
                Some(client) => client,
                None => connect(&config, &session)?,
            };
            match command(&mut client) {
                Ok(value) => { store_client(&session, client); return Ok(value); }
                Err(ImapError::Io(_)) if !retried => retried = true,
                Err(ImapError::Io(_)) => return Err(ApiError::Unauthorized),
                Err(error) => { store_client(&session, client); return Err(map_imap_error(error)); }
            }
        }
    }).await.map_err(blocking_failed)?
}
/// Параметры TLS исходящих соединений из конфигурации.
pub fn tls_of(config: &Config) -> TlsConfig { TlsConfig { ca_der: config.ca_der.clone(), server_name: config.server_name.clone() } }
/// Ошибка фоновой задачи: результат не получен.
pub fn blocking_failed(error: tokio::task::JoinError) -> ApiError { ApiError::BadGateway(format!("mail server task failed: {error}")) }
fn connect(config: &Config, session: &Session) -> Result<Client, ApiError> {
    let mut client = Client::connect(&config.imap, &tls_of(config), config.timeouts).map_err(|_| ApiError::Unauthorized)?;
    client.login(&session.account, &session.password).map_err(|_| ApiError::Unauthorized)?;
    Ok(client)
}
fn take_client(session: &Session) -> Option<Client> { let mut slot = session.imap.lock().unwrap_or_else(PoisonError::into_inner); slot.take() }
fn store_client(session: &Session, client: Client) { let mut slot = session.imap.lock().unwrap_or_else(PoisonError::into_inner); *slot = Some(client); }
/// Переводит ошибку IMAP в ошибку API; несуществующий объект дает 404.
pub fn map_imap_error(error: ImapError) -> ApiError {
    match error {
        ImapError::Io(_) => ApiError::Unauthorized,
        ImapError::Rejected { text, .. } if is_missing(&text) => ApiError::NotFound,
        ImapError::Rejected { text, .. } => ApiError::BadGateway(text),
        ImapError::Protocol(text) => ApiError::BadGateway(text),
    }
}
fn is_missing(text: &str) -> bool { let lower = text.to_ascii_lowercase(); lower.contains("nonexistent") || lower.contains("does not exist") }
```
Replace `webmail/src/api/auth.rs`:
```rust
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
            let Some((name, value)) = pair.trim().split_once('=') else { continue };
            if name == COOKIE_NAME { return SessionId::parse(value); }
        }
    }
    None
}
/// Значение Set-Cookie с атрибутами сессии; max_age = 0 удаляет cookie.
pub fn cookie_text(value: &str, max_age: u64, secure: bool) -> String {
    format!("{COOKIE_NAME}={value}; HttpOnly; SameSite=Strict; Path=/; Max-Age={max_age}{}", if secure { "; Secure" } else { "" })
}
/// Проверяет, что запрос пришел по HTTPS за обратным прокси.
pub fn is_https(headers: &HeaderMap) -> bool { headers.get("x-forwarded-proto").and_then(|value| value.to_str().ok()).is_some_and(|value| value.eq_ignore_ascii_case("https")) }
fn set_cookie(response: &mut Response, cookie: &str) -> Result<(), ApiError> {
    let value = HeaderValue::from_str(cookie).map_err(|_| ApiError::BadGateway("session cookie".to_owned()))?;
    response.headers_mut().insert(header::SET_COOKIE, value); Ok(())
}
/// Маршруты аутентификации.
pub fn routes() -> Router<AppState> {
    Router::new().route("/api/session", get(get_session).post(create_session).delete(delete_session))
}
async fn get_session(Auth(session): Auth) -> Json<serde_json::Value> { Json(serde_json::json!({ "account": session.account })) }
async fn create_session(
    State(state): State<AppState>, headers: HeaderMap, body: Result<Json<serde_json::Value>, JsonRejection>,
) -> Result<Response, ApiError> {
    let Json(body) = body?;
    let account = body["account"].as_str().unwrap_or("").to_owned();
    let password = body["password"].as_str().unwrap_or("").to_owned().into_bytes();
    if account.is_empty() || password.is_empty() { return Err(ApiError::BadRequest("account and password are required".to_owned())); }
    let attempt = password.clone();
    let login_account = account.clone();
    let config = Arc::clone(&state.config);
    let client = tokio::task::spawn_blocking(move || -> Result<Client, ImapError> {
        let mut client = Client::connect(&config.imap, &tls_of(&config), config.timeouts)?;
        client.login(&login_account, &attempt)?;
        Ok(client)
    }).await.map_err(blocking_failed)?.map_err(|_| ApiError::Unauthorized)?;
    let id = state.sessions.insert(account.clone(), password).map_err(|_| ApiError::BadGateway("session id generation failed".to_owned()))?;
    let Some(session) = state.sessions.get(&id) else { return Err(ApiError::Unauthorized); };
    let mut slot = session.imap.lock().unwrap_or_else(PoisonError::into_inner);
    *slot = Some(client);
    let mut response = Json(serde_json::json!({ "account": account })).into_response();
    set_cookie(&mut response, &cookie_text(id.as_str(), state.config.session_ttl.as_secs(), is_https(&headers)))?;
    Ok(response)
}
async fn delete_session(State(state): State<AppState>, headers: HeaderMap) -> Result<Response, ApiError> {
    let id = session_id(&headers).ok_or(ApiError::Unauthorized)?;
    let session = state.sessions.get(&id).ok_or(ApiError::Unauthorized)?;
    state.sessions.remove(&id);
    let _ = tokio::task::spawn_blocking(move || {
        let mut slot = session.imap.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(mut client) = slot.take() { let _ = client.logout(); }
    }).await;
    let mut response = StatusCode::NO_CONTENT.into_response();
    set_cookie(&mut response, &cookie_text("", 0, is_https(&headers)))?;
    Ok(response)
}
#[cfg(test)]
#[path = "auth_tests.rs"]
mod auth_tests;
```
In `webmail/src/api/mod.rs`, add `.merge(auth::routes())` to `Router::new()` before `.route("/healthz", get(health))`.
- [ ] **Step 4: Run the tests and the gate**
Run: `cargo test --locked -p litterkeep-webmail --lib auth` - Expected: PASS, 2 tests.
Run: `cargo test --locked -p litterkeep-webmail --lib` - Expected: PASS, all webmail tests; the total is the T14 total plus 2.
Run: `cargo fmt --all`, `cargo fmt --all -- --check`, `cargo clippy --locked -p litterkeep-webmail --all-targets -- -D warnings`.
- [ ] **Step 5: Commit**
Run `git add webmail` and `git commit -m "feat: add webmail auth endpoints"`.
