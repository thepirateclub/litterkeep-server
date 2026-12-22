# Task T4: IMAP connection and authentication (part 2 of 2)

Part of the webmail implementation plan. This file continues [T04a-imap-tests.md](T04a-imap-tests.md) from Step 3.

- [ ] **Step 3: Write the implementation**

Create `webmail/src/imap/reader.rs`:

```rust
//! Чтение строк и литералов IMAP-ответа по байтам.

use super::{ImapError, Status, protocol};
use std::io::BufRead;

/// Событие сервера на уровне протокола.
pub(super) enum Event {
    /// Untagged-строка с NUL на месте каждого литерала и сами литералы.
    Untagged { line: String, literals: Vec<Vec<u8>> },
    /// Завершающая строка своей команды.
    Tagged { tag: String, status: Status, text: String },
    /// Приглашение продолжить команду с литералом.
    Continuation(String),
}

/// Читает следующее событие сервера.
pub(super) fn read_event<R: BufRead>(reader: &mut R) -> Result<Event, ImapError> {
    let (line, literals) = read_logical(reader)?;
    if line.starts_with('*') {
        return Ok(Event::Untagged { line, literals });
    }
    let Some(rest) = line.strip_prefix('+') else {
        if !literals.is_empty() {
            return Err(protocol("IMAP literal in tagged line"));
        }
        let (tag, rest) = line
            .split_once(' ')
            .ok_or_else(|| protocol(format!("malformed IMAP line: {line}")))?;
        if tag.is_empty() || !tag.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'.') {
            return Err(protocol(format!("invalid IMAP tag: {line}")));
        }
        let (word, text) = match rest.split_once(' ') {
            Some((word, tail)) => (word, tail.trim().to_owned()),
            None => (rest, String::new()),
        };
        let status = match word.to_ascii_uppercase().as_str() {
            "OK" => Status::Ok,
            "NO" => Status::No,
            "BAD" => Status::Bad,
            _ => return Err(protocol(format!("unknown IMAP status: {line}"))),
        };
        return Ok(Event::Tagged {
            tag: tag.to_owned(),
            status,
            text,
        });
    };
    Ok(Event::Continuation(rest.trim_start().to_owned()))
}

fn read_logical<R: BufRead>(reader: &mut R) -> Result<(String, Vec<Vec<u8>>), ImapError> {
    const MAX_LITERAL: usize = 64 * 1024 * 1024;
    let mut text = read_text_line(reader)?;
    let mut literals = Vec::new();
    while let Some((open, length)) = trailing_literal(&text) {
        if length > MAX_LITERAL {
            return Err(protocol("IMAP literal is too large"));
        }
        text.truncate(open);
        text.push('\0');
        let mut bytes = vec![0_u8; length];
        reader.read_exact(&mut bytes)?;
        literals.push(bytes);
        text.push_str(&read_text_line(reader)?);
    }
    Ok((text, literals))
}

fn read_text_line<R: BufRead>(reader: &mut R) -> Result<String, ImapError> {
    let mut raw = Vec::new();
    if reader.read_until(b'\n', &mut raw)? == 0 {
        return Err(ImapError::Io(std::io::Error::new(
            std::io::ErrorKind::UnexpectedEof,
            "IMAP peer closed",
        )));
    }
    if raw.pop() != Some(b'\n') {
        return Err(protocol("unterminated IMAP line"));
    }
    if raw.last() == Some(&b'\r') {
        raw.pop();
    }
    String::from_utf8(raw).map_err(|_| protocol("IMAP line is not UTF-8"))
}

/// Находит маркер литерала {n} или {n+} в конце строки: смещение и размер.
fn trailing_literal(text: &str) -> Option<(usize, usize)> {
    let open = text.rfind('{')?;
    let body = text.get(open + 1..)?.strip_suffix('}')?;
    let digits = match body.strip_suffix('+') {
        Some(without_plus) => without_plus,
        None => body,
    };
    if digits.is_empty() || !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let length = digits.parse().ok()?;
    Some((open, length))
}
```

Replace `webmail/src/imap/mod.rs` with the full client:

```rust
//! IMAP-клиент: соединение, вход, выполнение команд и разбор ответов.

use crate::config::{Endpoint, Timeouts, TlsMode};
use crate::net::{self, Stream, TlsConfig};
use std::collections::BTreeSet;
use std::fmt;
use std::io::{self, BufReader, Write};

mod reader;

use reader::Event;

#[cfg(test)]
#[path = "connection_tests.rs"]
mod connection_tests;
#[cfg(test)]
#[path = "peer_support.rs"]
mod peer_support;

/// Статус завершающей строки ответа.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Status {
    Ok,
    No,
    Bad,
}

/// Ошибка IMAP-клиента.
#[derive(Debug)]
pub enum ImapError {
    Io(io::Error),
    Rejected { status: Status, text: String },
    Protocol(String),
}

impl fmt::Display for ImapError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "IMAP I/O error: {error}"),
            Self::Rejected { status, text } => {
                write!(formatter, "IMAP rejected ({status:?}): {text}")
            }
            Self::Protocol(reason) => write!(formatter, "IMAP protocol error: {reason}"),
        }
    }
}

impl std::error::Error for ImapError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            Self::Rejected { .. } | Self::Protocol(_) => None,
        }
    }
}

impl From<io::Error> for ImapError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

/// Строка или литерал untagged-ответа в порядке получения.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Untagged {
    Line(String),
    Literal(Vec<u8>),
}

/// Итог выполненной команды.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Response {
    pub untagged: Vec<Untagged>,
    pub text: String,
}

/// Клиент IMAP поверх одного соединения.
pub struct Client {
    reader: BufReader<Stream>,
    next_tag: u64,
    capabilities: BTreeSet<String>,
}

impl Client {
    /// Подключается к серверу, поднимает TLS по режиму адреса и читает CAPABILITY.
    pub fn connect(
        endpoint: &Endpoint,
        tls: &TlsConfig,
        timeouts: Timeouts,
    ) -> Result<Self, ImapError> {
        let tcp = net::connect(&endpoint.address, timeouts)?;
        match endpoint.tls {
            TlsMode::Implicit => Self::from_stream(BufReader::new(net::implicit(tcp, tls)?), None),
            TlsMode::StartTls => Self::from_stream(BufReader::new(Stream::Plain(tcp)), Some(tls)),
        }
    }

    /// Создаёт клиента из готового потока: приветствие, STARTTLS, CAPABILITY.
    pub fn from_stream(
        stream: BufReader<Stream>,
        starttls: Option<&TlsConfig>,
    ) -> Result<Self, ImapError> {
        let mut client = Self {
            reader: stream,
            next_tag: 1,
            capabilities: BTreeSet::new(),
        };
        client.read_greeting()?;
        if let Some(tls) = starttls {
            client.execute("STARTTLS")?;
            let stream = client.reader.into_inner();
            let tcp = match stream {
                Stream::Plain(tcp) => tcp,
                Stream::Tls(_) => return Err(protocol("STARTTLS requires a plain stream")),
            };
            client.reader = BufReader::new(net::upgrade(tcp, tls)?);
        }
        client.refresh_capabilities()?;
        Ok(client)
    }

    /// Возможности сервера из последней команды CAPABILITY.
    pub fn capability(&self) -> &BTreeSet<String> {
        &self.capabilities
    }

    /// Входит в аккаунт; при UTF8=ACCEPT включает UTF-8 режим строк после входа.
    pub fn login(&mut self, account: &str, password: &[u8]) -> Result<(), ImapError> {
        let password =
            std::str::from_utf8(password).map_err(|_| protocol("password is not UTF-8"))?;
        self.execute(&format!("LOGIN {} {}", quote(account)?, quote(password)?))?;
        // Сервер отвечает `NO authenticate first` на ENABLE до входа (src/reactor/imap_enable.rs:15).
        if self.has_capability("UTF8=ACCEPT") {
            self.execute("ENABLE UTF8=ACCEPT")?;
        }
        Ok(())
    }

    /// Выполняет команду и собирает untagged-ответы до своего тега.
    pub fn execute(&mut self, command: &str) -> Result<Response, ImapError> {
        let tag = self.begin(command)?;
        self.finish(&tag, Vec::new())
    }

    /// Завершает сеанс командой LOGOUT.
    pub fn logout(&mut self) -> Result<(), ImapError> {
        self.execute("LOGOUT")?;
        Ok(())
    }

    fn read_greeting(&mut self) -> Result<(), ImapError> {
        match self.read_event()? {
            Event::Untagged { line, .. } if line.starts_with("* OK") => Ok(()),
            Event::Untagged { line, .. } => Err(protocol(format!("unexpected greeting: {line}"))),
            _ => Err(protocol("greeting is not untagged")),
        }
    }

    fn refresh_capabilities(&mut self) -> Result<(), ImapError> {
        let response = self.execute("CAPABILITY")?;
        let mut capabilities = BTreeSet::new();
        for item in &response.untagged {
            let Untagged::Line(line) = item else {
                continue;
            };
            let Some(rest) = line.strip_prefix("* CAPABILITY ") else {
                continue;
            };
            capabilities.extend(rest.split_whitespace().map(str::to_owned));
        }
        if capabilities.is_empty() {
            return Err(protocol("CAPABILITY reply is missing"));
        }
        self.capabilities = capabilities;
        Ok(())
    }

    fn has_capability(&self, wanted: &str) -> bool {
        self.capabilities
            .iter()
            .any(|name| name.eq_ignore_ascii_case(wanted))
    }

    fn next_tag(&mut self) -> String {
        let tag = format!("W{}", self.next_tag);
        self.next_tag = self.next_tag.wrapping_add(1);
        tag
    }

    fn begin(&mut self, command: &str) -> Result<String, ImapError> {
        let tag = self.next_tag();
        self.write_raw(format!("{tag} {command}\r\n").as_bytes())?;
        Ok(tag)
    }

    fn finish(&mut self, tag: &str, mut untagged: Vec<Untagged>) -> Result<Response, ImapError> {
        loop {
            match self.read_event()? {
                Event::Untagged { line, literals } => {
                    collect_untagged(&mut untagged, line, literals);
                }
                Event::Continuation(_) => return Err(protocol("unexpected continuation")),
                Event::Tagged { tag: found, status, text } => {
                    if found != tag {
                        return Err(protocol(format!("unexpected response tag {found}")));
                    }
                    return match status {
                        Status::Ok => Ok(Response { untagged, text }),
                        Status::No | Status::Bad => Err(ImapError::Rejected { status, text }),
                    };
                }
            }
        }
    }

    fn read_event(&mut self) -> Result<Event, ImapError> {
        reader::read_event(&mut self.reader)
    }

    fn write_raw(&mut self, bytes: &[u8]) -> Result<(), ImapError> {
        self.reader.get_mut().write_all(bytes)?;
        self.reader.get_mut().flush()?;
        Ok(())
    }
}

fn collect_untagged(untagged: &mut Vec<Untagged>, line: String, literals: Vec<Vec<u8>>) {
    untagged.push(Untagged::Line(line));
    for literal in literals {
        untagged.push(Untagged::Literal(literal));
    }
}

/// Экранирует строку в IMAP quoted string и отвергает управляющие символы.
pub(super) fn quote(value: &str) -> Result<String, ImapError> {
    if value
        .chars()
        .any(|character| matches!(character, '\r' | '\n' | '\0'))
    {
        return Err(protocol("IMAP string contains a control character"));
    }
    let mut output = String::with_capacity(value.len() + 2);
    output.push('"');
    for character in value.chars() {
        match character {
            '\\' | '"' => {
                output.push('\\');
                output.push(character);
            }
            _ => output.push(character),
        }
    }
    output.push('"');
    Ok(output)
}

/// Ошибка протокола IMAP с текстовым пояснением.
pub(super) fn protocol(reason: impl Into<String>) -> ImapError {
    ImapError::Protocol(reason.into())
}
```

- [ ] **Step 4: Run the tests and the gate**

Run: `cargo test --locked -p litterkeep-webmail --lib` - Expected: PASS, 18 tests (10 from T1-T3 and 8 new).
Run: `cargo fmt --all`, `cargo fmt --all -- --check`, `cargo clippy --locked -p litterkeep-webmail --all-targets -- -D warnings`.

- [ ] **Step 5: Commit**

```powershell
git add webmail
git commit -m "feat: add webmail imap connection and login"
```
