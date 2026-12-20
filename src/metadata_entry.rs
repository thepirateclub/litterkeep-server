//! RFC 5464 entry name contract, общий для Store METADATA и Sieve mboxmetadata.

/// Предел имени metadata entry, объявленный сервером.
pub const MAX_ENTRY_LENGTH: usize = 255;

/// RFC 5464: имя принадлежит /private/ или /shared/ и не содержит wildcard.
pub fn valid_entry(entry: &str) -> bool {
    let prefix = entry.starts_with("/private/") || entry.starts_with("/shared/");
    let clean = entry.len() <= MAX_ENTRY_LENGTH
        && !entry.ends_with('/')
        && !entry.contains("//")
        && entry
            .bytes()
            .all(|byte| (0x20..=0x7e).contains(&byte) && byte != b'*' && byte != b'%');
    prefix && clean
}
