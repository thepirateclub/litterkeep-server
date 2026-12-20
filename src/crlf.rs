//! Канонизация переводов строк RFC 5322 для текстовых сообщений.

/// Преобразует одиночные LF в CRLF, сохраняя уже канонические пары.
pub fn normalize_lf_to_crlf(bytes: &[u8]) -> Vec<u8> {
    let mut normalized = Vec::with_capacity(bytes.len());
    let mut iterator = bytes.iter().copied().peekable();
    while let Some(byte) = iterator.next() {
        match (byte, iterator.peek().copied()) {
            (b'\r', Some(b'\n')) => {
                normalized.push(byte);
                if let Some(next) = iterator.next() {
                    normalized.push(next);
                }
            }
            (b'\n', _) => normalized.extend_from_slice(b"\r\n"),
            _ => normalized.push(byte),
        }
    }
    normalized
}
