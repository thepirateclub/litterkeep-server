# Задача T3: Сетевой слой

Часть плана реализации веб-почты. Сначала прочитайте [README.md](README.md): в нём изложены глобальные ограничения, общий контракт, формы JSON и факты о сервере.

**Файлы:**
- Создать: `webmail/src/net.rs`, `webmail/src/net_tests.rs`
- Изменить: `webmail/src/lib.rs`

**Интерфейсы:**
- Использует: `config::Timeouts` из T2, `litterkeep_server::outbound_tls::client_config_with_roots` из T1.
- Предоставляет: `net::{TlsConfig, Stream, connect, upgrade, implicit}` как в общем контракте. `Stream` реализует `Read` и `Write`.

- [ ] **Шаг 1: Написать падающие тесты**

Создайте `webmail/src/net_tests.rs`:

```rust
use super::*;
use crate::config::Timeouts;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;
use std::time::Duration;

fn timeouts() -> Timeouts {
    Timeouts {
        connect: Duration::from_secs(2),
        read: Duration::from_secs(2),
        write: Duration::from_secs(2),
    }
}

fn echo_server() -> (String, thread::JoinHandle<Vec<u8>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address").to_string();
    let handle = thread::spawn(move || {
        let (mut socket, _) = listener.accept().expect("accept");
        let mut received = Vec::new();
        socket.read_to_end(&mut received).expect("read");
        received
    });
    (address, handle)
}

#[test]
fn connect_round_trips_bytes_over_plain_stream() {
    let (address, handle) = echo_server();
    let mut stream = Stream::Plain(connect(&address, timeouts()).expect("connect"));
    stream.write_all(b"ping").expect("write");
    stream.flush().expect("flush");
    drop(stream);
    assert_eq!(handle.join().expect("thread"), b"ping".to_vec());
}

#[test]
fn connect_to_closed_port_fails() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address").to_string();
    drop(listener);
    assert!(connect(&address, timeouts()).is_err());
}

#[test]
fn implicit_with_invalid_server_name_is_rejected() {
    let (address, _handle) = echo_server();
    let stream = connect(&address, timeouts()).expect("connect");
    let tls = TlsConfig { ca_der: vec![vec![0; 4]], server_name: "bad name".to_owned() };
    let error = implicit(stream, &tls).expect_err("server name");
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
}

#[test]
fn implicit_with_unreadable_ca_is_rejected() {
    let (address, _handle) = echo_server();
    let stream = connect(&address, timeouts()).expect("connect");
    let tls = TlsConfig { ca_der: vec![vec![0; 4]], server_name: "mail.test".to_owned() };
    let error = implicit(stream, &tls).expect_err("ca");
    assert_eq!(error.kind(), io::ErrorKind::Other);
}

```

Успешное TLS-рукопожатие не покрыто модульным тестом: для него нужен TLS-партнёр с настоящим сертификатом, и его проверяет приёмочный прогон в T20. Модульные тесты покрывают транспорт, проверку имени и отказ при нечитаемом CA.

- [ ] **Шаг 2: Запустить тесты и убедиться, что они падают**

Добавьте `pub mod net;` в `webmail/src/lib.rs`, создайте `webmail/src/net.rs` с `use crate::config::Timeouts;` и объявлением тестового модуля, затем запустите.

Запуск: `cargo test --locked -p litterkeep-webmail --lib net`
Ожидается: FAIL, неразрешённые имена `Stream`, `connect`, `implicit`, `TlsConfig`.

- [ ] **Шаг 3: Написать реализацию**

```rust
//! Транспорт: TCP с таймаутами и TLS поверх существующего клиента проекта.

use crate::config::Timeouts;
use litterkeep_server::outbound_tls::client_config_with_roots;
use rustls::pki_types::ServerName;
use rustls::{ClientConnection, StreamOwned};
use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};

/// Данные проверки сервера: корневой сертификат и имя сервера для SNI.
///
/// Имя и CA разбираются при вызове `implicit` или `upgrade`, а сертификат
/// сервера проверяется лениво, при первом чтении или записи через `Stream`.
#[derive(Clone, Debug)]
pub struct TlsConfig {
    pub ca_der: Vec<Vec<u8>>,
    pub server_name: String,
}

/// Соединение до или после TLS.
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
    Err(last.unwrap_or_else(|| {
        io::Error::new(io::ErrorKind::InvalidInput, "address does not resolve")
    }))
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
```

- [ ] **Шаг 4: Запустить тесты и проверки**

Запуск: `cargo test --locked -p litterkeep-webmail --lib` - Ожидается: PASS, 10 тестов.
Запуск: `cargo fmt --all`, `cargo fmt --all -- --check`, `cargo clippy --locked -p litterkeep-webmail --all-targets -- -D warnings`.

- [ ] **Шаг 5: Коммит**

```powershell
git add webmail
git commit -m "feat: add webmail network layer"
```
