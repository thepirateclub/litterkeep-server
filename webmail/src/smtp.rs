//! Клиент отправки SMTP: EHLO, STARTTLS, AUTH PLAIN, MAIL, RCPT, DATA.
use crate::config::{Endpoint, Timeouts, TlsMode};
use crate::net::{Stream, TlsConfig};
use litterkeep_server::sasl::encode_plain;
use std::io::{self, BufRead, BufReader, Write};
/// Ошибка SMTP-клиента.
#[derive(Debug)]
pub enum SmtpError {
    Io(io::Error),
    Rejected { code: u16, text: String },
    Protocol(String),
}
impl From<io::Error> for SmtpError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}
/// Одно SMTP-соединение веб-почты.
pub struct SmtpClient {
    reader: BufReader<Stream>,
}
impl SmtpClient {
    /// Подключается и проходит greeting, EHLO и STARTTLS по режиму endpoint.
    pub fn connect(
        endpoint: &Endpoint,
        tls: &TlsConfig,
        timeouts: Timeouts,
        helo: &str,
    ) -> Result<Self, SmtpError> {
        let base = crate::net::connect(&endpoint.address, timeouts)?;
        let (stream, starttls) = match endpoint.tls {
            TlsMode::Implicit => (crate::net::implicit(base, tls)?, None),
            TlsMode::StartTls => (Stream::Plain(base), Some(tls)),
        };
        Self::from_stream(BufReader::new(stream), starttls, helo)
    }
    /// Проходит greeting и EHLO поверх готового потока, затем STARTTLS при заданном tls.
    pub fn from_stream(
        reader: BufReader<Stream>,
        starttls: Option<&TlsConfig>,
        helo: &str,
    ) -> Result<Self, SmtpError> {
        let helo = safe_argument(helo)?.to_owned();
        let mut client = Self { reader };
        client.expect(220)?;
        let capabilities = client.ehlo(&helo)?;
        if let Some(tls) = starttls {
            if !capabilities
                .iter()
                .any(|line| line.trim().eq_ignore_ascii_case("STARTTLS"))
            {
                return Err(SmtpError::Protocol(
                    "server does not offer STARTTLS".to_owned(),
                ));
            }
            client.write_line("STARTTLS")?;
            client.expect(220)?;
            let Stream::Plain(tcp) = client.reader.into_inner() else {
                return Err(SmtpError::Protocol(
                    "STARTTLS on a secure stream".to_owned(),
                ));
            };
            client.reader = BufReader::new(crate::net::upgrade(tcp, tls)?);
            client.ehlo(&helo)?;
        }
        Ok(client)
    }
    /// Аутентифицирует сессию механизмом SASL PLAIN.
    pub fn authenticate(&mut self, account: &str, password: &[u8]) -> Result<(), SmtpError> {
        self.write_line(&format!("AUTH PLAIN {}", encode_plain(account, password)))?;
        self.expect(235)?;
        Ok(())
    }
    /// Передаёт письмо: MAIL FROM с SIZE, RCPT TO для каждого получателя и DATA.
    pub fn send(
        &mut self,
        sender: &str,
        recipients: &[String],
        message: &[u8],
    ) -> Result<(), SmtpError> {
        let sender = safe_argument(sender)?;
        if recipients.is_empty() {
            return Err(SmtpError::Protocol("no recipients".to_owned()));
        }
        self.write_line(&format!(
            "MAIL FROM:<{sender}> SIZE={}",
            transmitted_size(message)
        ))?;
        self.expect(250)?;
        for recipient in recipients {
            self.write_line(&format!("RCPT TO:<{}>", safe_argument(recipient)?))?;
            self.expect(250)?;
        }
        self.write_line("DATA")?;
        self.expect(354)?;
        self.write_data(message)?;
        self.expect(250)?;
        Ok(())
    }
    /// Завершает сессию командой QUIT.
    pub fn quit(&mut self) -> Result<(), SmtpError> {
        self.write_line("QUIT")?;
        self.expect(221)?;
        Ok(())
    }
    fn ehlo(&mut self, helo: &str) -> Result<Vec<String>, SmtpError> {
        self.write_line(&format!("EHLO {helo}"))?;
        Ok(self.expect(250)?.into_iter().skip(1).collect())
    }
    fn write_line(&mut self, line: &str) -> Result<(), SmtpError> {
        let writer = self.reader.get_mut();
        writer.write_all(line.as_bytes())?;
        writer.write_all(b"\r\n")?;
        writer.flush()?;
        Ok(())
    }
    /// Строка с точкой в начале получает вторую точку; тело завершает отдельная точка.
    fn write_data(&mut self, message: &[u8]) -> Result<(), SmtpError> {
        let mut wire = Vec::with_capacity(message.len() + 16);
        for line in message.split_inclusive(|byte| *byte == b'\n') {
            let content = line.strip_suffix(b"\n").unwrap_or(line);
            let content = content.strip_suffix(b"\r").unwrap_or(content);
            if content.first() == Some(&b'.') {
                wire.push(b'.');
            }
            wire.extend_from_slice(content);
            wire.extend_from_slice(b"\r\n");
        }
        wire.extend_from_slice(b".\r\n");
        let writer = self.reader.get_mut();
        writer.write_all(&wire)?;
        writer.flush()?;
        Ok(())
    }
    fn read_reply(&mut self) -> Result<(u16, Vec<String>), SmtpError> {
        let mut lines = Vec::new();
        loop {
            let mut buffer = Vec::new();
            if self.reader.read_until(b'\n', &mut buffer)? == 0 {
                return Err(SmtpError::Protocol("connection closed".to_owned()));
            }
            let text = std::str::from_utf8(&buffer)
                .map_err(|_| SmtpError::Protocol("bad SMTP reply".to_owned()))?;
            let line = text
                .strip_suffix("\r\n")
                .ok_or_else(|| SmtpError::Protocol("bad SMTP reply".to_owned()))?;
            let digits = line
                .get(..3)
                .filter(|prefix| prefix.bytes().all(|byte| byte.is_ascii_digit()));
            let Some(code) = digits.and_then(|prefix| prefix.parse::<u16>().ok()) else {
                return Err(SmtpError::Protocol(format!("malformed SMTP reply: {line}")));
            };
            lines.push(line.get(4..).unwrap_or_default().to_owned());
            match line.as_bytes().get(3) {
                Some(b'-') => {}
                Some(b' ') | None => return Ok((code, lines)),
                Some(_) => {
                    return Err(SmtpError::Protocol(format!("malformed SMTP reply: {line}")));
                }
            }
        }
    }
    fn expect(&mut self, expected: u16) -> Result<Vec<String>, SmtpError> {
        let (code, lines) = self.read_reply()?;
        if (400..=599).contains(&code) {
            return Err(SmtpError::Rejected {
                code,
                text: lines.join("\n"),
            });
        }
        match code == expected {
            true => Ok(lines),
            false => Err(SmtpError::Protocol(format!("unexpected SMTP reply {code}"))),
        }
    }
}
/// Размер, объявляемый в SIZE: длина письма плюс обязательный CRLF в конце
/// передачи; терминатор и удвоенные точки не учитываются (src/outbound_data.rs).
fn transmitted_size(message: &[u8]) -> usize {
    match message.ends_with(b"\r\n") {
        true => message.len(),
        false => message.len().saturating_add(2),
    }
}
fn safe_argument(value: &str) -> Result<&str, SmtpError> {
    let valid = !value.is_empty()
        && value
            .bytes()
            .all(|byte| (0x21..=0x7e).contains(&byte) && !matches!(byte, b'<' | b'>'));
    match valid {
        true => Ok(value),
        false => Err(SmtpError::Protocol(format!(
            "invalid SMTP argument: {value}"
        ))),
    }
}
#[cfg(test)]
#[path = "smtp_tests.rs"]
mod smtp_tests;
