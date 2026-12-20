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
