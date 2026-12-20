use super::{AppState, router, temp_dir, test_state};
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use std::path::PathBuf;
use std::time::Duration;
use tower::ServiceExt;
async fn get(state: AppState, uri: &str) -> (StatusCode, axum::response::Response) {
    let request = Request::builder()
        .uri(uri)
        .body(Body::empty())
        .expect("request");
    let response = router(state).oneshot(request).await.expect("response");
    (response.status(), response)
}
fn kind(response: &axum::response::Response) -> &str {
    response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .unwrap_or("")
}
async fn body(response: axum::response::Response) -> Vec<u8> {
    to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body")
        .to_vec()
}
fn state() -> AppState {
    test_state(PathBuf::new(), Duration::from_secs(60))
}

#[tokio::test]
async fn health_returns_ok_and_unknown_api_path_is_json_404() {
    let (status, response) = get(state(), "/healthz").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body(response).await, b"ok".to_vec());
    let (status, response) = get(state(), "/api/missing").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(kind(&response).starts_with("application/json"));
    let value: serde_json::Value = serde_json::from_slice(&body(response).await).expect("json");
    assert_eq!(
        value,
        serde_json::json!({"error": {"code": "not_found", "message": "not found"}})
    );
}
#[tokio::test]
async fn static_file_and_spa_fallback_are_served() {
    let dir = temp_dir("http");
    std::fs::create_dir_all(dir.join("assets")).expect("assets dir");
    std::fs::write(dir.join("index.html"), b"<html>spa</html>").expect("index");
    std::fs::write(dir.join("assets").join("app.js"), b"console.log(1);").expect("app.js");
    let app = test_state(dir.clone(), Duration::from_secs(60));
    let (status, response) = get(app.clone(), "/assets/app.js").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(kind(&response), "text/javascript; charset=utf-8");
    assert_eq!(body(response).await, b"console.log(1);".to_vec());
    let (status, response) = get(app, "/inbox/42").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(kind(&response), "text/html; charset=utf-8");
    assert_eq!(body(response).await, b"<html>spa</html>".to_vec());
    std::fs::remove_dir_all(&dir).expect("remove temp dir");
}
