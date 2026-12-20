//! CLI входящего MX-слушателя: только SMTP, без AUTH и без релея.

use std::process::ExitCode;

#[cfg(target_os = "linux")]
use crate::usage;
#[cfg(target_os = "linux")]
use std::env;

/// Запускает входящий MX на plaintext-слушателе.
#[cfg(target_os = "linux")]
pub(crate) fn serve() -> ExitCode {
    let mut arguments = env::args().skip(2);
    let address = arguments.next().unwrap_or_else(|| "0.0.0.0:25".into());
    let data = arguments.next().unwrap_or_else(|| "runtime".into());
    if arguments.next().is_some() {
        usage();
        return ExitCode::from(2);
    }
    if !super::prepare_data(&data) {
        return ExitCode::FAILURE;
    }
    match litterkeep_server::reactor::serve_mx(&address, data) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            litterkeep_server::log::error("server", &format!("listener stopped: {error}"));
            ExitCode::FAILURE
        }
    }
}

/// Запускает входящий MX с доступным STARTTLS upgrade.
#[cfg(target_os = "linux")]
pub(crate) fn serve_starttls() -> ExitCode {
    let mut arguments = env::args().skip(2);
    let address = arguments.next().unwrap_or_else(|| "0.0.0.0:25".into());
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
    match litterkeep_server::reactor::serve_mx_starttls(&address, data, config) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            litterkeep_server::log::error("server", &format!("listener stopped: {error}"));
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn serve() -> ExitCode {
    eprintln!("serve-mx requires the Linux poll reactor");
    ExitCode::FAILURE
}

#[cfg(not(target_os = "linux"))]
pub(crate) fn serve_starttls() -> ExitCode {
    eprintln!("serve-mx-starttls requires the Linux poll reactor");
    ExitCode::FAILURE
}
