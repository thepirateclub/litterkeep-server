use super::*;
use crate::api::{AppState, router, test_state};
use axum::body::Body;
use axum::http::{Request, StatusCode};
use std::path::PathBuf;
use std::time::Duration;
use tower::ServiceExt;

fn state() -> AppState {
    test_state(PathBuf::new(), Duration::from_secs(60))
}

fn post_session(host: &str, origin: Option<&str>, forwarded_proto: Option<&str>) -> Request<Body> {
    let mut builder = Request::builder()
        .method("POST")
        .uri("/api/session")
        .header(header::HOST, host)
        .header(header::CONTENT_TYPE, "application/json");
    if let Some(origin) = origin {
        builder = builder.header(header::ORIGIN, origin);
    }
    if let Some(proto) = forwarded_proto {
        builder = builder.header("x-forwarded-proto", proto);
    }
    builder.body(Body::from("{}")).expect("request")
}

#[tokio::test]
async fn foreign_origin_on_a_changing_request_is_rejected() {
    let response = router(state())
        .oneshot(post_session(
            "mail.litterkeep.test",
            Some("http://evil.example"),
            None,
        ))
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");
    let value: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(value["error"]["code"], "forbidden");
}

#[tokio::test]
async fn same_origin_and_missing_origin_pass_the_check() {
    let response = router(state())
        .oneshot(post_session(
            "mail.litterkeep.test",
            Some("http://mail.litterkeep.test"),
            None,
        ))
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let response = router(state())
        .oneshot(post_session("mail.litterkeep.test", None, None))
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let response = router(state())
        .oneshot(post_session(
            "mail.litterkeep.test",
            Some("https://mail.litterkeep.test"),
            Some("https"),
        ))
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let response = router(state())
        .oneshot(post_session(
            "mail.litterkeep.test",
            Some("https://mail.litterkeep.test"),
            None,
        ))
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn safe_methods_ignore_a_foreign_origin() {
    let response = router(state())
        .oneshot(
            Request::builder()
                .uri("/healthz")
                .header(header::HOST, "mail.litterkeep.test")
                .header(header::ORIGIN, "http://evil.example")
                .body(Body::empty())
                .expect("request"),
        )
        .await
        .expect("response");
    assert_eq!(response.status(), StatusCode::OK);
}
