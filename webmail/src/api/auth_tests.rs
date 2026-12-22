use super::*;
use crate::api::{
    test_state,
    upstream::{blocking_failed, connect_error, login_error, map_imap_error, tls_of},
};
use crate::imap::{ImapError, Status};
use axum::body::Body;
use axum::extract::FromRequestParts;
use axum::http::Request;
use std::path::PathBuf;
use tower::ServiceExt;
fn request(method: &str, uri: &str, cookie: Option<&str>) -> Request<Body> {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(cookie) = cookie {
        builder = builder.header(header::COOKIE, cookie);
    }
    builder.body(Body::empty()).expect("request")
}
#[test]
fn cookies_and_errors_follow_the_contract() {
    let value =
        SessionId::parse("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
            .expect("id");
    assert_eq!(
        cookie_text(value.as_str(), 28800, false),
        format!(
            "lk_session={}; HttpOnly; SameSite=Strict; Path=/; Max-Age=28800",
            value.as_str()
        )
    );
    assert!(cookie_text(value.as_str(), 28800, true).ends_with("; Secure"));
    assert_eq!(
        cookie_text("", 0, false),
        "lk_session=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0"
    );
    let mut headers = HeaderMap::new();
    assert_eq!(session_id(&headers), None);
    headers.insert(
        header::COOKIE,
        HeaderValue::from_str(&format!("theme=dark; lk_session={}; x=1", value.as_str()))
            .expect("cookie"),
    );
    assert_eq!(session_id(&headers), Some(value));
    headers.insert("x-forwarded-proto", HeaderValue::from_static("https"));
    assert!(is_https(&headers));
    let missing = ImapError::Rejected {
        status: Status::No,
        text: "mailbox does not exist".to_owned(),
    };
    assert_eq!(map_imap_error(missing), ApiError::NotFound);
    assert_eq!(
        tls_of(&test_state(PathBuf::new(), std::time::Duration::ZERO).config).server_name,
        "mail.litterkeep.test"
    );
}
#[test]
fn upstream_failures_map_to_gateway_codes() {
    let io = |kind: std::io::ErrorKind| ImapError::Io(std::io::Error::new(kind, "socket"));
    assert!(matches!(
        map_imap_error(io(std::io::ErrorKind::Other)),
        ApiError::BadGateway(_)
    ));
    assert_eq!(
        map_imap_error(io(std::io::ErrorKind::TimedOut)),
        ApiError::GatewayTimeout
    );
    assert!(matches!(
        map_imap_error(ImapError::Protocol("bad greeting".to_owned())),
        ApiError::BadGateway(_)
    ));
    assert!(matches!(
        connect_error(io(std::io::ErrorKind::ConnectionRefused)),
        ApiError::BadGateway(_)
    ));
    assert_eq!(
        connect_error(io(std::io::ErrorKind::TimedOut)),
        ApiError::GatewayTimeout
    );
    assert!(matches!(
        connect_error(ImapError::Protocol("unexpected greeting".to_owned())),
        ApiError::BadGateway(_)
    ));
    assert_eq!(
        login_error(ImapError::Rejected {
            status: Status::No,
            text: "authentication failed".to_owned(),
        }),
        ApiError::Unauthorized
    );
    assert_eq!(
        login_error(io(std::io::ErrorKind::WouldBlock)),
        ApiError::GatewayTimeout
    );
    assert!(matches!(
        login_error(ImapError::Protocol("unexpected continuation".to_owned())),
        ApiError::BadGateway(_)
    ));
}
#[tokio::test]
async fn extractor_and_session_endpoints_follow_the_session_state() {
    let state = test_state(PathBuf::new(), std::time::Duration::from_secs(60));
    let id = state
        .sessions
        .insert("alice@litterkeep.test".to_owned(), b"secret".to_vec())
        .expect("session id");
    let cookie = format!("lk_session={}", id.as_str());
    let (mut parts, _) = request("GET", "/", Some(&cookie)).into_parts();
    let Auth(account) = Auth::from_request_parts(&mut parts, &state)
        .await
        .expect("auth");
    assert_eq!(account.account, "alice@litterkeep.test");
    let response = crate::api::router(state.clone())
        .oneshot(request("GET", "/api/session", None))
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    let response = crate::api::router(state.clone())
        .oneshot(request("DELETE", "/api/session", Some(&cookie)))
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let cleared = response
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or("");
    assert_eq!(
        cleared,
        "lk_session=; HttpOnly; SameSite=Strict; Path=/; Max-Age=0"
    );
    assert!(state.sessions.get(&id).is_none());
    let expired = test_state(PathBuf::new(), std::time::Duration::ZERO);
    let id = expired
        .sessions
        .insert("alice@litterkeep.test".to_owned(), b"secret".to_vec())
        .expect("session id");
    let (mut parts, _) =
        request("GET", "/", Some(&format!("lk_session={}", id.as_str()))).into_parts();
    assert_eq!(
        Auth::from_request_parts(&mut parts, &expired).await.err(),
        Some(ApiError::Unauthorized)
    );
    let task = tokio::spawn(std::future::pending::<()>());
    task.abort();
    let failed = task.await.expect_err("cancelled");
    assert!(matches!(blocking_failed(failed), ApiError::BadGateway(_)));
}
