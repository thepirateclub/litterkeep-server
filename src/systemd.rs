//! Уведомления systemd без внешних зависимостей и без unsafe.

use std::io;
use std::os::unix::net::UnixDatagram;
use std::path::PathBuf;

/// Отправляет одну строку состояния в `NOTIFY_SOCKET`, если он задан.
pub fn notify(state: &str) -> io::Result<()> {
    let Some(value) = std::env::var_os("NOTIFY_SOCKET") else {
        return Ok(());
    };
    let path = PathBuf::from(value);
    // Абстрактные сокеты требуют unsafe, поэтому такой режим не поддерживается.
    if !path.is_absolute() {
        return Ok(());
    }
    let datagram = UnixDatagram::unbound()?;
    datagram.connect(path)?;
    datagram.send(state.as_bytes())?;
    Ok(())
}

/// Сообщает systemd, что listener-ы открыты и процесс готов обслуживать.
pub fn notify_ready() {
    let _ = notify("READY=1");
}

/// Сообщает systemd, что начато корректное завершение процесса.
pub fn notify_stopping() {
    let _ = notify("STOPPING=1");
}
