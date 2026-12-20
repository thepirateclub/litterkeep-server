//! Установка процессных глобалей до открытия listener-ов и Store.
//!
//! Вызывается только из бинарных команд: библиотечные проверки работают со
//! своими каталогами данных и не должны менять состояние процесса.

use crate::{abuse, config, dkim, hooks, limits, registry, tls};
use std::io;
use std::path::{Path, PathBuf};

/// Читает конфигурацию каталога данных и ставит лимиты, DKIM и снимок реестра.
pub fn prepare(data_dir: &Path) -> io::Result<()> {
    let path = match std::env::var_os(config::CONFIG_ENV) {
        Some(value) if !value.is_empty() => PathBuf::from(value),
        _ => data_dir.join(config::CONFIG_FILE_NAME),
    };
    let mut dkim_config = None;
    let mut hook_config = None;
    let mut tls_config = None;
    let mut log_config = None;
    let mut imap_profile = crate::imap::profile::Profile::Standard;
    if let Some(configuration) = config::load_optional(&path)? {
        limits::install(configuration.limits)?;
        abuse::install(configuration.abuse)?;
        imap_profile = configuration.imap_profile;
        dkim_config = configuration.dkim;
        hook_config = configuration.hooks;
        tls_config = configuration.tls;
        log_config = configuration.log;
    }
    crate::imap::profile::install(imap_profile);
    if let Some(settings) = log_config {
        let resolve = |value: &str| match Path::new(value).is_absolute() {
            true => PathBuf::from(value),
            false => data_dir.join(value),
        };
        crate::log::install(crate::log::LogConfig {
            file: settings.file.as_deref().map(resolve),
            level: settings.level,
            max_bytes: settings.max_bytes,
            keep: settings.keep,
        })?;
    }
    registry::install(registry::Registry::load(data_dir)?);
    if let Some(settings) = tls_config {
        let resolve = |value: &str| match Path::new(value).is_absolute() {
            true => PathBuf::from(value),
            false => data_dir.join(value),
        };
        tls::install_paths(resolve(&settings.certificate), resolve(&settings.key));
    }
    if let Some(settings) = hook_config {
        let socket = Path::new(&settings.socket);
        let socket = match socket.is_absolute() {
            true => socket.to_path_buf(),
            false => data_dir.join(socket),
        };
        hooks::install(Some(hooks::HookConfig::new(
            socket,
            settings.timeout_ms,
            limits::max_message_size(),
        )?));
    }
    if let Some(settings) = dkim_config {
        let key = Path::new(&settings.key_path);
        let key = match key.is_absolute() {
            true => key.to_path_buf(),
            false => data_dir.join(key),
        };
        let signer = dkim::Signer::load(&settings.selector, &settings.domain, &key)?;
        dkim::install(Some(signer));
    }
    Ok(())
}
