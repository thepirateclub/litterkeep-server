//! Кадрирование и поля протокола хуков v1.
//!
//! Кадр: `LKH1`, вид, флаги, два зарезервированных октета, длина payload
//! (u32, big-endian), контрольная сумма FNV-1a (u64, big-endian), затем payload.
//! Payload запроса и ответа: строки `key: value`, пустая строка и тело.

use super::{Envelope, PROTOCOL_VERSION, Point};
use std::collections::BTreeMap;
use std::io;

pub(super) const MAGIC: [u8; 4] = *b"LKH1";
pub(super) const HEADER_LEN: usize = 20;
pub(super) const KIND_REQUEST: u8 = 1;
#[cfg(any(unix, test))]
pub(super) const KIND_RESPONSE: u8 = 2;
#[cfg(unix)]
pub(super) const KIND_GREETING: u8 = 3;
const SEPARATOR: &[u8] = b"\r\n\r\n";
const MAX_FIELD_CHARS: usize = 512;

pub(super) type Fields = BTreeMap<String, String>;

/// Проверенный заголовок кадра.
#[cfg(any(unix, test))]
pub(super) struct Header {
    pub(super) kind: u8,
    pub(super) length: usize,
    pub(super) checksum: u64,
}

/// Собирает кадр; длина payload обязана помещаться в u32.
pub(super) fn encode(kind: u8, payload: &[u8]) -> io::Result<Vec<u8>> {
    let length = u32::try_from(payload.len()).map_err(|_| invalid("hook payload is too large"))?;
    let mut frame = Vec::with_capacity(HEADER_LEN + payload.len());
    frame.extend_from_slice(&MAGIC);
    frame.push(kind);
    frame.push(0);
    frame.extend_from_slice(&[0, 0]);
    frame.extend_from_slice(&length.to_be_bytes());
    frame.extend_from_slice(&checksum(payload).to_be_bytes());
    frame.extend_from_slice(payload);
    Ok(frame)
}

/// Разбирает заголовок кадра без чтения payload.
#[cfg(any(unix, test))]
pub(super) fn decode_header(bytes: &[u8]) -> io::Result<Header> {
    if bytes.len() < HEADER_LEN {
        return Err(invalid("hook frame header is truncated"));
    }
    if bytes[..4] != MAGIC {
        return Err(invalid("hook frame magic is unknown"));
    }
    if bytes[5] != 0 || bytes[6] != 0 || bytes[7] != 0 {
        return Err(invalid("hook frame flags are unsupported"));
    }
    let length = u32::from_be_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]);
    let mut sum = [0_u8; 8];
    sum.copy_from_slice(&bytes[12..HEADER_LEN]);
    Ok(Header {
        kind: bytes[4],
        length: length as usize,
        checksum: u64::from_be_bytes(sum),
    })
}

/// Сверяет длину и контрольную сумму payload с заголовком.
#[cfg(any(unix, test))]
pub(super) fn verify_payload(header: &Header, payload: &[u8]) -> io::Result<()> {
    if payload.len() != header.length {
        return Err(invalid("hook frame length mismatch"));
    }
    if checksum(payload) != header.checksum {
        return Err(invalid("hook frame checksum mismatch"));
    }
    Ok(())
}

/// Собирает payload запроса: поля конверта и октеты сообщения.
pub(super) fn request_payload(point: Point, envelope: &Envelope, body: &[u8]) -> Vec<u8> {
    let mut fields: Vec<(&str, String)> = vec![
        ("version", PROTOCOL_VERSION.to_string()),
        ("point", point.as_str().to_owned()),
        ("peer", field(&envelope.peer)),
        ("helo", field(&envelope.helo)),
        ("inbound", flag(envelope.inbound)),
        ("tls", flag(envelope.tls)),
        ("authenticated", flag(envelope.authenticated)),
        ("size", body.len().to_string()),
    ];
    if let Some(value) = envelope.mail_from.as_deref() {
        fields.push(("mail_from", field(value)));
    }
    if let Some(value) = envelope.rcpt_to.as_deref() {
        fields.push(("rcpt_to", field(value)));
    }
    encode_fields(&fields, body)
}

/// Кодирует поля и тело в один payload.
pub(super) fn encode_fields(fields: &[(&str, String)], body: &[u8]) -> Vec<u8> {
    let mut payload = Vec::with_capacity(body.len() + 256);
    for (key, value) in fields {
        payload.extend_from_slice(key.as_bytes());
        payload.extend_from_slice(b": ");
        payload.extend_from_slice(value.as_bytes());
        payload.extend_from_slice(b"\r\n");
    }
    payload.extend_from_slice(b"\r\n");
    payload.extend_from_slice(body);
    payload
}

/// Разбирает payload на поля и тело; дубликаты полей отвергаются.
pub(super) fn decode_fields(payload: &[u8]) -> io::Result<(Fields, Vec<u8>)> {
    let index =
        find(payload, SEPARATOR).ok_or_else(|| invalid("hook payload has no field separator"))?;
    let head = std::str::from_utf8(&payload[..index + 2])
        .map_err(|_| invalid("hook fields are not utf8"))?;
    let mut fields = Fields::new();
    for line in head.split("\r\n").filter(|line| !line.is_empty()) {
        let Some((key, value)) = line.split_once(':') else {
            return Err(invalid("hook field is malformed"));
        };
        let key = key.trim().to_ascii_lowercase();
        if key.is_empty() || fields.insert(key, value.trim().to_owned()).is_some() {
            return Err(invalid("hook field is duplicated or empty"));
        }
    }
    Ok((fields, payload[index + 4..].to_vec()))
}

/// Значение поля без управляющих символов и с ограниченной длиной.
fn field(value: &str) -> String {
    value
        .chars()
        .filter(|character| !character.is_control())
        .take(MAX_FIELD_CHARS)
        .collect()
}

fn flag(value: bool) -> String {
    match value {
        true => "1".to_owned(),
        false => "0".to_owned(),
    }
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}

fn checksum(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
