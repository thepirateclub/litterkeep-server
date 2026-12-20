//! Проверка mailbox-набора перед публикацией общего Store transaction.

use super::super::validated_unique_mailboxes;
use std::collections::HashSet;
use std::io;

/// Разрешает redirect-only transaction, но запрещает пустой обычный APPEND.
pub(super) fn validated_delivery_mailboxes(
    mailboxes: &[String],
    outbound: &[(String, String)],
) -> io::Result<Vec<String>> {
    match (mailboxes.is_empty(), outbound.is_empty()) {
        (false, _) => validated_unique_mailboxes(mailboxes),
        (true, false) => Ok(Vec::new()),
        (true, true) => Err(io::Error::new(io::ErrorKind::InvalidInput, "no recipients")),
    }
}

/// Оставляет метаданные первого вхождения каждого mailbox тем же правилом, что и dedup.
pub(super) fn first_occurrence_metadata(
    requested: &[String],
    validated: &[String],
    metadata: &[super::AppendMetadata],
) -> io::Result<Vec<super::AppendMetadata>> {
    if metadata.len() != requested.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "mailbox metadata count mismatch",
        ));
    }
    let mut seen = HashSet::with_capacity(requested.len());
    let mut aligned = Vec::with_capacity(validated.len());
    for (mailbox, value) in requested.iter().zip(metadata) {
        if seen.insert(mailbox.as_str()) {
            aligned.push(value.clone());
        }
    }
    if aligned.len() != validated.len() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "mailbox metadata alignment mismatch",
        ));
    }
    Ok(aligned)
}
