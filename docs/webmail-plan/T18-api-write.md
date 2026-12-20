# Task T18: Send, drafts, flags, filters endpoints

Part of the webmail implementation plan. Read [README.md](README.md) first: it holds the global constraints, the shared contract, the JSON shapes and the server facts.

**Files:**
- Create: `webmail/src/api/send.rs`, `webmail/src/api/drafts.rs`, `webmail/src/api/flags.rs`, `webmail/src/api/filters.rs`, `webmail/src/api/write_tests.rs`
- Modify: `webmail/src/api/mod.rs`, `webmail/src/api/messages.rs`

**Interfaces:**
- Consumes: `config::Config` (T2); `imap::{Client, ImapError}` (T4, T6, T7, T8) including `Client::select`; `smtp::{SmtpClient, SmtpError}` (T9); `sieve::{SieveClient, SieveError, SieveScript}` (T10); `compose::{build, build_draft, Outgoing, OutgoingAttachment}` (T12); `session::Session` (T13); `error::ApiError`, `AppState` and the router (T14); `api::auth::Auth` and `api::upstream::{with_client, tls_of, blocking_failed}` (T15); `litterkeep_server::mime::decode_base64(&[u8]) -> Result<Vec<u8>, &'static str>` (`src/mime/base64.rs:4`, re-exported by `src/mime.rs`).
- Produces: routes `POST /api/messages`, `POST /api/drafts`, `PUT /api/drafts/{mailbox}/{uid}`, `DELETE /api/drafts/{mailbox}/{uid}`, `POST /api/mailboxes/{name}/messages/{uid}/flags`, `POST /api/mailboxes/{name}/messages/{uid}/move`, `DELETE /api/mailboxes/{name}/messages/{uid}`, `GET /api/filters`; `api::send::{MessageRequest, AttachmentRequest, SentResponse, Prepared, outgoing_from, prepare_message}` reused by `drafts.rs`.
- Contract notes: every handler takes the session from the `Auth` extractor of T15, takes its body as `Result<Json<T>, JsonRejection>` so that a malformed body answers with the JSON error envelope of T14, and runs every IMAP command through `api::upstream::with_client`, so the reconnect rule, the error mapping and the cookie name stay in one place. This task adds nothing to `session.rs`. `store_flags`, `expunge` and `move_message` act on a selected mailbox, so the write handlers call `Client::select` (read-write `SELECT`, T6) first. SMTP and ManageSieve connect per request inside `spawn_blocking`. The write handlers take the uid from the path as text and validate it through `api::messages::parse_uid`, so a non-numeric or zero uid answers 400 with the JSON error envelope of T14 before any IMAP work.

- [ ] **Step 1: Write the failing tests**

Create `webmail/src/api/write_tests.rs`:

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

- [ ] **Step 2: Run the tests to verify they fail**

Add to the module list of `webmail/src/api/mod.rs`:

```rust
mod drafts;
mod filters;
mod flags;
mod send;
#[cfg(test)]
#[path = "write_tests.rs"]
mod write_tests;
```

Create `webmail/src/api/send.rs`, `drafts.rs`, `flags.rs` and `filters.rs` with only their module doc comment, then run.

Run: `cargo test --locked -p litterkeep-webmail --lib write_tests`
Expected: FAIL, unresolved imports `super::send`, `super::flags`, `super::filters`.

- [ ] **Step 3: Write the implementation**

Create `webmail/src/api/send.rs`:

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

Create `webmail/src/api/drafts.rs`:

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

Create `webmail/src/api/flags.rs`:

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

Create `webmail/src/api/filters.rs`:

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

Register the routes in `webmail/src/api/mod.rs`. The import of T14 is `use axum::routing::get;`; replace it with `use axum::routing::{get, post, put};` and chain these routes onto the existing router. Insert them before `.fallback(static_file)` and before `.layer(DefaultBodyLimit::max(limit))`, for example right after `.route("/healthz", get(health))`: `Router::layer` wraps only the routes added before it, and a route added after it would keep the default body limit of 2 MB instead of `max_body_bytes`:

```rust
.route("/api/messages", post(send::send_message))
.route("/api/drafts", post(drafts::create_draft))
.route("/api/drafts/{mailbox}/{uid}", put(drafts::update_draft).delete(drafts::delete_draft))
.route("/api/mailboxes/{name}/messages/{uid}/flags", post(flags::set_flags))
.route("/api/mailboxes/{name}/messages/{uid}/move", post(flags::move_message))
.route("/api/filters", get(filters::list_filters))
```

The route `/api/mailboxes/{name}/messages/{uid}` is registered in `webmail/src/api/messages.rs` by T17 (`messages::routes()`), not in `api/mod.rs`. In `messages.rs` add `use super::flags;` and change that route to `get(get_message).delete(flags::delete_message)`. Do not register a second `.route` for the same path in `api/mod.rs`: axum panics on an overlapping method route.

- [ ] **Step 4: Run the tests and the gate**

Run: `cargo test --locked -p litterkeep-webmail --lib` - Expected: PASS, the 8 `api::write_tests` tests pass and the total grows by 8 over the T17 count.
Run: `cargo fmt --all`, `cargo fmt --all -- --check`, `cargo clippy --locked -p litterkeep-webmail --all-targets -- -D warnings`.

- [ ] **Step 5: Commit**

```powershell
git add webmail
git commit -m "feat: add webmail write endpoints"
```
