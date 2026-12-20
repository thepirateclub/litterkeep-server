//! Оценка RFC 9042 mailboxidexists поверх порта MailboxQueries.

use super::super::ExecutionError;
use super::MatchVariables;
use super::variable_arguments;
use crate::sieve::mailbox_queries::MailboxQueries;
use crate::sieve::variables::VariableStore;

/// Истинно, когда каждый element списка принадлежит существующему ящику.
pub(super) fn exists(
    identifiers: &[Vec<u8>],
    variables_enabled: bool,
    store: &VariableStore,
    captures: &MatchVariables,
    queries: &mut dyn MailboxQueries,
) -> Result<bool, ExecutionError> {
    if identifiers.is_empty() {
        return Ok(false);
    }
    for identifier in identifiers {
        let object_id = variable_arguments::expand_octet_text(
            identifier,
            store,
            captures.octets(),
            variables_enabled,
        )?;
        if !crate::mailbox_id::valid(&object_id) || queries.mailbox_by_id(&object_id).is_none() {
            return Ok(false);
        }
    }
    Ok(true)
}
