//! Транспорт: TCP с таймаутами и TLS поверх существующего клиента проекта.

use crate::config::Timeouts;
use litterkeep_server::outbound_tls::client_config_with_roots;
use rustls::pki_types::ServerName;
use rustls::{ClientConnection, StreamOwned};
use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};

/// Данные проверки сервера: корневые сертификаты и имя сервера для SNI.
///
/// Имя и CA разбираются при вызове `implicit` или `upgrade`, а сертификат
/// сервера проверяется лениво, при первом чтении или записи через `Stream`.
#[derive(Clone, Debug)]
pub struct TlsConfig {
    pub ca_der: Vec<Vec<u8>>,
    pub server_name: String,
}

/// Соединение до или после TLS.
#[derive(Debug)]
pub enum Stream {
    Plain(TcpStream),
    Tls(Box<StreamOwned<ClientConnection, TcpStream>>),
}

impl Read for Stream {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Plain(stream) => stream.read(buffer),
            Self::Tls(stream) => stream.read(buffer),
        }
    }
}

impl Write for Stream {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        match self {
            Self::Plain(stream) => stream.write(buffer),
            Self::Tls(stream) => stream.write(buffer),
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        match self {
            Self::Plain(stream) => stream.flush(),
            Self::Tls(stream) => stream.flush(),
        }
    }
}

/// Соединяется с первым доступным адресом и ставит таймауты.
pub fn connect(address: &str, timeouts: Timeouts) -> io::Result<TcpStream> {
    let mut last: Option<io::Error> = None;
    for candidate in address.to_socket_addrs()? {
        match TcpStream::connect_timeout(&candidate, timeouts.connect) {
            Ok(stream) => {
                stream.set_read_timeout(Some(timeouts.read))?;
                stream.set_write_timeout(Some(timeouts.write))?;
                stream.set_nodelay(true)?;
                return Ok(stream);
            }
            Err(error) => last = Some(error),
        }
    }
    Err(last
        .unwrap_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "address does not resolve")))
}

/// Неявный TLS: разбирает имя сервера и CA и оборачивает соединение.
///
/// Рукопожатие TLS выполняется лениво, при первом чтении или записи через
/// возвращённый `Stream`; тогда же проверяется сертификат сервера. Ошибка
/// рукопожатия или проверки сертификата приходит как ошибка ввода-вывода из
/// этого первого чтения или записи, а не из `implicit`.
pub fn implicit(stream: TcpStream, tls: &TlsConfig) -> io::Result<Stream> {
    let name = ServerName::try_from(tls.server_name.clone())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "invalid TLS server name"))?;
    let config = client_config_with_roots(&tls.ca_der)?;
    let connection = ClientConnection::new(config, name).map_err(io::Error::other)?;
    Ok(Stream::Tls(Box::new(StreamOwned::new(connection, stream))))
}

/// TLS после команды STARTTLS протокола: транспорт тот же, что и у `implicit`.
///
/// Рукопожатие и проверка сертификата сервера также выполняются лениво, при
/// первом чтении или записи через возвращённый `Stream`.
pub fn upgrade(stream: TcpStream, tls: &TlsConfig) -> io::Result<Stream> {
    implicit(stream, tls)
}

#[cfg(test)]
#[path = "net_tests.rs"]
mod net_tests;
