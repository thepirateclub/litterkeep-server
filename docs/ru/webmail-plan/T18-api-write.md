# Задача T18: Эндпоинты отправки, черновиков, флагов и фильтров

Часть плана реализации веб-почты. Сначала прочитайте [README.md](README.md): в нём изложены глобальные ограничения, общий контракт, формы JSON и факты о сервере.

**Файлы:**
- Создать: `webmail/src/api/send.rs`, `webmail/src/api/drafts.rs`, `webmail/src/api/flags.rs`, `webmail/src/api/filters.rs`, `webmail/src/api/write_tests.rs`
- Изменить: `webmail/src/api/mod.rs`, `webmail/src/api/messages.rs`

**Интерфейсы:**
- Использует: `config::Config` (T2); `imap::{Client, ImapError}` (T4, T6, T7, T8), включая `Client::select`; `smtp::{SmtpClient, SmtpError}` (T9); `sieve::{SieveClient, SieveError, SieveScript}` (T10); `compose::{build, build_draft, Outgoing, OutgoingAttachment}` (T12); `session::Session` (T13); `error::ApiError`, `AppState` и роутер (T14); `api::auth::Auth` и `api::upstream::{with_client, tls_of, blocking_failed}` (T15); `litterkeep_server::mime::decode_base64(&[u8]) -> Result<Vec<u8>, &'static str>` (`src/mime/base64.rs:4`, реэкспортируется из `src/mime.rs`).
- Предоставляет: маршруты `POST /api/messages`, `POST /api/drafts`, `PUT /api/drafts/{mailbox}/{uid}`, `DELETE /api/drafts/{mailbox}/{uid}`, `POST /api/mailboxes/{name}/messages/{uid}/flags`, `POST /api/mailboxes/{name}/messages/{uid}/move`, `DELETE /api/mailboxes/{name}/messages/{uid}`, `GET /api/filters`; `api::send::{MessageRequest, AttachmentRequest, SentResponse, Prepared, outgoing_from, prepare_message}`, переиспользуемые `drafts.rs`.
- Примечания к контракту: каждый обработчик берёт сессию из экстрактора `Auth` из T15, тело запроса - как `Result<Json<T>, JsonRejection>`, чтобы неверное тело отвечало JSON-конвертом ошибки из T14, а каждая команда IMAP идёт через `api::upstream::with_client`, так что правило переподключения, отображение ошибок и имя cookie остаются в одном месте. Эта задача ничего не добавляет в `session.rs`. `store_flags`, `expunge` и `move_message` действуют на выбранной папке, поэтому обработчики записи сначала вызывают `Client::select` (чтение-запись `SELECT`, T6). SMTP и ManageSieve подключаются на каждый запрос внутри `spawn_blocking`. Обработчики записи берут uid из пути как текст и проверяют его через `api::messages::parse_uid`, поэтому нечисловой или нулевой uid отвечает 400 с JSON-конвертом ошибки из T14 до любого обращения к IMAP.

- [ ] **Шаг 1: Написать падающие тесты**

Создайте `webmail/src/api/write_tests.rs`:

```rust
use super::filters::filters_response;
use super::flags::{DeletePlan, delete_plan};
use super::send::{AttachmentRequest, MessageRequest, outgoing_from};
use crate::api::{router, test_state};
use crate::error::ApiError;
use crate::sieve::SieveScript;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use std::path::PathBuf;
use std::time::Duration;
use tower::ServiceExt;
fn request(content: &str) -> MessageRequest {
    MessageRequest {
        to: vec!["bob@litterkeep.test".to_owned()],
        cc: Vec::new(),
        bcc: Vec::new(),
        subject: "Report".to_owned(),
        text: "Body".to_owned(),
        in_reply_to: Some("<parent@litterkeep.test>".to_owned()),
        references: vec!["<root@litterkeep.test>".to_owned()],
        attachments: vec![AttachmentRequest {
            filename: "a.txt".to_owned(),
            media_type: "text/plain".to_owned(),
            content: content.to_owned(),
        }],
    }
}
#[test]
fn attachment_base64_is_decoded_into_outgoing() {
    let outgoing =
        outgoing_from(request("aGVsbG8="), "alice@litterkeep.test", 1024, true).expect("outgoing");
    assert_eq!(outgoing.from, "alice@litterkeep.test");
    assert_eq!(outgoing.to, vec!["bob@litterkeep.test".to_owned()]);
    assert_eq!(
        outgoing.in_reply_to.as_deref(),
        Some("<parent@litterkeep.test>")
    );
    assert_eq!(
        outgoing.references,
        vec!["<root@litterkeep.test>".to_owned()]
    );
    assert_eq!(outgoing.attachments[0].filename, "a.txt");
    assert_eq!(outgoing.attachments[0].media_type, "text/plain");
    assert_eq!(outgoing.attachments[0].bytes, b"hello".to_vec());
}
#[test]
fn invalid_attachment_base64_is_rejected() {
    let error = outgoing_from(request("not base64!"), "alice@litterkeep.test", 1024, true)
        .expect_err("base64");
    assert!(matches!(error, ApiError::BadRequest(_)));
}
#[test]
fn oversized_attachment_is_rejected() {
    let error =
        outgoing_from(request("aGVsbG8="), "alice@litterkeep.test", 4, true).expect_err("limit");
    assert!(matches!(error, ApiError::PayloadTooLarge));
}
#[test]
fn draft_without_recipients_is_accepted() {
    let mut strict = request("aGVsbG8=");
    strict.to.clear();
    let mut draft = request("aGVsbG8=");
    draft.to.clear();
    assert!(matches!(
        outgoing_from(strict, "alice@litterkeep.test", 1024, true),
        Err(ApiError::BadRequest(_))
    ));
    assert!(outgoing_from(draft, "alice@litterkeep.test", 1024, false).is_ok());
}
#[test]
fn delete_plan_moves_from_normal_mailbox_and_expunges_in_trash() {
    assert_eq!(delete_plan("INBOX"), DeletePlan::MoveToTrash);
    assert_eq!(delete_plan("Archive"), DeletePlan::MoveToTrash);
    assert_eq!(delete_plan("Trash"), DeletePlan::Expunge);
    assert_eq!(delete_plan("trash"), DeletePlan::Expunge);
}
#[test]
fn filters_without_scripts_have_no_active_script() {
    let value = serde_json::to_value(filters_response(Vec::new(), None)).expect("json");
    assert_eq!(value, serde_json::json!({"scripts": [], "active": null}));
}
#[test]
fn filters_response_embeds_active_script_source() {
    let scripts = vec![
        SieveScript {
            name: "main".to_owned(),
            active: true,
        },
        SieveScript {
            name: "backup".to_owned(),
            active: false,
        },
    ];
    let value =
        serde_json::to_value(filters_response(scripts, Some("keep;".to_owned()))).expect("json");
    assert_eq!(
        value,
        serde_json::json!({
            "scripts": [{"name": "main", "active": true}, {"name": "backup", "active": false}],
            "active": {"name": "main", "source": "keep;"}
        })
    );
}

fn json_request(method: &str, uri: &str, cookie: &str, body: &str) -> Request<Body> {
    Request::builder()
        .method(method)
        .uri(uri)
        .header(header::COOKIE, cookie)
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(body.to_owned()))
        .expect("request")
}
#[tokio::test]
async fn write_routes_reject_invalid_uid_with_json_envelope() {
    let state = test_state(PathBuf::new(), Duration::from_secs(60));
    let id = state
        .sessions
        .insert("alice@litterkeep.test".to_owned(), b"secret".to_vec())
        .expect("session id");
    let cookie = format!("lk_session={}", id.as_str());
    let routes = [
        (
            "PUT",
            "/api/drafts/Drafts/{uid}",
            r#"{"to":[],"subject":"Report","text":"Body"}"#,
        ),
        ("DELETE", "/api/drafts/Drafts/{uid}", ""),
        (
            "POST",
            "/api/mailboxes/INBOX/messages/{uid}/flags",
            r#"{"add":[],"remove":[]}"#,
        ),
        (
            "POST",
            "/api/mailboxes/INBOX/messages/{uid}/move",
            r#"{"destination":"Archive"}"#,
        ),
        ("DELETE", "/api/mailboxes/INBOX/messages/{uid}", ""),
    ];
    for uid in ["abc", "0"] {
        for (method, pattern, body) in routes {
            let uri = pattern.replace("{uid}", uid);
            let response = router(state.clone())
                .oneshot(json_request(method, &uri, &cookie, body))
                .await
                .expect("response");
            assert_eq!(response.status(), StatusCode::BAD_REQUEST, "{method} {uri}");
            let bytes = to_bytes(response.into_body(), usize::MAX)
                .await
                .expect("body");
            let value: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
            assert_eq!(
                value,
                serde_json::json!({
                    "error": {
                        "code": "bad_request",
                        "message": "uid must be a positive integer"
                    }
                }),
                "{method} {uri}"
            );
        }
    }
}
```

- [ ] **Шаг 2: Запустить тесты и убедиться, что они падают**

Добавьте в список модулей `webmail/src/api/mod.rs`:

```rust
mod drafts;
mod filters;
mod flags;
mod send;
#[cfg(test)]
#[path = "write_tests.rs"]
mod write_tests;
```

Создайте `webmail/src/api/send.rs`, `drafts.rs`, `flags.rs` и `filters.rs` только с их doc-комментарием модуля, затем запустите.

Запуск: `cargo test --locked -p litterkeep-webmail --lib write_tests`
Ожидается: FAIL, неразрешённые импорты `super::send`, `super::flags`, `super::filters`.

- [ ] **Шаг 3: Написать реализацию**

Создайте `webmail/src/api/send.rs`:

```rust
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
```

Создайте `webmail/src/api/drafts.rs`:

```rust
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
```

Создайте `webmail/src/api/flags.rs`:

```rust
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
```

Создайте `webmail/src/api/filters.rs`:

```rust
//! Страница фильтров: список скриптов ManageSieve и активный скрипт.
use super::auth::Auth;
use super::upstream::{blocking_failed, tls_of};
use crate::api::AppState;
use crate::error::ApiError;
use crate::sieve::{SieveClient, SieveError, SieveScript};
use axum::Json;
use axum::extract::State;
use serde::Serialize;
#[derive(Serialize)]
pub(crate) struct ScriptView {
    pub(crate) name: String,
    pub(crate) active: bool,
}
#[derive(Serialize)]
pub(crate) struct ActiveScript {
    pub(crate) name: String,
    pub(crate) source: String,
}
#[derive(Serialize)]
pub(crate) struct FiltersResponse {
    pub(crate) scripts: Vec<ScriptView>,
    pub(crate) active: Option<ActiveScript>,
}
pub(crate) fn filters_response(
    scripts: Vec<SieveScript>,
    source: Option<String>,
) -> FiltersResponse {
    let active_name = scripts
        .iter()
        .find(|script| script.active)
        .map(|script| script.name.clone());
    let active = match (active_name, source) {
        (Some(name), Some(source)) => Some(ActiveScript { name, source }),
        _ => None,
    };
    let scripts = scripts
        .into_iter()
        .map(|script| ScriptView {
            name: script.name,
            active: script.active,
        })
        .collect();
    FiltersResponse { scripts, active }
}
fn sieve_gateway(error: SieveError) -> ApiError {
    match error {
        SieveError::Rejected(message) => ApiError::BadGateway(message),
        SieveError::Protocol(message) => ApiError::BadGateway(message),
        SieveError::Io(error) => ApiError::BadGateway(error.to_string()),
    }
}
pub(crate) async fn list_filters(
    State(state): State<AppState>,
    Auth(session): Auth,
) -> Result<Json<FiltersResponse>, ApiError> {
    let config = state.config.clone();
    let account = session.account.clone();
    let password = session.password.clone();
    let response = tokio::task::spawn_blocking(move || -> Result<FiltersResponse, ApiError> {
        let tls = tls_of(&config);
        let mut client =
            SieveClient::connect(&config.sieve, &tls, config.timeouts).map_err(sieve_gateway)?;
        client
            .authenticate(&account, &password)
            .map_err(sieve_gateway)?;
        let scripts = client.list_scripts().map_err(sieve_gateway)?;
        let active_name = scripts
            .iter()
            .find(|script| script.active)
            .map(|script| script.name.clone());
        let source = match active_name {
            Some(name) => Some(client.get_script(&name).map_err(sieve_gateway)?),
            None => None,
        };
        let _ = client.logout();
        Ok(filters_response(scripts, source))
    })
    .await
    .map_err(blocking_failed)??;
    Ok(Json(response))
}
```

Зарегистрируйте маршруты в `webmail/src/api/mod.rs`. Импорт из T14 выглядит как `use axum::routing::get;`; замените его на `use axum::routing::{get, post, put};` и прицепите эти маршруты к существующему роутеру. Вставляйте их до `.fallback(static_file)` и до `.layer(DefaultBodyLimit::max(limit))`, например сразу после `.route("/healthz", get(health))`: `Router::layer` оборачивает только маршруты, добавленные до него, а маршрут, добавленный после, сохранит лимит тела по умолчанию 2 МБ вместо `max_body_bytes`:

```rust
.route("/api/messages", post(send::send_message))
.route("/api/drafts", post(drafts::create_draft))
.route("/api/drafts/{mailbox}/{uid}", put(drafts::update_draft).delete(drafts::delete_draft))
.route("/api/mailboxes/{name}/messages/{uid}/flags", post(flags::set_flags))
.route("/api/mailboxes/{name}/messages/{uid}/move", post(flags::move_message))
.route("/api/filters", get(filters::list_filters))
```

Маршрут `/api/mailboxes/{name}/messages/{uid}` регистрируется в `webmail/src/api/messages.rs` задачей T17 (`messages::routes()`), а не в `api/mod.rs`. В `messages.rs` добавьте `use super::flags;` и замените этот маршрут на `get(get_message).delete(flags::delete_message)`. Не регистрируйте второй `.route` для того же пути в `api/mod.rs`: axum паникует на пересекающемся маршруте метода.

- [ ] **Шаг 4: Запустить тесты и проверки**

Запуск: `cargo test --locked -p litterkeep-webmail --lib` - Ожидается: PASS, 8 тестов `api::write_tests` проходят, и итог вырастает на 8 по сравнению с числом в T17.
Запуск: `cargo fmt --all`, `cargo fmt --all -- --check`, `cargo clippy --locked -p litterkeep-webmail --all-targets -- -D warnings`.

- [ ] **Шаг 5: Коммит**

```powershell
git add webmail
git commit -m "feat: add webmail write endpoints"
```
