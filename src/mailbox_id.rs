//! RFC 8474 OBJECTID: проверка синтаксиса и серверная генерация MAILBOXID папки.
//!
//! RFC 9042 использует MAILBOXID, который назначает сервер. Значение строится
//! из account и стабильного числового ID папки: оно переживает переименование,
//! не переиспользуется после удаления и различает аккаунты одного сервера.

/// Максимум длины objectid по RFC 8474 §7.
pub const MAX_LENGTH: usize = 255;

/// Проверяет objectid: 1..=255 символов ALPHA / DIGIT / "_" / "-".
pub fn valid(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_LENGTH
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
}

/// Строит стабильный MAILBOXID папки: буква M, hex account, "_" и decimal ID.
///
/// Account уже ограничен MAX_LOCAL_PART_SIZE (64) при загрузке каталога,
/// поэтому значение всегда укладывается в MAX_LENGTH (не больше 150 символов).
pub fn for_folder(account: &str, folder_id: u64) -> String {
    let mut value = String::with_capacity(2 + account.len() * 2 + 1 + 20);
    value.push('M');
    for byte in account.as_bytes() {
        value.push(hex_digit(byte >> 4));
        value.push(hex_digit(byte & 0x0f));
    }
    value.push('_');
    value.push_str(&folder_id.to_string());
    value
}

fn hex_digit(value: u8) -> char {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    DIGITS[usize::from(value & 0x0f)] as char
}

#[cfg(test)]
#[path = "mailbox_id_tests.rs"]
mod tests;
