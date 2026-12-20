//! Проверка и resolution будущих Sieve namespaces из RFC 5229.

use super::super::keywords::{CapabilityWord, CapabilityWord::Variables};
use super::VariableError;

/// Проверяет все syntactically valid variable refs, включая вложенные формы.
pub(super) fn validate_references(source: &[u8]) -> Result<(), VariableError> {
    let mut offset = 0_usize;
    while let Some(tail) = source.get(offset..) {
        let Some(relative) = tail.windows(2).position(|window| window == b"${") else {
            return Ok(());
        };
        let marker = offset.saturating_add(relative);
        if let Some(after_marker) = source.get(marker.saturating_add(2)..)
            && let Some(end) = after_marker.iter().position(|byte| *byte == b'}')
            && let Some(reference) = after_marker.get(..end)
            && let Ok(text) = std::str::from_utf8(reference)
        {
            if !text.is_empty()
                && text.bytes().all(|byte| byte.is_ascii_digit())
                && text.parse::<usize>().is_err()
            {
                return Err(VariableError::InvalidIndex);
            }
            if namespaced(text) && !supported_namespace(text) {
                return Err(VariableError::UnsupportedNamespace);
            }
        }
        offset = marker.saturating_add(1);
    }
    Ok(())
}

/// Известный, но пока не поставляющий значения namespace даёт empty string.
pub(super) fn resolve(reference: &str) -> Result<Option<&'static str>, VariableError> {
    if supported_namespace(reference) {
        return Ok(Some(""));
    }
    Err(VariableError::UnsupportedNamespace)
}

fn namespaced(reference: &str) -> bool {
    super::valid_namespace(reference)
}

fn supported_namespace(reference: &str) -> bool {
    match reference.split_once('.') {
        Some((namespace, _)) => matches!(CapabilityWord::parse(namespace), Variables),
        None => false,
    }
}
