# Задача T4: IMAP-соединение и аутентификация (часть 1 из 2)

Часть плана реализации веб-почты. Сначала прочитайте [README.md](README.md): в нём изложены глобальные ограничения, общий контракт, формы JSON и факты о сервере.

**Файлы:**
- Создать: `webmail/src/imap/mod.rs`, `webmail/src/imap/reader.rs`, `webmail/src/imap/peer_support.rs`, `webmail/src/imap/connection_tests.rs`
- Изменить: `webmail/src/lib.rs` (добавить `pub mod imap;`)

**Интерфейсы:**
- Использует: `config::{Endpoint, TlsMode, Timeouts}` из T2; `net::{connect, implicit, upgrade, Stream, TlsConfig}` из T3.
- Предоставляет: `imap::{Status, ImapError, Untagged, Response, Client}` как в общем контракте, с `Display`, `std::error::Error` и `From<io::Error>` для `ImapError`. Расширение контракта для тестируемости: `Client::from_stream(stream: BufReader<Stream>, starttls: Option<&TlsConfig>) -> Result<Self, ImapError>`, точка входа без сети, которую вызывает `connect`. Внутримодульные помощники, используемые в последующих задачах: `protocol(I) -> ImapError`, `quote(&str) -> Result<String, ImapError>`.

Факты о сервере, на которые опирается эта задача: приветствие имеет вид `* OK IMAP4rev1 litterkeep-server` (`src/reactor/session.rs:280`), поэтому клиент принимает любую строку `* OK`; `CAPABILITY` отвечает `* CAPABILITY ...` (`src/reactor/imap_capability.rs:29`); завершения `NO` и `BAD` заканчивают команду отказом (`src/seed/imap_client.rs:133`). Счётчик тегов начинается с `W1`; каждый тестовый партнёр ниже предполагает такую же нумерацию.

- [ ] **Шаг 1: Написать падающие тесты**

Создайте `webmail/src/imap/peer_support.rs`:

```rust
//! Скриптовый IMAP-peer на локальном TCP для тестов клиента.

use super::{Client, Timeouts};
use crate::net::{self, Stream};
use std::io::{BufReader, Read, Write};
use std::net::TcpListener;
use std::thread;

/// Приветствие, CAPABILITY и завершение первой команды тестового клиента.
pub(crate) const HANDSHAKE: &str =
    "* OK ready\r\n* CAPABILITY IMAP4rev1 UIDPLUS UTF8=ACCEPT\r\nW1 OK CAPABILITY completed\r\n";

pub(crate) fn timeouts() -> Timeouts {
    Timeouts {
        connect: std::time::Duration::from_secs(2),
        read: std::time::Duration::from_secs(2),
        write: std::time::Duration::from_secs(2),
    }
}

/// Отдаёт клиенту скрипт и возвращает поток с журналом запросов.
pub(crate) fn serve(script: &str) -> (Stream, thread::JoinHandle<Vec<u8>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address");
    let bytes = script.as_bytes().to_vec();
    let handle = thread::spawn(move || {
        let (mut socket, _) = listener.accept().expect("accept");
        socket.write_all(&bytes).expect("write");
        socket.flush().expect("flush");
        let mut received = Vec::new();
        socket.read_to_end(&mut received).expect("read");
        received
    });
    let stream = net::connect(&address.to_string(), timeouts()).expect("connect");
    (Stream::Plain(stream), handle)
}

/// Создаёт клиента, прошедшего приветствие и CAPABILITY.
pub(crate) fn client_with(script: &str) -> (Client, thread::JoinHandle<Vec<u8>>) {
    let (stream, handle) = serve(&format!("{HANDSHAKE}{script}"));
    let client = Client::from_stream(BufReader::new(stream), None).expect("client");
    (client, handle)
}
```

Создайте `webmail/src/imap/connection_tests.rs`:

```rust
use super::*;
use crate::imap::peer_support::{client_with, serve};
use crate::net::TlsConfig;
use std::io::BufReader;

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).expect("utf8")
}

#[test]
fn from_stream_reads_greeting_and_capabilities() {
    let (client, handle) = client_with("");
    assert!(client.capability().contains("UIDPLUS"));
    assert!(client.capability().contains("UTF8=ACCEPT"));
    drop(client);
    assert_eq!(text(handle.join().expect("thread")), "W1 CAPABILITY\r\n");
}

#[test]
fn login_enables_utf8_after_login() {
    let script = concat!(
        "W2 OK LOGIN completed\r\n",
        "* ENABLED UTF8=ACCEPT\r\n",
        "W3 OK ENABLE completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    client
        .login("alice@litterkeep.test", b"pa\"ss\\1")
        .expect("login");
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!(
            "W1 CAPABILITY\r\n",
            r#"W2 LOGIN "alice@litterkeep.test" "pa\"ss\\1""#,
            "\r\n",
            "W3 ENABLE UTF8=ACCEPT\r\n",
        )
    );
}

#[test]
fn login_without_utf8_sends_login_directly() {
    let script = concat!(
        "* OK ready\r\n",
        "* CAPABILITY IMAP4rev1 UIDPLUS\r\n",
        "W1 OK CAPABILITY completed\r\n",
        "W2 OK LOGIN completed\r\n",
    );
    let (stream, handle) = serve(script);
    let mut client = Client::from_stream(BufReader::new(stream), None).expect("client");
    client.login("bob", b"secret").expect("login");
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!("W1 CAPABILITY\r\n", "W2 LOGIN \"bob\" \"secret\"\r\n")
    );
}

#[test]
fn execute_collects_untagged_lines_and_text() {
    let script = concat!(
        "* LIST () \"/\" \"INBOX\"\r\n",
        "W2 OK [READONLY] LIST completed\r\n",
        "* BYE logout\r\n",
        "W3 OK LOGOUT completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let response = client.execute("LIST \"\" \"*\"").expect("list");
    assert_eq!(
        response.untagged,
        vec![Untagged::Line("* LIST () \"/\" \"INBOX\"".to_owned())]
    );
    assert_eq!(response.text, "[READONLY] LIST completed");
    client.logout().expect("logout");
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!(
            "W1 CAPABILITY\r\n",
            "W2 LIST \"\" \"*\"\r\n",
            "W3 LOGOUT\r\n",
        )
    );
}

#[test]
fn execute_keeps_literal_after_line_with_placeholder() {
    let script = concat!(
        "* 3 FETCH (UID 5 BODY[] {5}\r\n",
        "hello)\r\n",
        "W2 OK FETCH completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let response = client.execute("UID FETCH 5 (BODY.PEEK[])").expect("fetch");
    assert_eq!(
        response.untagged,
        vec![
            Untagged::Line("* 3 FETCH (UID 5 BODY[] \0)".to_owned()),
            Untagged::Literal(b"hello".to_vec()),
        ]
    );
    drop(client);
    handle.join().expect("thread");
}

#[test]
fn execute_reports_no_and_bad_as_rejected() {
    let script = concat!(
        "W2 NO mailbox does not exist\r\n",
        "W3 BAD unknown command\r\n",
    );
    let (mut client, handle) = client_with(script);
    let error = client.execute("EXAMINE \"Missing\"").expect_err("no");
    assert!(matches!(
        error,
        ImapError::Rejected { status: Status::No, ref text } if text == "mailbox does not exist"
    ));
    let error = client.execute("BOGUS").expect_err("bad");
    assert!(matches!(
        error,
        ImapError::Rejected { status: Status::Bad, .. }
    ));
    drop(client);
    handle.join().expect("thread");
}

#[test]
fn execute_rejects_unexpected_continuation() {
    let (mut client, handle) = client_with("+ send literal\r\n");
    let error = client
        .execute("APPEND \"Drafts\" {1}")
        .expect_err("continuation");
    assert!(matches!(error, ImapError::Protocol(_)));
    drop(client);
    handle.join().expect("thread");
}

#[test]
fn starttls_sends_command_and_fails_on_plaintext_peer() {
    let script = concat!(
        "* OK ready\r\n",
        "W1 OK Begin TLS negotiation now\r\n",
        "W2 OK CAPABILITY completed\r\n",
    );
    let (stream, handle) = serve(script);
    let tls = TlsConfig {
        ca_der: vec![vec![0; 4]],
        server_name: "mail.test".to_owned(),
    };
    let result = Client::from_stream(BufReader::new(stream), Some(&tls));
    assert!(matches!(result, Err(ImapError::Io(_))));
    let received = String::from_utf8_lossy(&handle.join().expect("thread")).into_owned();
    assert!(received.starts_with("W1 STARTTLS\r\n"), "{received}");
}
```

Добавьте `pub mod imap;` в список модулей в `webmail/src/lib.rs` между `config` и `net` и создайте `webmail/src/imap/mod.rs` только с тестовыми модулями:

```rust
//! IMAP-клиент: соединение, вход, выполнение команд и разбор ответов.

#[cfg(test)]
#[path = "connection_tests.rs"]
mod connection_tests;
#[cfg(test)]
#[path = "peer_support.rs"]
mod peer_support;
```

- [ ] **Шаг 2: Запустить тесты и убедиться, что они падают**

Запуск: `cargo test --locked -p litterkeep-webmail --lib imap`
Ожидается: ошибка компиляции, неразрешённые импорты `super::Client` и `super::Timeouts` в `peer_support.rs`, неразрешённые имена `ImapError`, `Status`, `Untagged` в `connection_tests.rs`.
