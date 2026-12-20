//! RFC 5429 reject и ereject: снятие delivery intents и фиксация отказа.

use super::{ExecutionError, ExecutionState, FlagSet, KeepState, PlannedReject, dynamic};

/// Фиксирует единственный RFC 5429 отказ и снимает delivery intents.
pub(super) fn apply(
    reason: &[u8],
    extended: bool,
    state: &mut ExecutionState<'_>,
) -> Result<(), ExecutionError> {
    if state.plan.reject.is_some() {
        return Err(ExecutionError::RejectLimit);
    }
    let expanded = dynamic::expand_bytes(reason, state)?;
    let reason = String::from_utf8(expanded).map_err(|_| ExecutionError::VariableRuntime)?;
    state.plan.keep = false;
    state.plan.keep_flags = FlagSet::default();
    state.plan.discard = false;
    state.plan.folders.clear();
    state.plan.redirects.clear();
    state.plan.vacations.clear();
    state.keep_state = KeepState::Cancelled;
    state.plan.reject = Some(PlannedReject { reason, extended });
    Ok(())
}
