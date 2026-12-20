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
