//! Отдельный POPPASSD-сервис: implicit TLS и poll(2) без владельца Store.
//!
//! Сервис не обращается к Store и не держит writer lock: он меняет только
//! credentials и запись реестра через [`AdminChanger`]. Plaintext-режима нет:
//! до завершения TLS handshake клиент не получает ни приветствия, ни команд.

use super::{AdminChanger, GREETING, MAX_LINE, Session};
use crate::platform::linux_poll::{self, Interest};
use crate::tls_transport::ServerTls;
use rustls::ServerConfig;
use std::io::{self, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Верхняя граница одновременных соединений одного сервиса.
const MAX_CONNECTIONS: usize = 16;
/// Срок ожидания TLS handshake.
const HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(30);
/// Срок ожидания следующей команды в открытом диалоге.
const SESSION_TIMEOUT: Duration = Duration::from_secs(60);
/// Размер одного чтения из сокета.
const READ_BLOCK: usize = 8 * 1024;
/// Верхняя граница накопленного plaintext до разбора строк.
const MAX_INPUT: usize = 64 * 1024;

/// Одно соединение сервиса.
struct Connection {
    stream: TcpStream,
    tls: ServerTls,
    session: Session,
    input: Vec<u8>,
    output: Vec<u8>,
    greeted: bool,
    closing: bool,
    close_sent: bool,
    peer_closed: bool,
    deadline: Instant,
}

impl Connection {
    fn new(stream: TcpStream, tls: ServerTls) -> io::Result<Self> {
        stream.set_nonblocking(true)?;
        Ok(Self {
            stream,
            tls,
            session: Session::new(),
            input: Vec::new(),
            output: Vec::new(),
            greeted: false,
            closing: false,
            close_sent: false,
            peer_closed: false,
            deadline: Instant::now() + HANDSHAKE_TIMEOUT,
        })
    }

    /// Принимает байты сокета и разбирает полные строки диалога.
    fn on_readable(&mut self, changer: &mut AdminChanger) -> io::Result<()> {
        let mut block = [0_u8; READ_BLOCK];
        let count = match self.stream.read(&mut block) {
            Ok(0) => {
                self.peer_closed = true;
                return self.flush_encrypted();
            }
            Ok(count) => count,
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(()),
            Err(error) => return Err(error),
        };
        let plaintext = self.tls.receive(&block[..count])?;
        if self.tls.is_handshaking() {
            return self.flush_encrypted();
        }
        self.deadline = Instant::now() + SESSION_TIMEOUT;
        if !self.greeted {
            self.greeted = true;
            self.queue(GREETING.as_bytes())?;
        }
        self.input.extend_from_slice(&plaintext);
        if self.input.len() > MAX_INPUT {
            return Err(io::Error::other("poppassd input limit"));
        }
        while let Some(position) = self.input.iter().position(|byte| *byte == b'\n') {
            let line: Vec<u8> = self.input.drain(..=position).collect();
            let reply = self.session.line(&line, changer);
            self.queue(reply.as_bytes())?;
            if self.session.is_done() {
                self.closing = true;
                break;
            }
        }
        if self.input.len() > MAX_LINE {
            self.queue(b"-ERR command line too long\r\n")?;
            self.closing = true;
        }
        self.flush_encrypted()
    }

    /// Ставит plaintext в TLS writer и забирает готовые TLS-байты.
    fn queue(&mut self, plaintext: &[u8]) -> io::Result<()> {
        let accepted = self.tls.queue_plaintext(plaintext)?;
        if accepted != plaintext.len() {
            return Err(io::Error::other("poppassd tls writer limit"));
        }
        Ok(())
    }

    fn flush_encrypted(&mut self) -> io::Result<()> {
        let encrypted = self.tls.take_encrypted()?;
        self.output.extend_from_slice(&encrypted);
        self.write_pending()
    }

    /// Пишет накопленные TLS-байты, сохраняя хвост при WouldBlock.
    fn write_pending(&mut self) -> io::Result<()> {
        while !self.output.is_empty() {
            match self.stream.write(&self.output) {
                Ok(0) => return Err(io::Error::other("poppassd socket closed")),
                Ok(count) => {
                    self.output.drain(..count);
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(()),
                Err(error) => return Err(error),
            }
        }
        // close_notify отправляется ровно один раз: повторная отправка не дала бы
        // очереди опустеть и соединение крутилось бы до таймаута.
        if self.closing && !self.close_sent {
            self.close_sent = true;
            self.tls.send_close_notify();
            let encrypted = self.tls.take_encrypted()?;
            self.output.extend_from_slice(&encrypted);
        }
        Ok(())
    }

    /// Сообщает, что соединение можно закрыть без потери ответа.
    fn finished(&self) -> bool {
        let closed = self.closing && self.close_sent && self.output.is_empty();
        let drained = self.peer_closed && self.output.is_empty();
        closed || drained
    }
}

/// Запускает POPPASSD-сервис на implicit TLS до явной остановки процесса.
pub fn serve(
    address: &str,
    root: impl AsRef<Path>,
    tls_config: Arc<ServerConfig>,
) -> io::Result<()> {
    let root: PathBuf = root.as_ref().to_path_buf();
    let listener = TcpListener::bind(address)?;
    listener.set_nonblocking(true)?;
    let mut changer = AdminChanger::new(root);
    let mut connections: Vec<Connection> = Vec::new();
    loop {
        let now = Instant::now();
        let timeout = connections
            .iter()
            .map(|connection| connection.deadline)
            .min()
            .map(|deadline| {
                deadline
                    .saturating_duration_since(now)
                    .as_millis()
                    .min(1000) as i32
            })
            .unwrap_or(1000);
        let mut descriptors = vec![(
            listener.as_fd(),
            Interest {
                readable: true,
                writable: false,
            },
        )];
        for connection in &connections {
            descriptors.push((
                connection.stream.as_fd(),
                Interest {
                    readable: !connection.closing && !connection.peer_closed,
                    writable: !connection.output.is_empty() || connection.tls.wants_write(),
                },
            ));
        }
        let ready = linux_poll::wait(&descriptors, timeout)?;
        // Готовность снимается до accept: новые соединения добавляются в конец и
        // в этом проходе не обрабатываются, поэтому префикс остаётся выровненным.
        let states: Vec<linux_poll::Ready> = ready.iter().skip(1).copied().collect();
        if ready[0].readable {
            accept(&listener, &tls_config, &mut connections)?;
        }
        // Обход с конца: удаление закрытого соединения не сдвигает ещё не
        // обработанные индексы.
        let mut index = connections.len();
        while index > 0 {
            index -= 1;
            let Some(state) = states.get(index).copied() else {
                continue;
            };
            let now = Instant::now();
            let expired = now >= connections[index].deadline;
            let outcome = if expired {
                Err(io::Error::other("poppassd deadline"))
            } else if state.readable {
                connections[index].on_readable(&mut changer)
            } else if state.closed_or_error {
                let flush = connections[index].write_pending();
                let drained = connections[index].output.is_empty();
                match (flush, drained) {
                    (Ok(()), true) => Err(io::Error::other("poppassd socket closed")),
                    (Ok(()), false) => Ok(()),
                    (Err(error), _) => Err(error),
                }
            } else if state.writable {
                connections[index].write_pending()
            } else {
                Ok(())
            };
            let finished = connections[index].finished();
            if outcome.is_err() || finished {
                connections.remove(index);
            }
        }
    }
}

/// Принимает новые соединения, не превышая предел.
fn accept(
    listener: &TcpListener,
    tls_config: &Arc<ServerConfig>,
    connections: &mut Vec<Connection>,
) -> io::Result<()> {
    loop {
        if connections.len() >= MAX_CONNECTIONS {
            return Ok(());
        }
        match listener.accept() {
            Ok((stream, _)) => {
                let tls = ServerTls::new(Arc::clone(tls_config)).map_err(io::Error::other)?;
                connections.push(Connection::new(stream, tls)?);
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => return Ok(()),
            Err(error) => return Err(error),
        }
    }
}
