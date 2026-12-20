//! IMAP-клиент: соединение, вход, выполнение команд и разбор ответов.

use crate::config::{Endpoint, Timeouts, TlsMode};
use crate::net::{self, Stream, TlsConfig};
use std::collections::{BTreeSet, VecDeque};
use std::fmt;
use std::io::{self, BufReader, Write};

pub mod fetch;
pub mod item;
pub mod mailbox;
pub mod message;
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
                Event::Continuation(text) => {
                    return Err(protocol(format!("unexpected continuation: {text}")));
                }
                Event::Tagged {
                    tag: found,
                    status,
                    text,
                } => {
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

/// Строка untagged-ответа и очередь её литералов.
type ResponseLine = (String, VecDeque<Vec<u8>>);

/// Пары «строка и её литералы» из untagged-списка ответа.
fn response_lines(response: &Response) -> Result<Vec<ResponseLine>, ImapError> {
    let mut lines = Vec::new();
    let mut index = 0;
    while let Some(Untagged::Line(line)) = response.untagged.get(index) {
        let expected = line.matches('\0').count();
        index += 1;
        let mut literals = VecDeque::with_capacity(expected);
        while literals.len() < expected {
            let Some(Untagged::Literal(bytes)) = response.untagged.get(index) else {
                return Err(protocol("IMAP literal count mismatch"));
            };
            literals.push_back(bytes.clone());
            index += 1;
        }
        lines.push((line.clone(), literals));
    }
    if response.untagged.get(index).is_some() {
        return Err(protocol("IMAP literal without a line"));
    }
    Ok(lines)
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
