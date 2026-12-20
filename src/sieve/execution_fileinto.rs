//! Планирование `fileinto` с RFC 9042 :mailboxid и RFC 8579 :specialuse.

use super::{ExecutionError, ExecutionState};
use crate::sieve::ast::FileIntoAction;

/// Разрешает цель fileinto: найденный MAILBOXID приоритетнее positional имени.
pub(super) fn apply(
    target: &FileIntoAction,
    state: &mut ExecutionState<'_>,
) -> Result<(), ExecutionError> {
    let matched = match target.mailbox_id.as_ref() {
        Some(identifier) => {
            let identifier = super::dynamic::expand_octets(identifier, state)?;
            match crate::mailbox_id::valid(&identifier) {
                true => state.queries.mailbox_by_id(&identifier),
                false => None,
            }
        }
        None => None,
    };
    if matched.is_some() && target.special_use.is_some() {
        return Err(ExecutionError::VariableRuntime);
    }
    let (name, special_use, create) = match (matched, target.special_use.as_ref()) {
        (Some(name), _) => (name, None, false),
        (None, Some(attribute)) => special_use_fallback(attribute, target, state)?,
        (None, None) => {
            let name = super::dynamic::expand_octets(&target.mailbox, state)?;
            if !crate::sieve::validate::safe_name(&name) {
                return Err(ExecutionError::VariableRuntime);
            }
            (name, None, target.create)
        }
    };
    let flags = match target.flags.as_ref() {
        Some(list) => super::flag_set(list, state)?,
        None => state.flags.clone(),
    };
    if !target.copy {
        super::cancel_implicit_keep(state);
    }
    state.plan.folders.push(super::PlannedFolder {
        name,
        create,
        special_use,
        flags,
    });
    Ok(())
}

/// RFC 8579: существующий special-use ящик, иначе positional default.
fn special_use_fallback(
    attribute: &[u8],
    target: &FileIntoAction,
    state: &mut ExecutionState<'_>,
) -> Result<(String, Option<String>, bool), ExecutionError> {
    let attribute = super::dynamic::expand_octets(attribute, state)?;
    if !crate::special_use::SpecialUse::valid_attribute_syntax(&attribute) {
        return Err(ExecutionError::VariableRuntime);
    }
    let default_name = super::dynamic::expand_octets(&target.mailbox, state)?;
    let holders = state.queries.special_use_mailboxes(&attribute);
    if holders.is_empty() {
        if !crate::sieve::validate::safe_name(&default_name) {
            return Err(ExecutionError::VariableRuntime);
        }
        return Ok((default_name, Some(attribute), target.create));
    }
    let chosen = match holders
        .iter()
        .find(|name| super::same_mailbox(name, &default_name))
    {
        Some(name) => name.clone(),
        None => holders
            .first()
            .cloned()
            .ok_or(ExecutionError::VariableRuntime)?,
    };
    Ok((chosen, None, target.create))
}
