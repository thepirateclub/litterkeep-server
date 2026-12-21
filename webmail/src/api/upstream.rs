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
    let mut client = Client::connect(&config.imap, &tls_of(config), config.timeouts)
        .map_err(|_| ApiError::Unauthorized)?;
    client
        .login(&session.account, &session.password)
        .map_err(|_| ApiError::Unauthorized)?;
    Ok(client)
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
    match error {
        ImapError::Io(_) => ApiError::Unauthorized,
        ImapError::Rejected { text, .. } if is_missing(&text) => ApiError::NotFound,
        ImapError::Rejected { text, .. } => ApiError::BadGateway(text),
        ImapError::Protocol(text) => ApiError::BadGateway(text),
    }
}
fn is_missing(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    lower.contains("nonexistent") || lower.contains("does not exist")
}
