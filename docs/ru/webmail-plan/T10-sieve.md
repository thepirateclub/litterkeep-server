# Задача T10: Клиент ManageSieve только для чтения

Часть плана реализации веб-почты. Сначала прочитайте [README.md](README.md): в нём изложены глобальные ограничения, общий контракт, формы JSON и факты о сервере.

**Файлы:**
- Создать: `webmail/src/sieve.rs`, `webmail/src/sieve_tests.rs`
- Изменить: `webmail/src/lib.rs`
**Интерфейсы:**
- Использует: `config::{Endpoint, Timeouts, TlsMode}`, `net::{Stream, TlsConfig, connect, implicit, upgrade}` (T2, T3), `litterkeep_server::sasl::encode_plain`.
- Предоставляет: `sieve::{SieveError, SieveScript, SieveClient, connect, authenticate, list_scripts, get_script, logout}` как в общем контракте, плюс расширение `SieveClient::from_stream(reader: BufReader<Stream>, starttls: Option<&TlsConfig>) -> Result<SieveClient, SieveError>`, которое вызывает `connect` и которым тесты управляют без сети.

Факты о сервере (src/managesieve/session.rs, src/reactor/managesieve_completion.rs): приветствие состоит из строк возможностей, завершающихся `OK "ready"`; до TLS перечислен `"STARTTLS"`, после TLS перечислен `"SASL" "PLAIN SCRAM-SHA-1 SCRAM-SHA-256"`, и после рукопожатия сервер присылает новое приветствие; `AUTHENTICATE "PLAIN" "<base64>"` отвечает строками возможностей, завершающимися `OK "authenticated"` или `NO "authentication failed"`; `LISTSCRIPTS` отвечает строками `"name"` или `"name" ACTIVE` и `OK "list completed"`; `GETSCRIPT` отвечает `{n}\r\n<source>\r\nOK "get completed"`; `LOGOUT` отвечает `OK "bye"`.
- [ ] **Шаг 1: Написать падающие тесты**
Создайте `webmail/src/sieve_tests.rs`:
```
use super::*;
use std::net::{TcpListener, TcpStream};
use std::thread;
/// Отвечает на каждую принятую строку очередным ответом.
fn peer(greeting: &'static str, replies: Vec<String>) -> (String, thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address").to_string();
    let handle = thread::spawn(move || {
        let (socket, _) = listener.accept().expect("accept");
        let mut reader = BufReader::new(socket.try_clone().expect("clone"));
        let mut writer = socket;
        let (mut replies, mut received, mut text) =
            (replies.into_iter(), Vec::new(), String::new());
        writer
            .write_all(greeting.as_bytes())
            .and_then(|()| writer.flush())
            .expect("greeting");
        while reader.read_line(&mut text).expect("read") > 0 {
            received.push(text.trim_end_matches(['\r', '\n']).to_owned());
            text.clear();
            let Some(reply) = replies.next() else { break };
            writer
                .write_all(reply.as_bytes())
                .and_then(|()| writer.flush())
                .expect("reply");
        }
        received
    });
    (address, handle)
}
const GREETING: &str =
    "\"IMPLEMENTATION\" \"litterkeep-server\"\r\n\"STARTTLS\"\r\nOK \"ready\"\r\n";
fn client(address: &str) -> SieveClient {
    let tcp = TcpStream::connect(address).expect("tcp");
    SieveClient::from_stream(BufReader::new(Stream::Plain(tcp)), None).expect("client")
}
#[test]
fn authenticates_and_lists_scripts() {
    let list = "\"main\" ACTIVE\r\n\"draft \\\"one\\\"\"\r\nOK \"list completed\"\r\n".to_owned();
    let auth = "\"SASL\" \"PLAIN SCRAM-SHA-1\"\r\nOK \"authenticated\"\r\n".to_owned();
    let (address, handle) = peer(GREETING, vec![auth, list, "OK \"bye\"\r\n".to_owned()]);
    let mut sieve = client(&address);
    sieve.authenticate("alice", b"secret").expect("auth");
    let scripts = sieve.list_scripts().expect("list");
    let expected = vec![
        SieveScript {
            name: "main".to_owned(),
            active: true,
        },
        SieveScript {
            name: "draft \"one\"".to_owned(),
            active: false,
        },
    ];
    assert_eq!(scripts, expected);
    sieve.logout().expect("logout");
    drop(sieve);
    let received = handle.join().expect("thread");
    assert_eq!(
        received[0],
        format!(
            "AUTHENTICATE \"PLAIN\" \"{}\"",
            encode_plain("alice", b"secret")
        )
    );
    assert_eq!(received[1..], ["LISTSCRIPTS", "LOGOUT"]);
}
#[test]
fn get_script_reads_literal_by_quoted_name() {
    let source = "if header :contains \"Subject\" \"test\" { keep; }";
    let reply = format!(
        "{{{}}}\r\n{}\r\nOK \"get completed\"\r\n",
        source.len(),
        source
    );
    let (address, handle) = peer(GREETING, vec![reply]);
    let mut sieve = client(&address);
    let script = sieve.get_script("a\"b\\c").expect("script");
    assert_eq!(script, source);
    drop(sieve);
    let received = handle.join().expect("thread");
    assert_eq!(received, ["GETSCRIPT \"a\\\"b\\\\c\""]);
}
#[test]
fn get_script_rejects_oversized_literal() {
    let (address, handle) = peer(GREETING, vec!["{18446744073709551615}\r\n".to_owned()]);
    let mut sieve = client(&address);
    let error = sieve.get_script("main").expect_err("oversized literal");
    assert!(
        matches!(&error, SieveError::Protocol(message) if message.contains("too large")),
        "{error:?}"
    );
    drop(sieve);
    assert_eq!(handle.join().expect("thread"), ["GETSCRIPT \"main\""]);
}
#[test]
fn rejected_authentication_is_reported() {
    let (address, handle) = peer(
        GREETING,
        vec!["NO \"authentication failed\"\r\n".to_owned()],
    );
    let mut sieve = client(&address);
    let error = sieve.authenticate("alice", b"wrong").expect_err("rejected");
    assert!(
        matches!(&error, SieveError::Rejected(message) if message.contains("authentication failed")),
        "{error:?}"
    );
    drop(sieve);
    assert_eq!(handle.join().expect("thread").len(), 1);
}
#[test]
fn starttls_without_advertisement_is_a_protocol_error() {
    let greeting = "\"IMPLEMENTATION\" \"litterkeep-server\"\r\nOK \"ready\"\r\n";
    let (address, handle) = peer(greeting, Vec::new());
    let tcp = TcpStream::connect(&address).expect("tcp");
    let tls = TlsConfig {
        ca_der: vec![vec![0; 8]],
        server_name: "mail.test".to_owned(),
    };
    let error = match SieveClient::from_stream(BufReader::new(Stream::Plain(tcp)), Some(&tls)) {
        Ok(_) => panic!("STARTTLS must fail"),
        Err(error) => error,
    };
    assert!(
        matches!(&error, SieveError::Protocol(message) if message.contains("STARTTLS")),
        "{error:?}"
    );
    handle.join().expect("thread");
}
```
- [ ] **Шаг 2: Запустить тесты и убедиться, что они падают**
Добавьте `pub mod sieve;` в `webmail/src/lib.rs` и создайте `webmail/src/sieve.rs` только с объявлением тестового модуля:
```
#[cfg(test)]
#[path = "sieve_tests.rs"]
mod sieve_tests;
```
Запуск: `cargo test --locked -p litterkeep-webmail --lib sieve` - Ожидается: FAIL, неразрешённые имена `SieveClient`, `SieveError`, `SieveScript`, `Endpoint`, `Stream`, `TlsConfig`.
- [ ] **Шаг 3: Написать реализацию**
Замените `webmail/src/sieve.rs`:
```
//! Клиент ManageSieve: аутентификация, список скриптов и исходный текст скрипта.
use crate::config::{Endpoint, Timeouts, TlsMode};
use crate::net::{Stream, TlsConfig};
use litterkeep_server::sasl::encode_plain;
use std::io::{self, BufRead, BufReader, Read, Write};
/// Ошибка ManageSieve-клиента.
#[derive(Debug)]
pub enum SieveError {
    Io(io::Error),
    Rejected(String),
    Protocol(String),
}
impl From<io::Error> for SieveError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}
/// Скрипт из ответа LISTSCRIPTS.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SieveScript {
    pub name: String,
    pub active: bool,
}
/// Ответ до строки статуса OK, NO или BYE.
struct Reply {
    lines: Vec<String>,
    status: String,
    detail: String,
}
/// Одно ManageSieve-соединение веб-почты.
pub struct SieveClient {
    reader: BufReader<Stream>,
}
impl SieveClient {
    /// Подключается, читает приветствие и при режиме StartTls проходит STARTTLS.
    pub fn connect(
        endpoint: &Endpoint,
        tls: &TlsConfig,
        timeouts: Timeouts,
    ) -> Result<Self, SieveError> {
        let base = crate::net::connect(&endpoint.address, timeouts)?;
        let (stream, starttls) = match endpoint.tls {
            TlsMode::Implicit => (crate::net::implicit(base, tls)?, None),
            TlsMode::StartTls => (Stream::Plain(base), Some(tls)),
        };
        Self::from_stream(BufReader::new(stream), starttls)
    }
    /// Читает приветствие поверх готового потока и при заданном tls проходит STARTTLS.
    pub fn from_stream(
        reader: BufReader<Stream>,
        starttls: Option<&TlsConfig>,
    ) -> Result<Self, SieveError> {
        let mut client = Self { reader };
        let greeting = expect_ok(client.read_reply()?, "greeting")?;
        if let Some(tls) = starttls {
            if !greeting
                .lines
                .iter()
                .any(|line| line.trim() == "\"STARTTLS\"")
            {
                return Err(SieveError::Protocol(
                    "server does not offer STARTTLS".to_owned(),
                ));
            }
            client.write_line("STARTTLS")?;
            expect_ok(client.read_reply()?, "STARTTLS")?;
            let Stream::Plain(tcp) = client.reader.into_inner() else {
                return Err(SieveError::Protocol(
                    "STARTTLS on a secure stream".to_owned(),
                ));
            };
            client.reader = BufReader::new(crate::net::upgrade(tcp, tls)?);
            expect_ok(client.read_reply()?, "greeting")?;
        }
        Ok(client)
    }
    /// Аутентифицирует сессию механизмом SASL PLAIN.
    pub fn authenticate(&mut self, account: &str, password: &[u8]) -> Result<(), SieveError> {
        let response = encode_plain(account, password);
        self.write_line(&format!("AUTHENTICATE \"PLAIN\" \"{response}\""))?;
        expect_ok(self.read_reply()?, "AUTHENTICATE")?;
        Ok(())
    }
    /// Возвращает наборы скриптов с отметкой активного.
    pub fn list_scripts(&mut self) -> Result<Vec<SieveScript>, SieveError> {
        self.write_line("LISTSCRIPTS")?;
        let reply = expect_ok(self.read_reply()?, "LISTSCRIPTS")?;
        reply.lines.iter().map(|line| parse_script(line)).collect()
    }
    /// Возвращает исходный текст скрипта по имени.
    pub fn get_script(&mut self, name: &str) -> Result<String, SieveError> {
        if name.is_empty() || name.bytes().any(|byte| byte < 0x20 || byte == 0x7f) {
            return Err(SieveError::Protocol("invalid script name".to_owned()));
        }
        self.write_line(&format!("GETSCRIPT {}", quote(name)))?;
        let first = self.read_line()?;
        let Some(length) = literal_length(&first) else {
            return Err(SieveError::Rejected(format!("GETSCRIPT: {first}")));
        };
        const MAX_LITERAL: usize = 64 * 1024 * 1024;
        if length > MAX_LITERAL {
            return Err(SieveError::Protocol(
                "script literal is too large".to_owned(),
            ));
        }
        let mut data = vec![0_u8; length];
        self.reader.read_exact(&mut data)?;
        expect_ok(self.read_reply()?, "GETSCRIPT")?;
        String::from_utf8(data)
            .map_err(|_| SieveError::Protocol("script literal is not UTF-8".to_owned()))
    }
    /// Завершает сессию командой LOGOUT.
    pub fn logout(&mut self) -> Result<(), SieveError> {
        self.write_line("LOGOUT")?;
        expect_ok(self.read_reply()?, "LOGOUT")?;
        Ok(())
    }
    fn write_line(&mut self, line: &str) -> Result<(), SieveError> {
        let writer = self.reader.get_mut();
        writer.write_all(line.as_bytes())?;
        writer.write_all(b"\r\n")?;
        writer.flush()?;
        Ok(())
    }
    fn read_line(&mut self) -> Result<String, SieveError> {
        let mut buffer = Vec::new();
        let read = self.reader.read_until(b'\n', &mut buffer)?;
        let text = std::str::from_utf8(&buffer)
            .map_err(|_| SieveError::Protocol("bad response".to_owned()))?;
        match (read, text.strip_suffix("\r\n")) {
            (0, _) | (_, None) => Err(SieveError::Protocol("bad response".to_owned())),
            (_, Some(line)) => Ok(line.to_owned()),
        }
    }
    fn read_reply(&mut self) -> Result<Reply, SieveError> {
        let mut lines = Vec::new();
        loop {
            let line = self.read_line()?;
            let status = match line.split(' ').next() {
                Some(verb @ ("OK" | "NO" | "BYE")) => verb,
                _ => {
                    lines.push(line);
                    continue;
                }
            };
            let detail = line
                .split_once(' ')
                .map(|(_, rest)| rest.to_owned())
                .unwrap_or_default();
            return Ok(Reply {
                lines,
                status: status.to_owned(),
                detail,
            });
        }
    }
}
fn expect_ok(reply: Reply, what: &str) -> Result<Reply, SieveError> {
    match reply.status == "OK" {
        true => Ok(reply),
        false => Err(SieveError::Rejected(format!("{what}: {}", reply.detail))),
    }
}
fn parse_script(line: &str) -> Result<SieveScript, SieveError> {
    let mut characters = line.chars();
    let name = quoted(&mut characters)?;
    match characters.as_str() {
        "" => Ok(SieveScript {
            name,
            active: false,
        }),
        " ACTIVE" => Ok(SieveScript { name, active: true }),
        _ => Err(SieveError::Protocol(format!(
            "unexpected LISTSCRIPTS line: {line}"
        ))),
    }
}
fn quoted(characters: &mut std::str::Chars<'_>) -> Result<String, SieveError> {
    if characters.next() != Some('"') {
        return Err(SieveError::Protocol("expected quoted string".to_owned()));
    }
    let mut value = String::new();
    loop {
        match characters.next() {
            Some('"') => return Ok(value),
            Some('\\') => match characters.next() {
                Some(escaped @ ('"' | '\\')) => value.push(escaped),
                _ => return Err(SieveError::Protocol("invalid escape".to_owned())),
            },
            Some(character) => value.push(character),
            None => {
                return Err(SieveError::Protocol(
                    "unterminated quoted string".to_owned(),
                ));
            }
        }
    }
}
fn quote(value: &str) -> String {
    format!("\"{}\"", value.replace('\\', "\\\\").replace('"', "\\\""))
}
fn literal_length(line: &str) -> Option<usize> {
    let inner = line.strip_prefix('{')?.strip_suffix('}')?;
    inner.strip_suffix('+').unwrap_or(inner).parse().ok()
}
#[cfg(test)]
#[path = "sieve_tests.rs"]
mod sieve_tests;
```
- [ ] **Шаг 4: Запустить тесты и проверки**
Запуск: `cargo test --locked -p litterkeep-webmail --lib sieve` - Ожидается: PASS, 5 тестов.
Запуск: `cargo fmt --all`, `cargo fmt --all -- --check`, `cargo clippy --locked -p litterkeep-webmail --all-targets -- -D warnings`, `cargo test --locked -p litterkeep-webmail --lib` - Ожидается: PASS, прежний итог плюс 5 тестов этого модуля.
- [ ] **Шаг 5: Коммит**
```powershell
git add webmail/src/lib.rs webmail/src/sieve.rs webmail/src/sieve_tests.rs
git commit -m "feat: add webmail managesieve client"
```
