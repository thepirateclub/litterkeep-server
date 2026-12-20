//! Оценка RFC 8579 specialuse_exists поверх порта MailboxQueries.

use super::super::ExecutionError;
use super::MatchVariables;
use super::variable_arguments;
use crate::sieve::mailbox_queries::MailboxQueries;
use crate::sieve::validate::safe_name;
use crate::sieve::variables::VariableStore;
use crate::special_use::SpecialUse;

/// `specialuse_exists`: атрибуты указанного ящика или любого личного ящика.
pub(super) fn exists(
    mailbox: Option<&[u8]>,
    attributes: &[Vec<u8>],
    variables_enabled: bool,
    store: &VariableStore,
    captures: &MatchVariables,
    queries: &mut dyn MailboxQueries,
) -> Result<bool, ExecutionError> {
    let mut requested: Vec<String> = Vec::with_capacity(attributes.len());
    for attribute in attributes {
        let attribute = variable_arguments::expand_octet_text(
            attribute,
            store,
            captures.octets(),
            variables_enabled,
        )?;
        if !SpecialUse::valid_attribute_syntax(&attribute) {
            return Err(ExecutionError::VariableRuntime);
        }
        if !requested
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(&attribute))
        {
            requested.push(attribute);
        }
    }
    match mailbox {
        Some(mailbox) => {
            let name = variable_arguments::expand_octet_text(
                mailbox,
                store,
                captures.octets(),
                variables_enabled,
            )?;
            if !safe_name(&name) {
                return Ok(false);
            }
            let present = queries.mailbox_attributes(&name);
            Ok(requested
                .iter()
                .all(|wanted| present.iter().any(|have| have.eq_ignore_ascii_case(wanted))))
        }
        None => Ok(requested
            .iter()
            .all(|wanted| !queries.special_use_mailboxes(wanted).is_empty())),
    }
}
