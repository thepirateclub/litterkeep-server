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
    state: &AppState,
    session: &Arc<Session>,
    mut command: impl FnMut(&mut Client) -> Result<T, ImapError> + Send + 'static,
) -> Result<T, ApiError> {
    // Один запрос сессии за раз: параллельный ждет очереди и не открывает второе соединение.
    let _turn = session.imap_turn.lock().await;
    let config = Arc::clone(&state.config);
    let session = Arc::clone(session);
    let outcome = tokio::task::spawn_blocking(move || {
        let mut retried = false;
        loop {
            let mut client = match take_client(&session) {
                Some(client) => client,
                None => connect(&config, &session)?,
            };
            match command(&mut client) {
                Ok(value) => {
                    store_client(&session, client);
                    return Ok(value);
                }
                Err(ImapError::Io(_)) if !retried => retried = true,
                Err(ImapError::Io(_)) => return Err(ApiError::Unauthorized),
                Err(error) => {
                    store_client(&session, client);
                    return Err(map_imap_error(error));
                }
            }
        }
    })
    .await
    .map_err(blocking_failed)?;
    drop(_turn);
    outcome
}
/// Подключается к IMAP и входит в аккаунт, переводя ошибки в коды API.
pub fn connect_and_login(
    config: &Config,
    account: &str,
    password: &[u8],
) -> Result<Client, ApiError> {
    let mut client =
        Client::connect(&config.imap, &tls_of(config), config.timeouts).map_err(connect_error)?;
    client.login(account, password).map_err(login_error)?;
    Ok(client)
}
/// Ошибка подключения: таймаут дает 504, остальные сбои 502.
pub fn connect_error(error: ImapError) -> ApiError {
    match &error {
        ImapError::Io(io) if is_timeout(io) => ApiError::GatewayTimeout,
        _ => ApiError::BadGateway(error.to_string()),
    }
}
/// Ошибка входа: отказ сервера в учетных данных дает 401, таймаут 504, прочее 502.
pub fn login_error(error: ImapError) -> ApiError {
    match &error {
        ImapError::Io(io) if is_timeout(io) => ApiError::GatewayTimeout,
        ImapError::Rejected { .. } => ApiError::Unauthorized,
        _ => ApiError::BadGateway(error.to_string()),
    }
}
/// Таймаут сокета: подключение, чтение или запись не уложились в срок.
fn is_timeout(error: &std::io::Error) -> bool {
    matches!(
        error.kind(),
        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
    )
}
/// Параметры TLS исходящих соединений из конфигурации.
pub fn tls_of(config: &Config) -> TlsConfig {
    TlsConfig {
        ca_der: config.ca_der.clone(),
        server_name: config.server_name.clone(),
    }
}
/// Ошибка фоновой задачи: результат не получен.
pub fn blocking_failed(error: tokio::task::JoinError) -> ApiError {
    ApiError::BadGateway(format!("mail server task failed: {error}"))
}
fn connect(config: &Config, session: &Session) -> Result<Client, ApiError> {
    connect_and_login(config, &session.account, &session.password)
}
fn take_client(session: &Session) -> Option<Client> {
    let mut slot = session.imap.lock().unwrap_or_else(PoisonError::into_inner);
    slot.take()
}
fn store_client(session: &Session, client: Client) {
    let mut slot = session.imap.lock().unwrap_or_else(PoisonError::into_inner);
    *slot = Some(client);
}
/// Переводит ошибку IMAP в ошибку API; несуществующий объект дает 404.
pub fn map_imap_error(error: ImapError) -> ApiError {
    match &error {
        ImapError::Io(io) if is_timeout(io) => ApiError::GatewayTimeout,
        ImapError::Io(_) => ApiError::BadGateway(error.to_string()),
        ImapError::Rejected { text, .. } if is_missing(text) => ApiError::NotFound,
        ImapError::Rejected { text, .. } => ApiError::BadGateway(text.clone()),
        ImapError::Protocol(text) => ApiError::BadGateway(text.clone()),
    }
}
fn is_missing(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("nonexistent") || lower.contains("does not exist")
}
