//! Nonblocking Unix-domain listener и короткие control connections.

use super::Command;
use std::io::{self, Read, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::{
    fs::{FileTypeExt, PermissionsExt},
    net::{UnixListener, UnixStream},
};
use std::path::{Path, PathBuf};

const MAX_REQUEST: usize = 256;
const ACCEPT_BUDGET: usize = 8;
const MAX_CONNECTIONS: usize = 16;

/// Владелец local socket, размещённого внутри data-dir сервера.
pub struct Listener {
    listener: UnixListener,
    path: PathBuf,
    locator: Option<PathBuf>,
}

impl Listener {
    /// Создаёт сокет в локальном runtime-dir и owner-only locator в data-dir.
    ///
    /// Сокет намеренно не создаётся сначала на shared volume: Docker Desktop
    /// способен не вернуть ошибку, а навсегда заблокировать системный `bind`.
    pub fn bind(root: impl AsRef<Path>) -> io::Result<Self> {
        bind_temporary_socket(root.as_ref())
    }

    /// Descriptor контролируется тем же poll-loop, что и почтовые listener-ы.
    pub fn as_fd(&self) -> BorrowedFd<'_> {
        self.listener.as_fd()
    }

    /// Принимает ограниченное число клиентов, не создавая поток на диагностику.
    pub fn accept(&self, sessions: &mut Vec<Option<Connection>>) -> io::Result<()> {
        for _ in 0..ACCEPT_BUDGET {
            match self.listener.accept() {
                Ok((stream, _)) => place(sessions, Connection::new(stream)?),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(()),
                Err(error) => return Err(error),
            }
        }
        Ok(())
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
        if let Some(locator) = self.locator.as_ref() {
            let _ = std::fs::remove_file(locator);
        }
    }
}

/// Одна короткая команда, которую reactor обслуживает по readable/writable readiness.
pub struct Connection {
    stream: UnixStream,
    input: Vec<u8>,
    output: Vec<u8>,
    waiting: bool,
    answered: bool,
}

/// Ответ на одну команду: готовый текст либо отложенное завершение.
pub enum Reply {
    Text(String),
    /// Ответ придёт позже через `Connection::complete`.
    Deferred,
}

/// Итог одного readiness-step без неявного закрытия socket-а.
pub enum ServiceResult {
    Keep,
    Close,
}

impl Connection {
    fn new(stream: UnixStream) -> io::Result<Self> {
        stream.set_nonblocking(true)?;
        Ok(Self {
            stream,
            input: Vec::new(),
            output: Vec::new(),
            waiting: false,
            answered: false,
        })
    }

    pub fn as_fd(&self) -> BorrowedFd<'_> {
        self.stream.as_fd()
    }

    pub fn wants_write(&self) -> bool {
        !self.output.is_empty()
    }

    /// Отвечает на отложенную команду, когда владелец Store завершил работу.
    pub fn complete(&mut self, text: &str) {
        self.waiting = false;
        self.answered = true;
        self.output = text.as_bytes().to_vec();
    }

    /// Сообщает, что соединение ждёт отложенного ответа.
    pub fn waiting(&self) -> bool {
        self.waiting
    }

    pub fn service(
        &mut self,
        readable: bool,
        writable: bool,
        handler: &mut dyn FnMut(Command) -> Reply,
    ) -> io::Result<ServiceResult> {
        if self.waiting {
            if writable {
                self.write_response()?;
            }
            return Ok(ServiceResult::Keep);
        }
        if readable {
            self.read_request(handler)?;
        }
        if writable {
            self.write_response()?;
        }
        if self.waiting {
            return Ok(ServiceResult::Keep);
        }
        let finished = self.answered || !self.input.is_empty();
        match (self.output.is_empty(), finished) {
            (true, true) => Ok(ServiceResult::Close),
            (true, false) | (false, _) => Ok(ServiceResult::Keep),
        }
    }

    fn read_request(&mut self, handler: &mut dyn FnMut(Command) -> Reply) -> io::Result<()> {
        let mut chunk = [0_u8; 128];
        loop {
            match self.stream.read(&mut chunk) {
                Ok(0) => return Ok(()),
                Ok(count) => {
                    let Some(received) = chunk.get(..count) else {
                        return Err(io::Error::other("invalid control read length"));
                    };
                    self.input.extend_from_slice(received);
                    if self.input.len() > MAX_REQUEST {
                        self.output = b"ERROR request too long\n".to_vec();
                        return Ok(());
                    }
                    if self.input.contains(&b'\n') {
                        match parse_reply(handler, &self.input) {
                            Reply::Text(text) => {
                                self.answered = true;
                                self.output = text.into_bytes();
                            }
                            Reply::Deferred => {
                                self.input.clear();
                                self.waiting = true;
                            }
                        }
                        return Ok(());
                    }
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(()),
                Err(error) => return Err(error),
            }
        }
    }

    /// Дописывает буфер ответа перед завершением процесса.
    ///
    /// Обычный путь отвечает по readiness, но при graceful shutdown цикл
    /// реактора уже вышел, поэтому ожидающий ответ нельзя оставлять в буфере.
    pub fn finish(&mut self) -> io::Result<()> {
        if self.output.is_empty() {
            return Ok(());
        }
        self.stream.set_nonblocking(false)?;
        self.stream.write_all(&self.output)?;
        self.output.clear();
        Ok(())
    }

    fn write_response(&mut self) -> io::Result<()> {
        match self.stream.write(&self.output) {
            Ok(count) => {
                self.output.drain(..count);
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
            Err(error) => return Err(error),
        }
        Ok(())
    }
}

fn parse_reply(handler: &mut dyn FnMut(Command) -> Reply, bytes: &[u8]) -> Reply {
    let line = std::str::from_utf8(bytes).unwrap_or_default();
    match Command::parse(line) {
        Ok(command) => handler(command),
        Err(error) => Reply::Text(format!("ERROR {error}\n")),
    }
}

fn place(sessions: &mut Vec<Option<Connection>>, connection: Connection) {
    let has_capacity = sessions.len() < MAX_CONNECTIONS;
    match sessions.iter_mut().find(|entry| entry.is_none()) {
        Some(slot) => *slot = Some(connection),
        None if has_capacity => sessions.push(Some(connection)),
        // Local control не получает неограниченный admission: новый peer
        // закрывается немедленно, не вытесняя уже диагностируемую сессию.
        None => drop(connection),
    }
}

fn remove_stale_socket(path: &Path) -> io::Result<()> {
    let metadata = match std::fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    if metadata.file_type().is_socket() {
        return std::fs::remove_file(path);
    }
    if metadata.len() == 0 {
        // Shared folder Docker Desktop материализует неудачный Unix bind
        // нулевым placeholder. Пока удерживается Store lock, `runtime.sock`
        // принадлежит только серверу, поэтому пользовательский файл не затронут.
        return std::fs::remove_file(path);
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "control path is not a socket",
    ))
}

/// Связанные с Windows shared volume файловые системы могут не поддерживать socket inode.
fn bind_temporary_socket(root: &Path) -> io::Result<Listener> {
    let path = std::env::temp_dir().join(format!("litterkeep-control-{}.sock", std::process::id()));
    let listener = bind_socket(&path)?;
    let locator = root.join("runtime.control");
    let write_result = std::fs::write(&locator, path.as_os_str().as_encoded_bytes());
    if let Err(error) = write_result {
        drop(listener);
        let _ = std::fs::remove_file(&path);
        return Err(error);
    }
    std::fs::set_permissions(&locator, std::fs::Permissions::from_mode(0o600))?;
    Ok(Listener {
        listener,
        path,
        locator: Some(locator),
    })
}

/// Создаёт socket и сразу ограничивает filesystem permissions до owner-only.
fn bind_socket(path: &Path) -> io::Result<UnixListener> {
    remove_stale_socket(path)?;
    let listener = UnixListener::bind(path)?;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600))?;
    listener.set_nonblocking(true)?;
    Ok(listener)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deferred_reply_is_written_and_the_connection_closes() {
        use std::io::{Read, Write};
        let (stream, mut peer) = UnixStream::pair().expect("pair");
        let mut connection = Connection::new(stream).expect("connection");
        peer.write_all(b"backup /tmp/copy\n").expect("request");
        let mut handler = |command: Command| match command {
            Command::Backup(_) => Reply::Deferred,
            _ => Reply::Text("ERROR unexpected\n".to_owned()),
        };
        let mut deferred = false;
        for _ in 0..1000 {
            match connection
                .service(true, false, &mut handler)
                .expect("service")
            {
                ServiceResult::Keep if connection.waiting() => {
                    deferred = true;
                    break;
                }
                ServiceResult::Keep => std::thread::yield_now(),
                ServiceResult::Close => panic!("closed before the deferred answer"),
            }
        }
        assert!(deferred);
        connection.complete("BACKUP ok files=1\n");
        for _ in 0..1000 {
            match connection
                .service(false, true, &mut handler)
                .expect("service")
            {
                ServiceResult::Close => break,
                ServiceResult::Keep => std::thread::yield_now(),
            }
        }
        drop(connection);
        let mut answer = String::new();
        peer.read_to_string(&mut answer).expect("answer");
        assert_eq!(answer, "BACKUP ok files=1\n");
    }

    #[test]
    fn control_admission_keeps_slot_table_bounded() {
        let mut sessions = Vec::new();
        for _ in 0..=MAX_CONNECTIONS {
            let (stream, _peer) = UnixStream::pair().expect("pair");
            place(&mut sessions, Connection::new(stream).expect("connection"));
        }
        assert_eq!(sessions.len(), MAX_CONNECTIONS);
    }
}
