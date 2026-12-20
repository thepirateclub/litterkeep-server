//! Общие преобразования динамических Sieve action arguments.

use super::{ExecutionError, ExecutionState};
use crate::sieve::ast::VacationAction;

/// Раскрывает action octets только в script, запросившем Variables extension.
pub(super) fn expand_bytes(
    value: &[u8],
    state: &ExecutionState<'_>,
) -> Result<Vec<u8>, ExecutionError> {
    if !state.variables_enabled || !value.windows(2).any(|marker| marker == b"${") {
        return Ok(value.to_vec());
    }
    state
        .variables
        .expand(value, state.match_variables.octets())
        .map_err(|_error| ExecutionError::VariableRuntime)
}

/// Преобразует раскрытые action octets в текст на границе mailbox/address runtime API.
pub(super) fn expand_octets(
    value: &[u8],
    state: &ExecutionState<'_>,
) -> Result<String, ExecutionError> {
    let expanded = expand_bytes(value, state)?;
    String::from_utf8(expanded).map_err(|_| ExecutionError::VariableRuntime)
}

/// Раскрывает каждое строковое поле vacation, не меняя числовые policy tags.
pub(super) fn vacation(
    action: &VacationAction,
    state: &ExecutionState<'_>,
) -> Result<VacationAction, ExecutionError> {
    Ok(VacationAction {
        interval: action.interval,
        subject: optional(action.subject.as_deref(), state)?,
        from: optional(action.from.as_deref(), state)?,
        addresses: action
            .addresses
            .iter()
            .map(|value| expand_bytes(value, state))
            .collect::<Result<Vec<_>, _>>()?,
        mime: action.mime,
        handle: optional(action.handle.as_deref(), state)?,
        reason: expand_bytes(&action.reason, state)?,
    })
}

fn optional(
    value: Option<&[u8]>,
    state: &ExecutionState<'_>,
) -> Result<Option<Vec<u8>>, ExecutionError> {
    value.map(|item| expand_bytes(item, state)).transpose()
}
