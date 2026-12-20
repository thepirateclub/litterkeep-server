//! Минимальный разбор PEM и base64 без внешних зависимостей.

use std::io;

const BEGIN: &str = "-----BEGIN ";
const END: &str = "-----END ";
const TAIL: &str = "-----";

/// Возвращает все блоки PEM с их метками и DER-содержимым.
pub(crate) fn blocks(text: &str) -> io::Result<Vec<(String, Vec<u8>)>> {
    let mut found = Vec::new();
    let mut label: Option<String> = None;
    let mut payload = String::new();
    for line in text.lines() {
        let line = line.trim();
        if let Some(name) = line
            .strip_prefix(BEGIN)
            .and_then(|value| value.strip_suffix(TAIL))
        {
            label = Some(name.to_owned());
            payload.clear();
            continue;
        }
        if let Some(name) = line
            .strip_prefix(END)
            .and_then(|value| value.strip_suffix(TAIL))
        {
            let Some(open) = label.take() else {
                return Err(invalid("pem block is closed without a header"));
            };
            if open != name {
                return Err(invalid("pem block labels do not match"));
            }
            found.push((open, base64_decode(&payload)?));
            continue;
        }
        if label.is_some() {
            payload.push_str(line);
        }
    }
    if label.is_some() {
        return Err(invalid("pem block is not closed"));
    }
    if found.is_empty() {
        return Err(invalid("pem block is missing"));
    }
    Ok(found)
}

/// Возвращает метку первого блока и его DER-содержимое.
pub(crate) fn decode(text: &str) -> io::Result<(String, Vec<u8>)> {
    let mut found = blocks(text)?;
    if found.len() != 1 {
        return Err(invalid("expected exactly one pem block"));
    }
    Ok(found.remove(0))
}

/// Кодирует байты в стандартный base64 с переносами по 76 символов.
pub(crate) fn base64_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0];
        let b1 = chunk.get(1).copied().unwrap_or(0);
        let b2 = chunk.get(2).copied().unwrap_or(0);
        out.push(ALPHABET[usize::from(b0 >> 2)] as char);
        out.push(ALPHABET[usize::from(((b0 & 0x03) << 4) | (b1 >> 4))] as char);
        out.push(match chunk.len() > 1 {
            true => ALPHABET[usize::from(((b1 & 0x0f) << 2) | (b2 >> 6))] as char,
            false => '=',
        });
        out.push(match chunk.len() > 2 {
            true => ALPHABET[usize::from(b2 & 0x3f)] as char,
            false => '=',
        });
    }
    out
}

/// Декодирует стандартный base64, игнорируя пробелы и переносы строк.
pub(crate) fn base64_decode(text: &str) -> io::Result<Vec<u8>> {
    let mut out = Vec::with_capacity(text.len() / 4 * 3);
    let mut accumulator = 0_u32;
    let mut bits = 0_u32;
    for byte in text.bytes() {
        let value = match byte {
            b'A'..=b'Z' => u32::from(byte - b'A'),
            b'a'..=b'z' => u32::from(byte - b'a') + 26,
            b'0'..=b'9' => u32::from(byte - b'0') + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => break,
            b' ' | b'\t' | b'\r' | b'\n' => continue,
            _ => return Err(invalid("base64 symbol")),
        };
        accumulator = (accumulator << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((accumulator >> bits) & 0xff) as u8);
        }
    }
    Ok(out)
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

#[cfg(test)]
#[path = "pem_tests.rs"]
mod tests;
