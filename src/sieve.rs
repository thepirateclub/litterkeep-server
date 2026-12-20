//! Собственный ограниченный язык Sieve для планирования локальной доставки.
//!
//! Модуль является только фасадом языка. Каждый этап, от лексера до плана,
//! расположен в отдельном файле, чтобы сетевой ManageSieve и storage owner
//! могли использовать ровно один проверяемый контракт.

#[cfg(test)]
#[path = "sieve/action_octet_tests.rs"]
mod action_octet_tests;
#[path = "sieve/address.rs"]
mod address;
#[path = "sieve/address_options.rs"]
mod address_options;
#[path = "sieve/ast.rs"]
mod ast;
#[path = "sieve/auto_submitted.rs"]
mod auto_submitted;
#[cfg(test)]
#[path = "sieve/auto_submitted_tests.rs"]
mod auto_submitted_tests;
#[cfg(test)]
#[path = "sieve/body_tests.rs"]
mod body_tests;
#[cfg(test)]
#[path = "sieve/copy_tests.rs"]
mod copy_tests;
#[path = "sieve/encoded_character.rs"]
mod encoded_character;
#[cfg(test)]
#[path = "sieve/envelope_tests.rs"]
mod envelope_tests;
#[path = "sieve/execution.rs"]
mod execution;
#[path = "sieve/flags.rs"]
mod flags;
#[path = "sieve/keywords.rs"]
mod keywords;
#[path = "sieve/lexer.rs"]
mod lexer;
#[cfg(test)]
#[path = "sieve/mailbox_id_tests.rs"]
mod mailbox_id_tests;
#[path = "sieve/mailbox_queries.rs"]
mod mailbox_queries;
#[cfg(test)]
#[path = "sieve/mailbox_queries_stub.rs"]
mod mailbox_queries_stub;
#[path = "sieve/matching.rs"]
mod matching;
#[cfg(test)]
#[path = "sieve/metadata_tests.rs"]
mod metadata_tests;
#[path = "sieve/parser.rs"]
mod parser;
#[cfg(test)]
#[path = "sieve/parser_tests.rs"]
mod parser_tests;
#[path = "sieve/parser_values.rs"]
mod parser_values;
#[cfg(test)]
#[path = "sieve/redirect_limit_tests.rs"]
mod redirect_limit_tests;
#[cfg(test)]
#[path = "sieve/reject_tests.rs"]
mod reject_tests;
#[cfg(test)]
#[path = "sieve/special_use_tests.rs"]
mod special_use_tests;
#[cfg(test)]
#[path = "sieve/tests.rs"]
mod tests;
#[path = "sieve/vacation_identity.rs"]
mod vacation_identity;
#[cfg(test)]
#[path = "sieve/vacation_interval_tests.rs"]
mod vacation_interval_tests;
#[path = "sieve/vacation_message.rs"]
mod vacation_message;
#[path = "sieve/vacation_mime.rs"]
mod vacation_mime;
#[path = "sieve/vacation_policy.rs"]
mod vacation_policy;
#[cfg(test)]
#[path = "sieve/vacation_tag_case_tests.rs"]
mod vacation_tag_case_tests;
#[cfg(test)]
#[path = "sieve/vacation_tests.rs"]
mod vacation_tests;
#[path = "sieve/validate.rs"]
mod validate;
#[path = "sieve/variables.rs"]
mod variables;

pub use ast::{
    Action, AddressPart, Comparator, Condition, EnvelopePart, FileIntoAction, MatchType, Script,
    SetAction, SizeRelation, StringMatch, VacationAction, VacationInterval, VariableModifier,
};
pub use execution::{
    DeliveryPlan, ExecutionError, MAX_REDIRECTS_PER_EVALUATION, PlannedFolder, PlannedReject,
    execute, execute_with_context, execute_with_envelope,
};
pub use flags::FlagSet;
pub use mailbox_queries::{MailboxQueries, NoMailboxQueries};
pub use variables::{
    MAX_EXPANDED_STRING_CHARS, MAX_VARIABLE_NAME_CHARS, MAX_VARIABLE_VALUE_CHARS, MAX_VARIABLES,
};
pub use variables::{VariableError, VariableStore};

/// Разбирает и валидирует script до его сохранения или исполнения.
pub fn parse(source: &str) -> Result<Script, &'static str> {
    parse_octets(source.as_bytes())
}

/// Разбирает wire script без потери октетов внутри строк и комментариев.
pub fn parse_octets(source: &[u8]) -> Result<Script, &'static str> {
    let mut tokens = lexer::tokenize_octets(source)?;
    if encoded_character::is_required(&tokens) {
        encoded_character::decode_tokens(&mut tokens)?;
    }
    parse_tokens(tokens)
}

fn parse_tokens(tokens: Vec<lexer::Token>) -> Result<Script, &'static str> {
    let script = parser::parse(tokens)?;
    validate::script(&script)?;
    Ok(script)
}

pub(crate) use vacation_identity::response_identity;
pub(crate) use vacation_message::build_response as build_vacation_response;
pub(crate) use vacation_policy::{effective_seconds, may_respond, personal_message};
