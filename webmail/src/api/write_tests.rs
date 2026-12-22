use super::AppState;
use super::filters::filters_response;
use super::flags::{DeletePlan, delete_plan};
use super::send::{AttachmentRequest, MessageRequest, outgoing_from, prepare_message};
use crate::api::{router, test_state};
use crate::error::ApiError;
use crate::imap::peer_support::client_with;
use crate::session::SessionId;
use crate::sieve::SieveScript;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use std::path::PathBuf;
use std::sync::Arc;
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
fn over_long_subject_is_rejected_with_bad_request() {
    let mut message = request("aGVsbG8=");
    message.subject = "a".repeat(1200);
    let Err(error) = prepare_message(message, "alice@litterkeep.test", 26_214_400, true) else {
        panic!("unfoldable subject must be rejected");
    };
    assert!(matches!(error, ApiError::BadRequest(_)));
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
async fn parallel_command_waits_for_the_session_connection_turn() {
    let state = test_state(PathBuf::new(), Duration::from_secs(60));
    let id = state
        .sessions
        .insert("alice@litterkeep.test".to_owned(), b"secret".to_vec())
        .expect("session id");
    let session = state.sessions.get(&id).expect("session");
    let held = session.imap_turn.lock().await;
    let task_state = state.clone();
    let task_session = Arc::clone(&session);
    let mut task = tokio::spawn(async move {
        super::upstream::with_client(&task_state, &task_session, |_client| Ok(())).await
    });
    assert!(
        tokio::time::timeout(Duration::from_millis(100), &mut task)
            .await
            .is_err()
    );
    drop(held);
    let result = tokio::time::timeout(Duration::from_secs(5), task)
        .await
        .expect("finished")
        .expect("join");
    assert!(result.is_err());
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

fn draft_body(decoded_size: usize) -> String {
    let encoded = "A".repeat(decoded_size / 3 * 4);
    format!(
        r#"{{"to":[],"subject":"Report","text":"","attachments":[{{"filename":"big.bin","mediaType":"application/octet-stream","content":"{encoded}"}}]}}"#
    )
}
#[tokio::test]
async fn assembled_message_limit_is_checked_after_base64_decoding() {
    let state = test_state(PathBuf::new(), Duration::from_secs(60));
    let id = state
        .sessions
        .insert("alice@litterkeep.test".to_owned(), b"secret".to_vec())
        .expect("session id");
    let cookie = format!("lk_session={}", id.as_str());
    let limit = state.config.max_body_bytes;
    // Лимит относится к собранному письму, для вложений тело этого запроса меньше него.
    // Черновик в пределах лимита проходит проверку размера и упирается в недоступный IMAP.
    let accepted = draft_body(6);
    assert!(accepted.len() < limit);
    let response = router(state.clone())
        .oneshot(json_request("POST", "/api/drafts", &cookie, &accepted))
        .await
        .expect("response");
    // Недоступный сервер IMAP не маскируется под 401: код зависит от сокета, 502 или 504.
    let status = response.status();
    assert!(
        status == StatusCode::BAD_GATEWAY || status == StatusCode::GATEWAY_TIMEOUT,
        "unexpected status {status}"
    );
    // Раскодированное вложение в пределах лимита, но собранное письмо с переносами строк
    // Base64 больше лимита: обработчик отвечает 413.
    let rejected = draft_body(19_650_000);
    assert!(rejected.len() <= limit);
    let response = router(state)
        .oneshot(json_request("POST", "/api/drafts", &cookie, &rejected))
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::PAYLOAD_TOO_LARGE);
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");
    let value: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(value["error"]["code"], "payload_too_large");
}

fn session_with_scripted_client(
    state: &AppState,
    script: &str,
) -> (String, SessionId, std::thread::JoinHandle<Vec<u8>>) {
    let id = state
        .sessions
        .insert("alice@litterkeep.test".to_owned(), b"secret".to_vec())
        .expect("session id");
    let session = state.sessions.get(&id).expect("session");
    let (client, handle) = client_with(script);
    *session.imap.lock().expect("imap slot") = Some(client);
    (format!("lk_session={}", id.as_str()), id, handle)
}

fn wire_after_client_drop(
    state: &AppState,
    id: &SessionId,
    handle: std::thread::JoinHandle<Vec<u8>>,
) -> String {
    let session = state.sessions.get(id).expect("session");
    let client = session.imap.lock().expect("imap slot").take();
    drop(client);
    String::from_utf8(handle.join().expect("thread")).expect("utf8")
}

const SELECT_DRAFTS: &str = concat!(
    "* 2 EXISTS\r\n",
    "* OK [UIDVALIDITY 1] selected\r\n",
    "* OK [UIDNEXT 8] selected\r\n",
    "W2 OK [READ-WRITE] SELECT completed\r\n",
);

#[tokio::test]
async fn update_draft_returns_the_new_uid_and_expunges_the_old_one() {
    let script = format!(
        concat!(
            "{select}",
            "+ Ready for literal data\r\n",
            "W3 OK [APPENDUID 1 8] APPEND completed\r\n",
            "W4 OK STORE completed\r\n",
            "W5 OK EXPUNGE completed\r\n",
        ),
        select = SELECT_DRAFTS
    );
    let state = test_state(PathBuf::new(), Duration::from_secs(60));
    let (cookie, id, handle) = session_with_scripted_client(&state, &script);
    let body = r#"{"to":[],"subject":"Report","text":"Body"}"#;
    let response = router(state.clone())
        .oneshot(json_request("PUT", "/api/drafts/Drafts/5", &cookie, body))
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::OK);
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");
    let value: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(value, serde_json::json!({"mailbox": "Drafts", "uid": 8}));
    let wire = wire_after_client_drop(&state, &id, handle);
    assert!(wire.contains("W2 SELECT \"Drafts\"\r\n"), "{wire}");
    assert!(wire.contains("W3 APPEND \"Drafts\" {"), "{wire}");
    assert!(
        wire.contains("W4 UID STORE 5 +FLAGS.SILENT (\\Deleted)\r\nW5 UID EXPUNGE 5\r\n"),
        "{wire}"
    );
}

#[tokio::test]
async fn delete_draft_expunges_the_uid_with_the_deleted_flag() {
    let script = format!(
        concat!(
            "{select}",
            "W3 OK STORE completed\r\n",
            "W4 OK EXPUNGE completed\r\n",
        ),
        select = SELECT_DRAFTS
    );
    let state = test_state(PathBuf::new(), Duration::from_secs(60));
    let (cookie, id, handle) = session_with_scripted_client(&state, &script);
    let response = router(state.clone())
        .oneshot(json_request("DELETE", "/api/drafts/Drafts/9", &cookie, ""))
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let wire = wire_after_client_drop(&state, &id, handle);
    assert!(
        wire.contains("W3 UID STORE 9 +FLAGS.SILENT (\\Deleted)\r\nW4 UID EXPUNGE 9\r\n"),
        "{wire}"
    );
}

#[tokio::test]
async fn deleting_from_trash_expunges_the_message() {
    let script = concat!(
        "* 2 EXISTS\r\n",
        "* OK [UIDVALIDITY 1] selected\r\n",
        "* OK [UIDNEXT 12] selected\r\n",
        "W2 OK [READ-WRITE] SELECT completed\r\n",
        "W3 OK STORE completed\r\n",
        "W4 OK EXPUNGE completed\r\n",
    );
    let state = test_state(PathBuf::new(), Duration::from_secs(60));
    let (cookie, id, handle) = session_with_scripted_client(&state, script);
    let response = router(state.clone())
        .oneshot(json_request(
            "DELETE",
            "/api/mailboxes/Trash/messages/11",
            &cookie,
            "",
        ))
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let wire = wire_after_client_drop(&state, &id, handle);
    assert!(wire.contains("W2 SELECT \"Trash\"\r\n"), "{wire}");
    assert!(
        wire.contains("W3 UID STORE 11 +FLAGS.SILENT (\\Deleted)\r\nW4 UID EXPUNGE 11\r\n"),
        "{wire}"
    );
}
