use super::*;
use crate::api::test_state;
use crate::imap::fetch::Envelope;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use std::path::PathBuf;
use std::time::Duration;
use tower::ServiceExt;
fn summary(uid: u32, name: &str) -> MessageSummary {
    let address = |name: &str, mailbox: &str| Address {
        name: name.to_owned(),
        mailbox: mailbox.to_owned(),
        host: "litterkeep.test".to_owned(),
    };
    MessageSummary {
        uid,
        flags: vec!["\\Seen".to_owned()],
        envelope: Envelope {
            date: "2026-12-20T14:05:00Z".to_owned(),
            subject: format!("Subject {uid}"),
            from: vec![address(name, "peer")],
            to: vec![address("", "alice")],
            cc: Vec::new(),
            bcc: Vec::new(),
            in_reply_to: String::new(),
            message_id: String::new(),
        },
        has_attachment: false,
    }
}
#[test]
fn list_parameters_window_and_message_list() {
    assert_eq!(
        parse_list_params(None, None),
        Ok(ParsedList {
            page: 1,
            query: String::new()
        })
    );
    assert_eq!(
        parse_list_params(Some("3"), Some(" invoice ")),
        Ok(ParsedList {
            page: 3,
            query: "invoice".to_owned()
        })
    );
    assert!(matches!(
        parse_list_params(Some("0"), None),
        Err(ApiError::BadRequest(_))
    ));
    assert_eq!(page_window(1), (0, 50));
    assert_eq!(page_window(3), (100, 50));
    assert_eq!(search_criteria(""), "ALL");
    assert_eq!(
        search_criteria("invoice"),
        "OR (OR SUBJECT \"invoice\" FROM \"invoice\") (OR TO \"invoice\" BODY \"invoice\")"
    );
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
        let request = Request::builder()
            .uri(uri)
            .body(Body::empty())
            .expect("request");
        let response = crate::api::router(state.clone())
            .oneshot(request)
            .await
            .expect("response");
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    }
}
