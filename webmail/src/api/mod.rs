//! Маршрутизатор HTTP: сборка приложения, служебный эндпоинт и статика.

use crate::config::Config;
use crate::error::ApiError;
use crate::session::SessionStore;
use axum::Router;

mod auth;
mod drafts;
mod filters;
mod flags;
mod mailboxes;
mod messages;
mod origin;
mod send;
pub mod upstream;

#[cfg(test)]
#[path = "write_tests.rs"]
mod write_tests;
use axum::body::Body;
use axum::extract::{DefaultBodyLimit, Request, State};
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post, put};
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Общее состояние обработчиков.
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub sessions: Arc<SessionStore>,
}
impl AppState {
    /// Создает состояние процесса из конфигурации.
    pub fn new(config: Config) -> Self {
        let sessions = Arc::new(SessionStore::new(config.session_ttl));
        Self {
            config: Arc::new(config),
            sessions,
        }
    }
}

/// Собирает приложение: служебный эндпоинт, JSON API и статику интерфейса.
pub fn router(state: AppState) -> Router {
    let limit = state.config.max_body_bytes;
    Router::new()
        .merge(auth::routes())
        .merge(mailboxes::routes())
        .merge(messages::routes())
        .route("/healthz", get(health))
        .route("/api/messages", post(send::send_message))
        .route("/api/drafts", post(drafts::create_draft))
        .route(
            "/api/drafts/{mailbox}/{uid}",
            put(drafts::update_draft).delete(drafts::delete_draft),
        )
        .route(
            "/api/mailboxes/{name}/messages/{uid}/flags",
            post(flags::set_flags),
        )
        .route(
            "/api/mailboxes/{name}/messages/{uid}/move",
            post(flags::move_message),
        )
        .route("/api/filters", get(filters::list_filters))
        .fallback(static_file)
        .layer(DefaultBodyLimit::max(limit))
        .layer(axum::middleware::from_fn(origin::check))
        .with_state(state)
}
async fn health() -> &'static str {
    "ok"
}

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
        let bad = segment.is_empty()
            || segment == "."
            || segment == ".."
            || segment.contains('\\')
            || segment.contains(':');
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
    let _ = response
        .headers_mut()
        .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    response
}
/// Читает файл в блокирующем пуле, чтобы не задерживать реактор.
async fn read_file(path: &Path) -> Option<Vec<u8>> {
    let path = path.to_owned();
    tokio::task::spawn_blocking(move || std::fs::read(path).ok())
        .await
        .ok()
        .flatten()
}
/// Тип содержимого по расширению файла.
fn content_type(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|value| value.to_str())
        .unwrap_or("")
    {
        "html" => "text/html; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "json" | "map" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "ico" => "image/x-icon",
        "woff2" => "font/woff2",
        _ => "application/octet-stream",
    }
}

/// Создает уникальный временный каталог в target/ для тестов.
#[cfg(test)]
pub(crate) fn temp_dir(label: &str) -> PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("target")
        .join(format!(
            "webmail-test-{label}-{}-{nanos}",
            std::process::id()
        ));
    std::fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

/// Состояние приложения для тестов.
#[cfg(test)]
pub(crate) fn test_state(static_dir: PathBuf, session_ttl: std::time::Duration) -> AppState {
    use crate::config::{Endpoint, Timeouts, TlsMode};
    let endpoint = |address: &str| Endpoint {
        address: address.to_owned(),
        tls: TlsMode::StartTls,
    };
    let second = std::time::Duration::from_secs(1);
    AppState::new(Config {
        bind: "127.0.0.1:8080".parse().expect("bind address"),
        imap: endpoint("127.0.0.1:143"),
        smtp: endpoint("127.0.0.1:25"),
        sieve: endpoint("127.0.0.1:4190"),
        server_name: "mail.litterkeep.test".to_owned(),
        ca_der: Vec::new(),
        static_dir,
        session_ttl,
        max_body_bytes: 26_214_400,
        timeouts: Timeouts {
            connect: second,
            read: second,
            write: second,
        },
    })
}

#[cfg(test)]
#[path = "http_tests.rs"]
mod http_tests;
