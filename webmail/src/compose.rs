//! Сборка исходящего письма: заголовки, quoted-printable текст и вложения.
use litterkeep_server::mail_date::MailDate;
use litterkeep_server::mime::quoted_printable_encode::encode as encode_quoted_printable;
use litterkeep_server::sasl::encode_base64;
/// Вложение исходящего письма.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct OutgoingAttachment {
    pub filename: String,
    pub media_type: String,
    pub bytes: Vec<u8>,
}
/// Письмо, которое пользователь отправляет через веб-почту.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Outgoing {
    pub from: String,
    pub to: Vec<String>,
    pub cc: Vec<String>,
    pub bcc: Vec<String>,
    pub subject: String,
    pub text: String,
    pub in_reply_to: Option<String>,
    pub references: Vec<String>,
    pub attachments: Vec<OutgoingAttachment>,
}
/// Ошибка сборки письма.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ComposeError {
    NoRecipients,
    InvalidHeader(&'static str),
}
/// Собирает письмо RFC 5322: text/plain в quoted-printable, вложения в multipart/mixed.
pub fn build(outgoing: &Outgoing, boundary_seed: &str) -> Result<Vec<u8>, ComposeError> {
    if outgoing.to.len() + outgoing.cc.len() + outgoing.bcc.len() == 0 {
        return Err(ComposeError::NoRecipients);
    }
    build_draft(outgoing, boundary_seed)
}
/// Собирает черновик: получатели не обязательны, остальные заголовки проверяются.
pub fn build_draft(outgoing: &Outgoing, boundary_seed: &str) -> Result<Vec<u8>, ComposeError> {
    validate(outgoing)?;
    let mut message = Vec::new();
    header(
        &mut message,
        "From",
        &encode_header("From", &outgoing.from)?,
    );
    if !outgoing.to.is_empty() {
        header(
            &mut message,
            "To",
            &encode_header("To", &outgoing.to.join(", "))?,
        );
    }
    if !outgoing.cc.is_empty() {
        header(
            &mut message,
            "Cc",
            &encode_header("Cc", &outgoing.cc.join(", "))?,
        );
    }
    header(
        &mut message,
        "Subject",
        &encode_header("Subject", &outgoing.subject)?,
    );
    header(
        &mut message,
        "Date",
        &rfc5322_date(MailDate::now().unix_seconds()),
    );
    if let Some(value) = &outgoing.in_reply_to {
        header(
            &mut message,
            "In-Reply-To",
            &encode_header("In-Reply-To", value)?,
        );
    }
    if !outgoing.references.is_empty() {
        header(
            &mut message,
            "References",
            &encode_header("References", &outgoing.references.join(" "))?,
        );
    }
    header(&mut message, "MIME-Version", "1.0");
    let text = encode_quoted_printable(&normalize_crlf(&outgoing.text));
    if outgoing.attachments.is_empty() {
        header(&mut message, "Content-Type", "text/plain; charset=utf-8");
        header(
            &mut message,
            "Content-Transfer-Encoding",
            "quoted-printable",
        );
        message.extend_from_slice(b"\r\n");
        message.extend_from_slice(&text);
        return Ok(message);
    }
    let boundary = boundary(boundary_seed);
    header(
        &mut message,
        "Content-Type",
        &format!("multipart/mixed; boundary=\"{boundary}\""),
    );
    message.extend_from_slice(b"\r\n");
    message.extend_from_slice(
        format!(
            "--{boundary}\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n"
        )
        .as_bytes(),
    );
    message.extend_from_slice(&text);
    message.extend_from_slice(b"\r\n");
    for attachment in &outgoing.attachments {
        let part = format!(
            "--{boundary}\r\nContent-Type: {}\r\nContent-Transfer-Encoding: base64\r\nContent-Disposition: attachment; {}\r\n\r\n",
            attachment.media_type,
            filename_parameter(&attachment.filename)
        );
        message.extend_from_slice(part.as_bytes());
        message.extend_from_slice(base64_lines(&attachment.bytes).as_bytes());
    }
    message.extend_from_slice(format!("--{boundary}--\r\n").as_bytes());
    Ok(message)
}
fn validate(outgoing: &Outgoing) -> Result<(), ComposeError> {
    if outgoing.from.is_empty() {
        return Err(ComposeError::InvalidHeader("From"));
    }
    reject_control("From", &outgoing.from)?;
    for value in outgoing.to.iter().chain(&outgoing.cc).chain(&outgoing.bcc) {
        if value.is_empty() {
            return Err(ComposeError::InvalidHeader("recipient"));
        }
        reject_control("recipient", value)?;
    }
    reject_control("Subject", &outgoing.subject)?;
    if let Some(value) = &outgoing.in_reply_to {
        reject_control("In-Reply-To", value)?;
    }
    for value in &outgoing.references {
        reject_control("References", value)?;
    }
    for attachment in &outgoing.attachments {
        let (major, minor) = attachment.media_type.split_once('/').unwrap_or(("", ""));
        let valid_type = !major.is_empty()
            && !minor.is_empty()
            && !minor.contains('/')
            && attachment.media_type.bytes().all(|byte| {
                byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'.' | b'+' | b'_')
            });
        if !valid_type {
            return Err(ComposeError::InvalidHeader("Content-Type"));
        }
        if attachment.filename.is_empty()
            || attachment
                .filename
                .bytes()
                .any(|byte| byte < 0x20 || byte == 0x7f)
        {
            return Err(ComposeError::InvalidHeader("filename"));
        }
    }
    Ok(())
}
fn reject_control(name: &'static str, value: &str) -> Result<(), ComposeError> {
    if value.bytes().any(|byte| byte < 0x20 || byte == 0x7f) {
        Err(ComposeError::InvalidHeader(name))
    } else {
        Ok(())
    }
}
fn header(message: &mut Vec<u8>, name: &str, value: &str) {
    message.extend_from_slice(name.as_bytes());
    message.extend_from_slice(b": ");
    message.extend_from_slice(value.as_bytes());
    message.extend_from_slice(b"\r\n");
}
/// Предел длины строки заголовка по RFC 5322 без завершающего CRLF.
const MAX_HEADER_LINE: usize = 998;
/// Желаемая длина строки заголовка при переносе по пробелам.
const FOLD_LINE: usize = 78;
/// Кодирует значение заголовка: ASCII переносится по пробелам, не-ASCII в RFC 2047.
///
/// Строка длиннее 998 октетов, которую нельзя перенести по пробелам, отвергается.
fn encode_header(name: &'static str, value: &str) -> Result<String, ComposeError> {
    let encoded = if value.bytes().all(|byte| (0x20..=0x7e).contains(&byte)) {
        fold_ascii(name.len() + 2, value)
    } else {
        encode_words(value)
    };
    let mut lines = encoded.split("\r\n");
    let first = lines.next().unwrap_or("");
    let first_too_long = name.len() + 2 + first.len() > MAX_HEADER_LINE;
    if first_too_long || lines.any(|line| line.len() > MAX_HEADER_LINE) {
        return Err(ComposeError::InvalidHeader(name));
    }
    Ok(encoded)
}
/// Переносит ASCII значение по пробелам: пробел становится началом строки продолжения.
fn fold_ascii(prefix: usize, value: &str) -> String {
    let mut output = String::with_capacity(value.len() + value.len() / 60 * 3);
    let mut line_len = prefix;
    let mut first = true;
    for word in value.split(' ') {
        if first {
            output.push_str(word);
            line_len += word.len();
            first = false;
            continue;
        }
        if line_len + 1 + word.len() > FOLD_LINE && line_len > 1 {
            output.push_str("\r\n ");
            line_len = 1;
        } else {
            output.push(' ');
            line_len += 1;
        }
        output.push_str(word);
        line_len += word.len();
    }
    output
}
/// Кодирует не-ASCII значение в RFC 2047 encoded-words не длиннее 75 символов.
fn encode_words(value: &str) -> String {
    let mut words = Vec::new();
    let mut chunk = String::new();
    for character in value.chars() {
        if chunk.len() + character.len_utf8() > 45 {
            words.push(encoded_word(&chunk));
            chunk.clear();
        }
        chunk.push(character);
    }
    if !chunk.is_empty() {
        words.push(encoded_word(&chunk));
    }
    words.join("\r\n ")
}
fn encoded_word(chunk: &str) -> String {
    format!("=?UTF-8?B?{}?=", encode_base64(chunk.as_bytes()))
}
fn rfc5322_date(seconds: i64) -> String {
    const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let days = seconds.div_euclid(86_400);
    let time = seconds.rem_euclid(86_400);
    let shifted = days + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let mp = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    let weekday = WEEKDAYS
        .get((days + 4).rem_euclid(7) as usize)
        .copied()
        .unwrap_or("Thu");
    let month_name = MONTHS.get((month - 1) as usize).copied().unwrap_or("Jan");
    format!(
        "{weekday}, {day} {month_name} {year} {:02}:{:02}:{:02} +0000",
        time / 3_600,
        time % 3_600 / 60,
        time % 60
    )
}
fn normalize_crlf(text: &str) -> Vec<u8> {
    let mut output = Vec::with_capacity(text.len());
    let mut bytes = text.bytes().peekable();
    while let Some(byte) = bytes.next() {
        match byte {
            b'\r' => {
                if bytes.peek() == Some(&b'\n') {
                    let _ = bytes.next();
                }
                output.extend_from_slice(b"\r\n");
            }
            b'\n' => output.extend_from_slice(b"\r\n"),
            other => output.push(other),
        }
    }
    output
}
fn boundary(seed: &str) -> String {
    let cleaned: String = seed
        .chars()
        .filter(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.')
        })
        .take(48)
        .collect();
    if cleaned.is_empty() {
        "----litterkeep-boundary".to_owned()
    } else {
        format!("----litterkeep-{cleaned}")
    }
}
fn filename_parameter(filename: &str) -> String {
    let quoted_safe = filename
        .bytes()
        .all(|byte| (0x20..=0x7e).contains(&byte) && byte != b'"' && byte != b'\\');
    if quoted_safe {
        return format!("filename=\"{filename}\"");
    }
    let mut encoded = String::from("filename*=UTF-8''");
    for byte in filename.bytes() {
        match byte {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'!'
            | b'#'
            | b'$'
            | b'&'
            | b'+'
            | b'-'
            | b'.'
            | b'^'
            | b'_'
            | b'~' => encoded.push(char::from(byte)),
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
        if line == 76 {
            output.push_str("\r\n");
            line = 0;
        }
        output.push(character);
        line += 1;
    }
    output.push_str("\r\n");
    output
}
#[cfg(test)]
#[path = "compose_tests.rs"]
mod compose_tests;
