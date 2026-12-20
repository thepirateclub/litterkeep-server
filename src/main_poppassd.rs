//! CLI отдельного POPPASSD-сервиса: смена пароля с обязательным implicit TLS.

#[cfg(target_os = "linux")]
use crate::usage;
#[cfg(target_os = "linux")]
use std::env;
use std::process::ExitCode;

/// Адрес по умолчанию для локального POPPASSD.
#[cfg(target_os = "linux")]
const DEFAULT_ADDRESS: &str = "127.0.0.1:1996";

/// Запускает сервис смены пароля на implicit TLS.
#[cfg(target_os = "linux")]
pub(crate) fn serve_tls() -> ExitCode {
    let mut arguments = env::args().skip(2);
    let address = arguments.next().unwrap_or_else(|| DEFAULT_ADDRESS.into());
    let data = arguments.next().unwrap_or_else(|| "runtime".into());
    if !super::prepare_data(&data) {
        return ExitCode::FAILURE;
    }
    let Some(certificate) = arguments.next() else {
        usage();
        return ExitCode::from(2);
    };
    let Some(key) = arguments.next() else {
        usage();
        return ExitCode::from(2);
    };
    if arguments.next().is_some() {
        usage();
        return ExitCode::from(2);
    }
    let material = match litterkeep_server::tls::ServerMaterial::load(certificate, key) {
        Ok(value) => value,
        Err(error) => {
            litterkeep_server::log::error("tls", &format!("material error: {error}"));
            return ExitCode::FAILURE;
        }
    };
    let config = match material.server_config() {
        Ok(value) => value,
        Err(error) => {
            litterkeep_server::log::error("tls", &format!("material error: {error}"));
            return ExitCode::FAILURE;
        }
    };
    match litterkeep_server::poppassd::listener::serve(&address, data, config) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            litterkeep_server::log::error("poppassd", &format!("listener stopped: {error}"));
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn serve_tls() -> ExitCode {
    eprintln!("serve-poppassd-tls requires the Linux poll listener");
    ExitCode::FAILURE
}
