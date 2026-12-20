# Task T14: HTTP layer

Part of the webmail implementation plan. Read [README.md](README.md) first: it holds the global constraints, the shared contract, the JSON shapes and the server facts.

**Files:**
- Create: `webmail/src/error.rs`, `webmail/src/error_tests.rs`, `webmail/src/api/http_tests.rs`
- Modify: `webmail/src/lib.rs`, `webmail/src/main.rs`, `webmail/src/api/mod.rs`
- Delete: `webmail/src/api/health_tests.rs`

**Interfaces:**
- Consumes: `config::Config` from T2, `session::SessionStore` from T13.
- Produces: `error::ApiError` as in the shared contract with `parts(&self) -> (StatusCode, &'static str, &str)`, `IntoResponse`, `From<JsonRejection>`; `api::{AppState, router}`, `AppState::new(Config) -> AppState`; test helpers `api::{temp_dir, test_state}` under `cfg(test)`.

- [ ] **Step 1: Write the failing tests**

Create `webmail/src/error_tests.rs` (the static fallback returns `ApiError::NotFound` for paths under `/api`):

```rust
use super::*;
use axum::body::to_bytes;
#[tokio::test]
async fn errors_follow_the_contract() {
    let cases = [
        (ApiError::BadRequest("bad".to_owned()), StatusCode::BAD_REQUEST, "bad_request"),
        (ApiError::Unauthorized, StatusCode::UNAUTHORIZED, "unauthorized"),
        (ApiError::NotFound, StatusCode::NOT_FOUND, "not_found"),
        (ApiError::Conflict, StatusCode::CONFLICT, "conflict"),
        (ApiError::PayloadTooLarge, StatusCode::PAYLOAD_TOO_LARGE, "payload_too_large"),
        (ApiError::BadGateway("upstream".to_owned()), StatusCode::BAD_GATEWAY, "bad_gateway"),
        (ApiError::GatewayTimeout, StatusCode::GATEWAY_TIMEOUT, "gateway_timeout"),
    ];
    for (error, status, code) in cases {
        let (actual_status, actual_code, _) = error.parts();
        assert_eq!((actual_status, actual_code), (status, code));
    }
    let response = ApiError::NotFound.into_response();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let bytes = to_bytes(response.into_body(), usize::MAX).await.expect("body");
    let value: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(value, serde_json::json!({"error": {"code": "not_found", "message": "not found"}}));
}
```

Create `webmail/src/api/http_tests.rs`:

```rust
use super::{AppState, router, temp_dir, test_state};
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use std::path::PathBuf;
use std::time::Duration;
use tower::ServiceExt;
async fn get(state: AppState, uri: &str) -> (StatusCode, axum::response::Response) {
    let request = Request::builder().uri(uri).body(Body::empty()).expect("request");
    let response = router(state).oneshot(request).await.expect("response");
    (response.status(), response)
}
fn kind(response: &axum::response::Response) -> &str {
    response.headers().get("content-type").and_then(|value| value.to_str().ok()).unwrap_or("")
}
async fn body(response: axum::response::Response) -> Vec<u8> {
    to_bytes(response.into_body(), usize::MAX).await.expect("body").to_vec()
}
fn state() -> AppState { test_state(PathBuf::new(), Duration::from_secs(60)) }

#[tokio::test]
async fn health_returns_ok_and_unknown_api_path_is_json_404() {
    let (status, response) = get(state(), "/healthz").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body(response).await, b"ok".to_vec());
    let (status, response) = get(state(), "/api/missing").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert!(kind(&response).starts_with("application/json"));
    let value: serde_json::Value = serde_json::from_slice(&body(response).await).expect("json");
    assert_eq!(value, serde_json::json!({"error": {"code": "not_found", "message": "not found"}}));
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
```

Add `pub mod error;` to `webmail/src/lib.rs`, create `webmail/src/error.rs` with only the test module declaration, and replace `webmail/src/api/mod.rs` with the test module declaration for `http_tests`. Delete `webmail/src/api/health_tests.rs`.

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test --locked -p litterkeep-webmail --lib`
Expected: FAIL, unresolved names `ApiError`, `StatusCode`, `AppState`, `router`, `temp_dir`, `test_state`.

- [ ] **Step 3: Write the implementation**

Replace `webmail/src/error.rs`:

```rust
//! Единый формат ошибок JSON API.

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
/// Ошибка обработчика; ответ {"error": {"code", "message"}}.
#[derive(Debug, Eq, PartialEq)]
pub enum ApiError {
    BadRequest(String), Unauthorized, NotFound, Conflict,
    PayloadTooLarge, BadGateway(String), GatewayTimeout,
}
impl ApiError {
    /// Статус, код и текст ошибки по контракту JSON API.
    pub fn parts(&self) -> (StatusCode, &'static str, &str) {
        match self {
            Self::BadRequest(message) => (StatusCode::BAD_REQUEST, "bad_request", message),
            Self::Unauthorized => (StatusCode::UNAUTHORIZED, "unauthorized", "authentication required"),
            Self::NotFound => (StatusCode::NOT_FOUND, "not_found", "not found"),
            Self::Conflict => (StatusCode::CONFLICT, "conflict", "conflict"),
            Self::PayloadTooLarge => (StatusCode::PAYLOAD_TOO_LARGE, "payload_too_large", "request body is too large"),
            Self::BadGateway(message) => (StatusCode::BAD_GATEWAY, "bad_gateway", message),
            Self::GatewayTimeout => (StatusCode::GATEWAY_TIMEOUT, "gateway_timeout", "the mail server did not answer in time"),
        }
    }
}
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, message) = self.parts();
        let body = serde_json::json!({ "error": { "code": code, "message": message } });
        (status, Json(body)).into_response()
    }
}
impl From<JsonRejection> for ApiError {
    fn from(rejection: JsonRejection) -> Self {
        match rejection.status() {
            StatusCode::PAYLOAD_TOO_LARGE => Self::PayloadTooLarge,
            _ => Self::BadRequest(rejection.body_text()),
        }
    }
}

#[cfg(test)]
#[path = "error_tests.rs"]
mod error_tests;
```

Replace `webmail/src/api/mod.rs`:

```rust
//! Маршрутизатор HTTP: сборка приложения, служебный эндпоинт и статика.

use crate::config::Config;
use crate::error::ApiError;
use crate::session::SessionStore;
use axum::Router;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Общее состояние обработчиков.
#[derive(Clone)]
pub struct AppState { pub config: Arc<Config>, pub sessions: Arc<SessionStore> }
impl AppState {
    /// Создает состояние процесса из конфигурации.
    pub fn new(config: Config) -> Self {
        let sessions = Arc::new(SessionStore::new(config.session_ttl));
        Self { config: Arc::new(config), sessions }
    }
}

/// Собирает приложение: служебный эндпоинт, JSON API и статику интерфейса.
pub fn router(state: AppState) -> Router {
    let limit = state.config.max_body_bytes;
    Router::new()
        .route("/healthz", get(health))
        .fallback(static_file)
        .layer(DefaultBodyLimit::max(limit))
        .with_state(state)
}
async fn health() -> &'static str { "ok" }

/// Отдает файл статики; неизвестный путь вне /api получает index.html.
async fn static_file(State(state): State<AppState>, request: Request) -> Response {
    let path = request.uri().path();
    if path == "/api" || path.starts_with("/api/") {
        return ApiError::NotFound.into_response();
    }
    let root = &state.config.static_dir;
    if path == "/" {
        return serve_index(root).await;
    }
    let Some(relative) = safe_relative(path) else {
        return ApiError::NotFound.into_response();
    };
    match read_file(&root.join(&relative)).await {
        Some(bytes) => file_response(bytes, content_type(&relative)),
        None => serve_index(root).await,
    }
}

/// Превращает путь запроса в относительный путь внутри каталога статики.
fn safe_relative(path: &str) -> Option<PathBuf> {
    let trimmed = path.strip_prefix('/').unwrap_or(path);
    if trimmed.is_empty() {
        return None;
    }
    let mut relative = PathBuf::new();
    for segment in trimmed.split('/') {
        let bad = segment.is_empty() || segment == "." || segment == ".."
            || segment.contains('\\') || segment.contains(':');
        if bad {
            return None;
        }
        relative.push(segment);
    }
    Some(relative)
}

async fn serve_index(root: &Path) -> Response {
    match read_file(&root.join("index.html")).await {
        Some(bytes) => file_response(bytes, "text/html; charset=utf-8"),
        None => ApiError::NotFound.into_response(),
    }
}
fn file_response(bytes: Vec<u8>, content_type: &'static str) -> Response {
    let mut response = Response::new(Body::from(bytes));
    let _ = response.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    response
}
/// Читает файл в блокирующем пуле, чтобы не задерживать реактор.
async fn read_file(path: &Path) -> Option<Vec<u8>> {
    let path = path.to_owned();
    tokio::task::spawn_blocking(move || std::fs::read(path).ok()).await.ok().flatten()
}
/// Тип содержимого по расширению файла.
fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|value| value.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8", "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8", "json" | "map" => "application/json",
        "svg" => "image/svg+xml", "png" => "image/png", "ico" => "image/x-icon",
        "woff2" => "font/woff2", _ => "application/octet-stream",
    }
}

/// Создает уникальный временный каталог в target/ для тестов.
#[cfg(test)]
pub(crate) fn temp_dir(label: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)
        .expect("clock").as_nanos();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join("target")
        .join(format!("webmail-test-{label}-{}-{nanos}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

/// Состояние приложения для тестов.
#[cfg(test)]
pub(crate) fn test_state(static_dir: PathBuf, session_ttl: std::time::Duration) -> AppState {
    use crate::config::{Endpoint, Timeouts, TlsMode};
    let endpoint = |address: &str| Endpoint { address: address.to_owned(), tls: TlsMode::StartTls };
    let second = std::time::Duration::from_secs(1);
    AppState::new(Config {
        bind: "127.0.0.1:8080".parse().expect("bind address"), imap: endpoint("127.0.0.1:143"),
        smtp: endpoint("127.0.0.1:25"), sieve: endpoint("127.0.0.1:4190"),
        server_name: "mail.litterkeep.test".to_owned(), ca_der: Vec::new(),
        static_dir, session_ttl, max_body_bytes: 26_214_400,
        timeouts: Timeouts { connect: second, read: second, write: second },
    })
}

#[cfg(test)]
#[path = "http_tests.rs"]
mod http_tests;
```

In `webmail/src/main.rs`, after `config` is read and the listener is bound, replace the `axum::serve` lines:

```rust
    let state = litterkeep_webmail::api::AppState::new(config);
    if let Err(error) = axum::serve(listener, litterkeep_webmail::api::router(state)).await {
        eprintln!("litterkeep-webmail: server stopped: {error}");
        return ExitCode::FAILURE;
    }
```

- [ ] **Step 4: Run the tests and the gate**

Run: `cargo test --locked -p litterkeep-webmail --lib` - Expected: PASS, all webmail tests; the total is the T12 total plus 5 (three from T13, three new in T14, one removed together with `health_tests.rs`).
Run: `cargo fmt --all`, `cargo fmt --all -- --check`, `cargo clippy --locked -p litterkeep-webmail --all-targets -- -D warnings`.

- [ ] **Step 5: Commit**

Run `git add webmail` and `git commit -m "feat: add webmail http layer"`.
