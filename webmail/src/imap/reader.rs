//! Чтение строк и литералов IMAP-ответа по байтам.

use super::{ImapError, Status, protocol};
use std::io::BufRead;

/// Событие сервера на уровне протокола.
pub(super) enum Event {
    /// Untagged-строка с NUL на месте каждого литерала и сами литералы.
    Untagged {
        line: String,
        literals: Vec<Vec<u8>>,
    },
    /// Завершающая строка своей команды.
    Tagged {
        tag: String,
        status: Status,
        text: String,
    },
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
        if tag.is_empty()
            || !tag
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'.')
        {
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
