//! RFC 9042 mailboxid argument checks at script load.

/// Проверяет литеральный objectid или шаблон Variables до runtime.
pub(super) fn value(value: &[u8], variables: bool) -> Result<(), &'static str> {
    match std::str::from_utf8(value) {
        Ok(id) if variables && id.contains("${") => Ok(()),
        Ok(id) if crate::mailbox_id::valid(id) => Ok(()),
        _ => Err("invalid sieve mailboxid"),
    }
}

/// Проверяет обязательный непустой string-list `mailboxidexists`.
pub(super) fn values(values: &[Vec<u8>], variables: bool) -> Result<(), &'static str> {
    if values.is_empty() {
        return Err("empty sieve mailboxid list");
    }
    values
        .iter()
        .try_for_each(|value| self::value(value, variables))
}
