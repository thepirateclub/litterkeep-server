# Task T9: SMTP submission client

Part of the webmail implementation plan. Read [README.md](README.md) first: it holds the global constraints, the shared contract, the JSON shapes and the server facts.

**Files:**
- Create: `webmail/src/smtp.rs`, `webmail/src/smtp_tests.rs`
- Modify: `webmail/src/lib.rs`
**Interfaces:**
- Consumes: `config::{Endpoint, Timeouts, TlsMode}`, `net::{Stream, TlsConfig, connect, implicit, upgrade}` (T2, T3), `litterkeep_server::sasl::encode_plain`.
- Produces: `smtp::{SmtpError, SmtpClient, connect, authenticate, send, quit}` as in the shared contract, plus the extension `SmtpClient::from_stream(reader: BufReader<Stream>, starttls: Option<&TlsConfig>, helo: &str) -> Result<SmtpClient, SmtpError>` that `connect` calls and tests drive without a network.

The existing `litterkeep_server::outbound_tls::Connection` is not reused: it is the implicit-TLS transport of the server outbound queue, its timeouts come from `outbound::SmtpTimeouts::from_environment()`, `deliver` takes one recipient, and replies are mapped to `DeliveryOutcome` with DSN diagnostics. Webmail needs STARTTLS on port 25 of the stand, implicit TLS on 465, several recipients in one transaction and its own `SmtpError`. Shared primitives are `webmail::net` and `sasl::encode_plain`.
- [ ] **Step 1: Write the failing tests**
Create `webmail/src/smtp_tests.rs`:
```
use super::*;
use std::net::{TcpListener, TcpStream};
use std::thread;
/// Отвечает на каждую принятую строку очередным ответом; тело DATA копит до точки.
fn peer(greeting: &'static str, replies: Vec<&'static str>) -> (String, thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address").to_string();
    let handle = thread::spawn(move || {
        let (socket, _) = listener.accept().expect("accept");
        let mut reader = BufReader::new(socket.try_clone().expect("clone"));
        let mut writer = socket;
        let (mut data, mut replies, mut received, mut text) = (false, replies.into_iter(), Vec::new(), String::new());
        writer.write_all(greeting.as_bytes()).and_then(|()| writer.flush()).expect("greeting");
        while reader.read_line(&mut text).expect("read") > 0 {
            let line = text.trim_end_matches(['\r', '\n']).to_owned();
            text.clear();
            let body_line = data && line != ".";
            data = line == "DATA" || (data && line != ".");
            received.push(line);
            if body_line { continue; }
            let Some(reply) = replies.next() else { break };
            writer.write_all(reply.as_bytes()).and_then(|()| writer.flush()).expect("reply");
        }
        received
    });
    (address, handle)
}
fn client(address: &str) -> SmtpClient {
    let tcp = TcpStream::connect(address).expect("tcp");
    SmtpClient::from_stream(BufReader::new(Stream::Plain(tcp)), None, "webmail.test").expect("client")
}
#[test]
fn sends_ehlo_auth_mail_rcpt_data_and_quit_with_dot_stuffing() {
    let (address, handle) = peer("220 litterkeep.test ESMTP\r\n", vec![
        "250-litterkeep.test\r\n250-SIZE 26214400\r\n250 AUTH PLAIN\r\n", "235 2.7.0 authentication successful\r\n",
        "250 2.1.0 ok\r\n", "250 2.1.5 recipient accepted\r\n",
        "250 2.1.5 recipient accepted\r\n", "354 end with <CRLF>.<CRLF>\r\n",
        "250 2.0.0 ok\r\n", "221 2.0.0 bye\r\n",
    ]);
    let mut smtp = client(&address);
    smtp.authenticate("alice", b"secret").expect("auth");
    let recipients = ["bob@litterkeep.test".to_owned(), "carol@litterkeep.test".to_owned()];
    let message = b".lead\r\n..dots\r\nend\r\n";
    smtp.send("alice@litterkeep.test", &recipients, message).expect("send");
    smtp.quit().expect("quit");
    drop(smtp);
    let received = handle.join().expect("thread");
    assert_eq!(received[0], "EHLO webmail.test");
    assert_eq!(received[1], format!("AUTH PLAIN {}", encode_plain("alice", b"secret")));
    assert_eq!(received[2], format!("MAIL FROM:<alice@litterkeep.test> SIZE={}", message.len()));
    assert_eq!(received[3..6], ["RCPT TO:<bob@litterkeep.test>", "RCPT TO:<carol@litterkeep.test>", "DATA"]);
    assert_eq!(received[6..], ["..lead", "...dots", "end", ".", "QUIT"]);
}
#[test]
fn rejected_recipient_returns_server_code_and_text() {
    let (address, handle) = peer("220 litterkeep.test ESMTP\r\n", vec![
        "250-litterkeep.test\r\n250 AUTH PLAIN\r\n", "250 2.1.0 ok\r\n", "550 5.1.1 unknown local recipient\r\n",
    ]);
    let mut smtp = client(&address);
    let error = smtp.send("alice@litterkeep.test", &["nobody@litterkeep.test".to_owned()], b"Subject: x\r\n\r\nx");
    match error.expect_err("rejected") {
        SmtpError::Rejected { code, text } => {
            assert_eq!(code, 550);
            assert_eq!(text, "5.1.1 unknown local recipient");
        }
        other => panic!("unexpected error: {other:?}"),
    }
    drop(smtp);
    let received = handle.join().expect("thread");
    assert_eq!(received.last().map(String::as_str), Some("RCPT TO:<nobody@litterkeep.test>"));
}
#[test]
fn starttls_without_advertisement_is_a_protocol_error() {
    let (address, handle) = peer("220 litterkeep.test ESMTP\r\n", vec!["250-litterkeep.test\r\n250 AUTH PLAIN\r\n"]);
    let tcp = TcpStream::connect(&address).expect("tcp");
    let tls = TlsConfig { ca_der: vec![vec![0; 8]], server_name: "mail.test".to_owned() };
    let error = match SmtpClient::from_stream(BufReader::new(Stream::Plain(tcp)), Some(&tls), "webmail.test") {
        Ok(_) => panic!("STARTTLS must fail"),
        Err(error) => error,
    };
    assert!(matches!(&error, SmtpError::Protocol(message) if message.contains("STARTTLS")), "{error:?}");
    assert_eq!(handle.join().expect("thread"), ["EHLO webmail.test"]);
}
```
- [ ] **Step 2: Run the tests to verify they fail**
Add `pub mod smtp;` to `webmail/src/lib.rs` and create `webmail/src/smtp.rs` with only the test module declaration:
```
#[cfg(test)]
#[path = "smtp_tests.rs"]
mod smtp_tests;
```
Run: `cargo test --locked -p litterkeep-webmail --lib smtp` - Expected: FAIL, unresolved names `SmtpClient`, `SmtpError`, `Endpoint`, `Stream`, `TlsConfig`.
- [ ] **Step 3: Write the implementation**
Replace `webmail/src/smtp.rs`:
```
//! Клиент отправки SMTP: EHLO, STARTTLS, AUTH PLAIN, MAIL, RCPT, DATA.
use crate::config::{Endpoint, Timeouts, TlsMode};
use crate::net::{Stream, TlsConfig};
use litterkeep_server::sasl::encode_plain;
use std::io::{self, BufRead, BufReader, Write};
/// Ошибка SMTP-клиента.
#[derive(Debug)]
pub enum SmtpError { Io(io::Error), Rejected { code: u16, text: String }, Protocol(String) }
impl From<io::Error> for SmtpError { fn from(error: io::Error) -> Self { Self::Io(error) } }
/// Одно SMTP-соединение веб-почты.
pub struct SmtpClient { reader: BufReader<Stream> }
impl SmtpClient {
    /// Подключается и проходит greeting, EHLO и STARTTLS по режиму endpoint.
    pub fn connect(endpoint: &Endpoint, tls: &TlsConfig, timeouts: Timeouts, helo: &str) -> Result<Self, SmtpError> {
        let base = crate::net::connect(&endpoint.address, timeouts)?;
        let (stream, starttls) = match endpoint.tls {
            TlsMode::Implicit => (crate::net::implicit(base, tls)?, None),
            TlsMode::StartTls => (Stream::Plain(base), Some(tls)),
        };
        Self::from_stream(BufReader::new(stream), starttls, helo)
    }
    /// Проходит greeting и EHLO поверх готового потока, затем STARTTLS при заданном tls.
    pub fn from_stream(reader: BufReader<Stream>, starttls: Option<&TlsConfig>, helo: &str) -> Result<Self, SmtpError> {
        let helo = safe_argument(helo)?.to_owned();
        let mut client = Self { reader };
        client.expect(220)?;
        let capabilities = client.ehlo(&helo)?;
        if let Some(tls) = starttls {
            if !capabilities.iter().any(|line| line.trim().eq_ignore_ascii_case("STARTTLS")) {
                return Err(SmtpError::Protocol("server does not offer STARTTLS".to_owned()));
            }
            client.write_line("STARTTLS")?;
            client.expect(220)?;
            let Stream::Plain(tcp) = client.reader.into_inner() else {
                return Err(SmtpError::Protocol("STARTTLS on a secure stream".to_owned()));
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
    pub fn send(&mut self, sender: &str, recipients: &[String], message: &[u8]) -> Result<(), SmtpError> {
        let sender = safe_argument(sender)?;
        if recipients.is_empty() { return Err(SmtpError::Protocol("no recipients".to_owned())); }
        self.write_line(&format!("MAIL FROM:<{sender}> SIZE={}", message.len()))?;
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
    pub fn quit(&mut self) -> Result<(), SmtpError> { self.write_line("QUIT")?; self.expect(221)?; Ok(()) }
    fn ehlo(&mut self, helo: &str) -> Result<Vec<String>, SmtpError> {
        self.write_line(&format!("EHLO {helo}"))?;
        Ok(self.expect(250)?.into_iter().skip(1).collect())
    }
    fn write_line(&mut self, line: &str) -> Result<(), SmtpError> { let writer = self.reader.get_mut(); writer.write_all(line.as_bytes())?; writer.write_all(b"\r\n")?; writer.flush()?; Ok(()) }
    /// Строка с точкой в начале получает вторую точку; тело завершает отдельная точка.
    fn write_data(&mut self, message: &[u8]) -> Result<(), SmtpError> {
        let mut wire = Vec::with_capacity(message.len() + 16);
        for line in message.split_inclusive(|byte| *byte == b'\n') {
            let content = line.strip_suffix(b"\n").unwrap_or(line);
            let content = content.strip_suffix(b"\r").unwrap_or(content);
            if content.first() == Some(&b'.') { wire.push(b'.'); }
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
            let text = std::str::from_utf8(&buffer).map_err(|_| SmtpError::Protocol("bad SMTP reply".to_owned()))?;
            let line = text.strip_suffix("\r\n").ok_or_else(|| SmtpError::Protocol("bad SMTP reply".to_owned()))?;
            let digits = line.get(..3).filter(|prefix| prefix.bytes().all(|byte| byte.is_ascii_digit()));
            let Some(code) = digits.and_then(|prefix| prefix.parse::<u16>().ok()) else {
                return Err(SmtpError::Protocol(format!("malformed SMTP reply: {line}")));
            };
            lines.push(line.get(4..).unwrap_or_default().to_owned());
            match line.as_bytes().get(3) {
                Some(b'-') => {}
                Some(b' ') | None => return Ok((code, lines)),
                Some(_) => return Err(SmtpError::Protocol(format!("malformed SMTP reply: {line}"))),
            }
        }
    }
    fn expect(&mut self, expected: u16) -> Result<Vec<String>, SmtpError> {
        let (code, lines) = self.read_reply()?;
        if (400..=599).contains(&code) { return Err(SmtpError::Rejected { code, text: lines.join("\n") }); }
        match code == expected { true => Ok(lines), false => Err(SmtpError::Protocol(format!("unexpected SMTP reply {code}"))) }
    }
}
fn safe_argument(value: &str) -> Result<&str, SmtpError> {
    let valid = !value.is_empty() && value.bytes().all(|byte| (0x21..=0x7e).contains(&byte) && !matches!(byte, b'<' | b'>'));
    match valid { true => Ok(value), false => Err(SmtpError::Protocol(format!("invalid SMTP argument: {value}"))) }
}
#[cfg(test)]
#[path = "smtp_tests.rs"]
mod smtp_tests;
```
- [ ] **Step 4: Run the tests and the gate**
Run: `cargo test --locked -p litterkeep-webmail --lib smtp` - Expected: PASS, 3 tests.
Run: `cargo fmt --all`, `cargo fmt --all -- --check`, `cargo clippy --locked -p litterkeep-webmail --all-targets -- -D warnings`, `cargo test --locked -p litterkeep-webmail --lib` - Expected: PASS, the previous total plus the 3 tests of this module.
- [ ] **Step 5: Commit**
```powershell
git add webmail/src/lib.rs webmail/src/smtp.rs webmail/src/smtp_tests.rs
git commit -m "feat: add webmail smtp submission client"
```
