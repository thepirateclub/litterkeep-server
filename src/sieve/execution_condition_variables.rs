//! Раскрывает строковые аргументы test-ов при достижении условия.

use super::ExecutionError;
use crate::sieve::ast::{Comparator, EnvelopePart, EnvelopePartSelector, MatchType, StringMatch};
use crate::sieve::keywords::{ComparatorWord, EnvelopePartWord};
use crate::sieve::variables::{VariableError, VariableStore};

/// Раскрывает все элементы списка с одним снимком match variables.
pub(super) fn expand_strings(
    values: &[String],
    store: &VariableStore,
    captures: &[Vec<u8>],
    enabled: bool,
) -> Result<Vec<String>, ExecutionError> {
    if !enabled {
        return Ok(values.to_vec());
    }
    values
        .iter()
        .map(|value| {
            let expanded = store
                .expand(value.as_bytes(), captures)
                .map_err(variable_error)?;
            String::from_utf8(expanded).map_err(|_| ExecutionError::VariableRuntime)
        })
        .collect()
}

/// Сохраняет статические comparator-ы и раскрывает каждый ключ до сравнения.
pub(super) fn expand_matcher(
    matcher: &StringMatch,
    store: &VariableStore,
    captures: &[Vec<u8>],
    enabled: bool,
) -> Result<StringMatch, ExecutionError> {
    let keys = expand_octet_strings(&matcher.keys, store, captures, enabled)?;
    let comparator = match &matcher.comparator {
        Comparator::AsciiCasemap => Comparator::AsciiCasemap,
        Comparator::Octet => Comparator::Octet,
        Comparator::Variable(value) if enabled => {
            let expanded = store
                .expand(value.as_bytes(), captures)
                .map_err(variable_error)?;
            let text =
                std::str::from_utf8(&expanded).map_err(|_| ExecutionError::VariableRuntime)?;
            match ComparatorWord::parse(text) {
                ComparatorWord::AsciiCasemap => Comparator::AsciiCasemap,
                ComparatorWord::Octet => Comparator::Octet,
                ComparatorWord::Unknown => return Err(ExecutionError::VariableRuntime),
            }
        }
        Comparator::Variable(_) => return Err(ExecutionError::VariableRuntime),
    };
    Ok(StringMatch {
        match_type: clone_match_type(&matcher.match_type),
        comparator,
        keys,
    })
}

/// Раскрывает matcher values без потери произвольных octets.
pub(super) fn expand_octet_strings(
    values: &[Vec<u8>],
    store: &VariableStore,
    captures: &[Vec<u8>],
    enabled: bool,
) -> Result<Vec<Vec<u8>>, ExecutionError> {
    values
        .iter()
        .map(|value| expand_octet_string(value, store, captures, enabled))
        .collect()
}

/// Раскрывает один octet string только при наличии variable-ref.
pub(super) fn expand_octet_string(
    value: &[u8],
    store: &VariableStore,
    captures: &[Vec<u8>],
    enabled: bool,
) -> Result<Vec<u8>, ExecutionError> {
    if !enabled || !value.windows(2).any(|marker| marker == b"${") {
        return Ok(value.to_vec());
    }
    store.expand(value, captures).map_err(variable_error)
}

/// Раскрывает один octet string как UTF-8 текст runtime-аргумента.
pub(super) fn expand_octet_text(
    value: &[u8],
    store: &VariableStore,
    captures: &[Vec<u8>],
    enabled: bool,
) -> Result<String, ExecutionError> {
    let expanded = expand_octet_string(value, store, captures, enabled)?;
    let text = std::str::from_utf8(&expanded).map_err(|_| ExecutionError::VariableRuntime)?;
    Ok(text.to_owned())
}

/// Раскрывает envelope-part string и сверяет результат с поддерживаемым enum.
pub(super) fn expand_envelope_part(
    selector: &EnvelopePartSelector,
    store: &VariableStore,
    captures: &[Vec<u8>],
    enabled: bool,
) -> Result<EnvelopePart, ExecutionError> {
    match selector {
        EnvelopePartSelector::Static(part) => Ok(*part),
        EnvelopePartSelector::Variable(source) if enabled => {
            let expanded = store
                .expand(source.as_bytes(), captures)
                .map_err(variable_error)?;
            let text =
                std::str::from_utf8(&expanded).map_err(|_| ExecutionError::VariableRuntime)?;
            match EnvelopePartWord::parse(text) {
                EnvelopePartWord::From => Ok(EnvelopePart::From),
                EnvelopePartWord::To => Ok(EnvelopePart::To),
                EnvelopePartWord::Unknown => Err(ExecutionError::VariableRuntime),
            }
        }
        EnvelopePartSelector::Variable(_) => Err(ExecutionError::VariableRuntime),
    }
}

fn clone_match_type(value: &MatchType) -> MatchType {
    match value {
        MatchType::Is => MatchType::Is,
        MatchType::Contains => MatchType::Contains,
        MatchType::Matches => MatchType::Matches,
    }
}

pub(super) fn variable_error(_error: VariableError) -> ExecutionError {
    ExecutionError::VariableRuntime
}
