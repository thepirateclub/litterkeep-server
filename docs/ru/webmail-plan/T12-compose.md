# Задача T12: Сборка исходящего письма

Часть плана реализации веб-почты. Сначала прочитайте [README.md](README.md): в нём изложены глобальные ограничения, общий контракт, формы JSON и факты о сервере.

**Файлы:**
- Создать: `webmail/src/compose.rs`, `webmail/src/compose_tests.rs`
- Изменить: `webmail/src/lib.rs`, `src/mime.rs`, `src/mime/quoted_printable_encode.rs`, `src/sasl.rs`
**Интерфейсы:**
- Использует: `litterkeep_server::mail_date::MailDate`, `litterkeep_server::mime::tree::parse` в тестах и энкодеры, публикуемые этой задачей: `litterkeep_server::mime::quoted_printable_encode::encode`, `litterkeep_server::sasl::encode_base64`.
- Предоставляет: `compose::{OutgoingAttachment, Outgoing, ComposeError, build, build_draft}` как в общем контракте. `build` отклоняет пустой список получателей; `build_draft` - та же сборка без этой проверки, потому что черновик сохраняется до того, как получатели набраны.

`text` уходит как `text/plain; charset=utf-8` с `quoted-printable`; с вложениями сообщение становится `multipart/mixed`, часть с текстом идёт первой, а каждое вложение кодируется в base64 с `Content-Disposition: attachment`. Заголовок `Bcc` не пишется: адреса `bcc` доходят до `RCPT TO` только в T18. В корневом пакете уже есть проверенные энкодеры `mime::quoted_printable_encode::encode` и `sasl::encode_base64`, оба `pub(crate)`; эта задача публикует их вместо копирования. В корневом пакете нет энкодера RFC 2047 (`mime::encoded_word` только декодирует), поэтому `compose.rs` несёт минимальный B-энкодер со словами до 75 символов и RFC 2231 `filename*` для не-ASCII имён файлов. `mail_date::MailDate::encode` даёт IMAP INTERNALDATE, а не RFC 5322, поэтому `Date` форматируется из `MailDate::now().unix_seconds()`.
- [ ] **Шаг 1: Написать падающие тесты**
Создайте `webmail/src/compose_tests.rs`:
```
use super::*;
use litterkeep_server::mime::disposition::DispositionKind;
use litterkeep_server::mime::encoded_word;
use litterkeep_server::mime::parameters::MediaType;
use litterkeep_server::mime::tree;
fn outgoing() -> Outgoing {
    Outgoing {
        from: "alice@litterkeep.test".to_owned(), to: vec!["bob@litterkeep.test".to_owned()], cc: Vec::new(),
        bcc: vec!["hidden@litterkeep.test".to_owned()], subject: "Hello Bob".to_owned(), text: "Hi!\nBye".to_owned(),
        in_reply_to: Some("<one@litterkeep.test>".to_owned()), references: vec!["<zero@litterkeep.test>".to_owned()],
        attachments: Vec::new(),
    }
}
#[test]
fn plain_message_has_headers_and_quoted_printable_body() {
    let raw = build(&outgoing(), "seed").expect("build");
    let text = String::from_utf8(raw.clone()).expect("ascii");
    assert!(text.starts_with("From: alice@litterkeep.test\r\nTo: bob@litterkeep.test\r\nSubject: Hello Bob\r\nDate: "));
    assert!(text.contains("\r\nIn-Reply-To: <one@litterkeep.test>\r\nReferences: <zero@litterkeep.test>\r\nMIME-Version: 1.0\r\n"));
    assert!(text.contains("Content-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\nHi!\r\nBye"));
    assert!(!text.contains("hidden@litterkeep.test") && !text.contains("Bcc:"));
    let entity = tree::parse(&raw).expect("mime");
    assert_eq!(entity.media_type, MediaType::TextPlain);
    assert_eq!(entity.decoded_body(&raw).expect("body"), b"Hi!\r\nBye");
}
#[test]
fn cyrillic_subject_uses_rfc2047_and_body_stays_seven_bit() {
    let mut message = outgoing();
    message.subject = "Привет, Боб!".to_owned();
    message.text = "Здравствуй!\nЭто тест.".to_owned();
    let raw = build(&message, "seed").expect("build");
    assert!(raw.is_ascii());
    let entity = tree::parse(&raw).expect("mime");
    let subject = entity.headers.iter().find(|field| field.name == "subject").expect("subject");
    let encoded = std::str::from_utf8(&subject.value).expect("ascii");
    assert!(encoded.starts_with("=?UTF-8?B?"));
    assert_eq!(encoded_word::decode_header(encoded).expect("decode"), "Привет, Боб!");
    assert_eq!(entity.decoded_body(&raw).expect("body"), "Здравствуй!\r\nЭто тест.".as_bytes());
}
#[test]
fn attachments_become_base64_parts() {
    let mut message = outgoing();
    message.text = "see attached".to_owned();
    message.cc = vec!["carol@litterkeep.test".to_owned()];
    message.attachments = vec![
        OutgoingAttachment { filename: "отчёт.pdf".to_owned(), media_type: "application/pdf".to_owned(), bytes: b"%PDF-1.4\n".to_vec() },
        OutgoingAttachment { filename: "a.txt".to_owned(), media_type: "text/plain".to_owned(), bytes: vec![b'x'; 90] },
    ];
    let raw = build(&message, "seed-1").expect("build");
    let text = String::from_utf8(raw.clone()).expect("ascii");
    assert!(text.contains("Cc: carol@litterkeep.test\r\n"));
    assert!(text.contains("Content-Type: multipart/mixed; boundary=\"----litterkeep-seed-1\"\r\n"));
    assert!(text.contains("Content-Disposition: attachment; filename*=UTF-8''%D0%BE%D1%82%D1%87%D1%91%D1%82.pdf\r\n"));
    assert!(text.contains("Content-Disposition: attachment; filename=\"a.txt\"\r\n"));
    let encoded = encode_base64(&[b'x'; 90]);
    assert!(text.contains(&format!("{}\r\n{}\r\n", &encoded[..76], &encoded[76..])));
    let entity = tree::parse(&raw).expect("mime");
    assert_eq!(entity.media_type, MediaType::MultipartMixed);
    assert_eq!(entity.children.len(), 3);
    let pdf = entity.children.get(1).expect("pdf");
    let disposition = pdf.disposition.as_ref().expect("disposition");
    assert_eq!(disposition.kind, DispositionKind::Attachment);
    assert_eq!(disposition.parameters.get("filename").map(String::as_str), Some("отчёт.pdf"));
    assert_eq!(pdf.decoded_body(&raw).expect("pdf bytes"), b"%PDF-1.4\n");
    assert_eq!(entity.children.first().and_then(|part| part.decoded_body(&raw).ok()), Some(b"see attached".to_vec()));
    assert_eq!(entity.children.get(2).and_then(|part| part.decoded_body(&raw).ok()), Some(vec![b'x'; 90]));
}
#[test]
fn header_injection_and_missing_recipients_are_rejected() {
    let mut injected = outgoing();
    injected.subject = "hi\r\nBcc: evil@litterkeep.test".to_owned();
    assert_eq!(build(&injected, "seed"), Err(ComposeError::InvalidHeader("Subject")));
    let mut empty = outgoing();
    empty.to.clear();
    empty.bcc.clear();
    assert_eq!(build(&empty, "seed"), Err(ComposeError::NoRecipients));
    let draft = String::from_utf8(build_draft(&empty, "seed").expect("draft")).expect("ascii");
    assert!(draft.starts_with("From: alice@litterkeep.test\r\nSubject: Hello Bob\r\n"));
    let mut bad_type = outgoing();
    bad_type.attachments = vec![OutgoingAttachment { filename: "a.txt".to_owned(), media_type: "text/plain\r\nX".to_owned(), bytes: Vec::new() }];
    assert_eq!(build(&bad_type, "seed"), Err(ComposeError::InvalidHeader("Content-Type")));
}
#[test]
fn rfc5322_date_formats_known_epochs() {
    assert_eq!(rfc5322_date(0), "Thu, 1 Jan 1970 00:00:00 +0000");
    assert_eq!(rfc5322_date(1_797_760_800), "Sun, 20 Dec 2026 10:00:00 +0000");
}
```
- [ ] **Шаг 2: Запустить тесты и убедиться, что они падают**
Добавьте `pub mod compose;` в `webmail/src/lib.rs` и создайте `webmail/src/compose.rs` только с объявлением тестового модуля:
```
#[cfg(test)]
#[path = "compose_tests.rs"]
mod compose_tests;
```
Запуск: `cargo test --locked -p litterkeep-webmail --lib compose` - Ожидается: FAIL, неразрешённые имена `build`, `Outgoing`, `OutgoingAttachment`, `ComposeError`, `encode_base64`.
- [ ] **Шаг 3: Опубликовать общие энкодеры и написать реализацию**
В `src/mime.rs` замените `pub(crate) mod quoted_printable_encode;` на `pub mod quoted_printable_encode;`. В `src/mime/quoted_printable_encode.rs` замените `pub(crate) fn encode(input: &[u8]) -> Vec<u8>` на `pub fn encode(input: &[u8]) -> Vec<u8>`. В `src/sasl.rs` замените `pub(crate) fn encode_base64(input: &[u8]) -> String` на `pub fn encode_base64(input: &[u8]) -> String`. Затем замените `webmail/src/compose.rs`:
```
//! Сборка исходящего письма: заголовки, quoted-printable текст и вложения.
use litterkeep_server::mail_date::MailDate;
use litterkeep_server::mime::quoted_printable_encode::encode as encode_quoted_printable;
use litterkeep_server::sasl::encode_base64;
/// Вложение исходящего письма.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OutgoingAttachment { pub filename: String, pub media_type: String, pub bytes: Vec<u8> }
/// Письмо, которое пользователь отправляет через веб-почту.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Outgoing {
    pub from: String, pub to: Vec<String>, pub cc: Vec<String>, pub bcc: Vec<String>,
    pub subject: String, pub text: String, pub in_reply_to: Option<String>,
    pub references: Vec<String>, pub attachments: Vec<OutgoingAttachment>,
}
/// Ошибка сборки письма.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ComposeError { NoRecipients, InvalidHeader(&'static str) }
/// Собирает письмо RFC 5322: text/plain в quoted-printable, вложения в multipart/mixed.
pub fn build(outgoing: &Outgoing, boundary_seed: &str) -> Result<Vec<u8>, ComposeError> {
    if outgoing.to.len() + outgoing.cc.len() + outgoing.bcc.len() == 0 { return Err(ComposeError::NoRecipients); }
    build_draft(outgoing, boundary_seed)
}
/// Собирает черновик: получатели не обязательны, остальные заголовки проверяются.
pub fn build_draft(outgoing: &Outgoing, boundary_seed: &str) -> Result<Vec<u8>, ComposeError> {
    validate(outgoing)?;
    let mut message = Vec::new();
    header(&mut message, "From", &encode_header(&outgoing.from));
    if !outgoing.to.is_empty() { header(&mut message, "To", &encode_header(&outgoing.to.join(", "))); }
    if !outgoing.cc.is_empty() { header(&mut message, "Cc", &encode_header(&outgoing.cc.join(", "))); }
    header(&mut message, "Subject", &encode_header(&outgoing.subject));
    header(&mut message, "Date", &rfc5322_date(MailDate::now().unix_seconds()));
    if let Some(value) = &outgoing.in_reply_to { header(&mut message, "In-Reply-To", &encode_header(value)); }
    if !outgoing.references.is_empty() { header(&mut message, "References", &encode_header(&outgoing.references.join(" "))); }
    header(&mut message, "MIME-Version", "1.0");
    let text = encode_quoted_printable(&normalize_crlf(&outgoing.text));
    if outgoing.attachments.is_empty() {
        header(&mut message, "Content-Type", "text/plain; charset=utf-8");
        header(&mut message, "Content-Transfer-Encoding", "quoted-printable");
        message.extend_from_slice(b"\r\n");
        message.extend_from_slice(&text);
        return Ok(message);
    }
    let boundary = boundary(boundary_seed);
    header(&mut message, "Content-Type", &format!("multipart/mixed; boundary=\"{boundary}\""));
    message.extend_from_slice(b"\r\n");
    message.extend_from_slice(format!("--{boundary}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n").as_bytes());
    message.extend_from_slice(&text);
    message.extend_from_slice(b"\r\n");
    for attachment in &outgoing.attachments {
        let part = format!("--{boundary}\r\nContent-Type: {}\r\nContent-Transfer-Encoding: base64\r\nContent-Disposition: attachment; {}\r\n\r\n", attachment.media_type, filename_parameter(&attachment.filename));
        message.extend_from_slice(part.as_bytes());
        message.extend_from_slice(&base64_lines(&attachment.bytes));
    }
    message.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    Ok(message)
}
fn validate(outgoing: &Outgoing) -> Result<(), ComposeError> {
    if outgoing.from.is_empty() { return Err(ComposeError::InvalidHeader("From")); }
    reject_control("From", &outgoing.from)?;
    for value in outgoing.to.iter().chain(&outgoing.cc).chain(&outgoing.bcc) {
        if value.is_empty() { return Err(ComposeError::InvalidHeader("recipient")); }
        reject_control("recipient", value)?;
    }
    reject_control("Subject", &outgoing.subject)?;
    if let Some(value) = &outgoing.in_reply_to { reject_control("In-Reply-To", value)?; }
    for value in &outgoing.references { reject_control("References", value)?; }
    for attachment in &outgoing.attachments {
        let (major, minor) = attachment.media_type.split_once('/').unwrap_or(("", ""));
        let valid_type = !major.is_empty() && !minor.is_empty() && !minor.contains('/')
            && attachment.media_type.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'.' | b'+' | b'_'));
        if !valid_type { return Err(ComposeError::InvalidHeader("Content-Type")); }
        if attachment.filename.is_empty() || attachment.filename.bytes().any(|byte| byte < 0x20 || byte == 0x7f) {
            return Err(ComposeError::InvalidHeader("filename"));
        }
    }
    Ok(())
}
fn reject_control(name: &'static str, value: &str) -> Result<(), ComposeError> {
    match value.bytes().any(|byte| byte < 0x20 || byte == 0x7f) {
        true => Err(ComposeError::InvalidHeader(name)),
        false => Ok(()),
    }
}
fn header(message: &mut Vec<u8>, name: &str, value: &str) {
    message.extend_from_slice(name.as_bytes());
    message.extend_from_slice(b": ");
    message.extend_from_slice(value.as_bytes());
    message.extend_from_slice(b"\r\n");
}
/// Кодирует не-ASCII значение в RFC 2047 encoded-words не длиннее 75 символов.
fn encode_header(value: &str) -> String {
    if value.bytes().all(|byte| (0x20..=0x7e).contains(&byte)) { return value.to_owned(); }
    let mut words = Vec::new();
    let mut chunk = String::new();
    for character in value.chars() {
        if chunk.len() + character.len_utf8() > 45 {
            words.push(encoded_word(&chunk));
            chunk.clear();
        }
        chunk.push(character);
    }
    if !chunk.is_empty() { words.push(encoded_word(&chunk)); }
    words.join("\r\n ")
}
fn encoded_word(chunk: &str) -> String { format!("=?UTF-8?B?{}?=", encode_base64(chunk.as_bytes())) }
fn rfc5322_date(seconds: i64) -> String {
    const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let days = seconds.div_euclid(86_400);
    let time = seconds.rem_euclid(86_400);
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * mp + 2) / 5 + 1;
    let month = match mp < 10 { true => mp + 3, false => mp - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    let weekday = WEEKDAYS.get((days + 4).rem_euclid(7) as usize).copied().unwrap_or("Thu");
    let month_name = MONTHS.get((month - 1) as usize).copied().unwrap_or("Jan");
    format!("{weekday}, {day} {month_name} {year} {:02}:{:02}:{:02} +0000", time / 3_600, time % 3_600 / 60, time % 60)
}
fn normalize_crlf(text: &str) -> Vec<u8> {
    let mut output = Vec::with_capacity(text.len());
    let mut bytes = text.bytes().peekable();
    while let Some(byte) = bytes.next() {
        match byte {
            b'\r' => {
                if bytes.peek() == Some(&b'\n') { let _ = bytes.next(); }
                output.extend_from_slice(b"\r\n");
            }
            b'\n' => output.extend_from_slice(b"\r\n"),
            other => output.push(other),
        }
    }
    output
}
fn boundary(seed: &str) -> String {
    let cleaned: String = seed.chars().filter(|character| character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.')).take(48).collect();
    match cleaned.is_empty() { true => "----litterkeep-boundary".to_owned(), false => format!("----litterkeep-{cleaned}") }
}
fn filename_parameter(filename: &str) -> String {
    let quoted_safe = filename.bytes().all(|byte| (0x20..=0x7e).contains(&byte) && byte != b'"' && byte != b'\\');
    if quoted_safe { return format!("filename=\"{filename}\""); }
    let mut encoded = String::from("filename*=UTF-8''");
    for byte in filename.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'!' | b'#' | b'$' | b'&' | b'+' | b'-' | b'.' | b'^' | b'_' | b'`' | b'|' | b'~' => encoded.push(char::from(byte)),
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}
fn base64_lines(bytes: &[u8]) -> String {
    let encoded = encode_base64(bytes);
    let mut output = String::new();
    let mut line = 0_usize;
    for character in encoded.chars() {
        if line == 76 { output.push_str("\r\n"); line = 0; }
        output.push(character);
        line += 1;
    }
    output.push_str("\r\n");
    output
}
#[cfg(test)]
#[path = "compose_tests.rs"]
mod compose_tests;
```
- [ ] **Шаг 4: Запустить тесты и проверки**
Запуск: `cargo test --locked -p litterkeep-webmail --lib compose` - Ожидается: PASS, 5 тестов.
Запуск: `cargo fmt --all`, `cargo fmt --all -- --check`, `cargo clippy --locked -p litterkeep-webmail --all-targets -- -D warnings`, `cargo test --locked -p litterkeep-webmail --lib` - Ожидается: PASS, прежний итог плюс 5 тестов этого модуля.
Запуск для корневого пакета, так как изменены `src/mime.rs`, `src/mime/quoted_printable_encode.rs` и `src/sasl.rs`: `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked --lib` - Ожидается: PASS.
- [ ] **Шаг 5: Коммит**
```powershell
git add webmail/src/lib.rs webmail/src/compose.rs webmail/src/compose_tests.rs src/mime.rs src/mime/quoted_printable_encode.rs src/sasl.rs
git commit -m "feat: add webmail outgoing message builder"
```
