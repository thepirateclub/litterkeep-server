//! Оценка RFC 5490 mailbox metadata tests поверх порта MailboxQueries.

use super::super::ExecutionError;
use super::MatchVariables;
use super::match_octets;
use super::variable_arguments;
use crate::sieve::ast::StringMatch;
use crate::sieve::mailbox_queries::MailboxQueries;
use crate::sieve::validate::safe_name;
use crate::sieve::variables::VariableStore;

/// `metadata`: существующее значение сравнивается с key-list.
pub(super) fn metadata(
    mailbox: &[u8],
    annotation: &[u8],
    matcher: &StringMatch,
    variables_enabled: bool,
    store: &VariableStore,
    captures: &mut MatchVariables,
    queries: &mut dyn MailboxQueries,
) -> Result<bool, ExecutionError> {
    let mailbox = expand_text(mailbox, store, captures.octets(), variables_enabled)?;
    if !safe_name(&mailbox) {
        return Ok(false);
    }
    let annotation = expand_text(annotation, store, captures.octets(), variables_enabled)?;
    if !crate::metadata_entry::valid_entry(&annotation) {
        return Err(ExecutionError::VariableRuntime);
    }
    let matcher =
        variable_arguments::expand_matcher(matcher, store, captures.octets(), variables_enabled)?;
    let values = queries.mailbox_metadata(&mailbox, std::slice::from_ref(&annotation));
    let Some((_, value)) = values.into_iter().find(|(name, _)| name == &annotation) else {
        return Ok(false);
    };
    match_octets(&value, &matcher, captures)
}

/// `metadataexists`: true, если все аннотации существуют у ящика.
pub(super) fn metadata_exists(
    mailbox: &[u8],
    annotations: &[Vec<u8>],
    variables_enabled: bool,
    store: &VariableStore,
    captures: &MatchVariables,
    queries: &mut dyn MailboxQueries,
) -> Result<bool, ExecutionError> {
    let mailbox = expand_text(mailbox, store, captures.octets(), variables_enabled)?;
    if !safe_name(&mailbox) {
        return Ok(false);
    }
    let mut names = Vec::with_capacity(annotations.len());
    for annotation in annotations {
        let expanded = variable_arguments::expand_octet_string(
            annotation,
            store,
            captures.octets(),
            variables_enabled,
        )?;
        let name = std::str::from_utf8(&expanded).map_err(|_| ExecutionError::VariableRuntime)?;
        if !crate::metadata_entry::valid_entry(name) {
            return Err(ExecutionError::VariableRuntime);
        }
        names.push(name.to_owned());
    }
    let values = queries.mailbox_metadata(&mailbox, &names);
    Ok(names
        .iter()
        .all(|name| values.iter().any(|(candidate, _)| candidate == name)))
}

fn expand_text(
    value: &[u8],
    store: &VariableStore,
    captures: &[Vec<u8>],
    variables_enabled: bool,
) -> Result<String, ExecutionError> {
    let expanded =
        variable_arguments::expand_octet_string(value, store, captures, variables_enabled)?;
    let text = std::str::from_utf8(&expanded).map_err(|_| ExecutionError::VariableRuntime)?;
    Ok(text.to_owned())
}
