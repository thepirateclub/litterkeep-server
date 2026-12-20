//! Bounded исполнение AST в DeliveryPlan без доступа к сети и файловой системе.

use super::ast::{Action, Capability, Command, Script, VacationAction};
use super::flags::FlagSet;
use super::mailbox_queries::{MailboxQueries, NoMailboxQueries};
use super::variables::{VariableError, VariableStore};
use crate::mail_flags::FlagMutation;
#[path = "execution_condition.rs"]
mod condition;
#[path = "execution_dynamic.rs"]
mod dynamic;
use std::fmt;

/// Максимум redirect действий за одну оценку Sieve script.
pub const MAX_REDIRECTS_PER_EVALUATION: usize = 16;

/// Одна папка доставки с её флагами и требованием создать папку.
#[derive(Debug, Eq, PartialEq)]
pub struct PlannedFolder {
    pub name: String,
    pub create: bool,
    /// RFC 8579 атрибут, назначаемый создаваемой fallback-папке.
    pub special_use: Option<String>,
    pub flags: FlagSet,
}

/// Единственный результат Sieve, который delivery transaction может применить.
#[derive(Debug, Eq, PartialEq)]
pub struct DeliveryPlan {
    pub keep: bool,
    /// Флаги неявного или явного keep, накопленные RFC 5232 действиями.
    pub keep_flags: FlagSet,
    pub discard: bool,
    pub folders: Vec<PlannedFolder>,
    pub redirects: Vec<String>,
    /// Generated-response intents, сохраняющие независимость executor-а от Store.
    pub vacations: Vec<VacationAction>,
}

/// Типизированная причина отказа bounded executor-а после успешной валидации.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ExecutionError {
    CommandLimit,
    MatcherLimit,
    RedirectLimit,
    RedirectRouteDenied,
    RedirectLoop,
    VariableRuntime,
}

impl ExecutionError {
    /// Стабильный код для долговечного журнала пользовательской диагностики.
    pub fn code(self) -> &'static str {
        match self {
            Self::CommandLimit => "command-limit",
            Self::MatcherLimit => "matcher-work-limit",
            Self::RedirectLimit => "redirect-limit",
            Self::RedirectRouteDenied => "redirect-route-denied",
            Self::RedirectLoop => "redirect-loop",
            Self::VariableRuntime => "variables-runtime-error",
        }
    }

    /// Разбирает только версионированные коды на границе дискового формата.
    pub fn from_code(value: &str) -> Option<Self> {
        match value {
            "command-limit" => Some(Self::CommandLimit),
            "matcher-work-limit" => Some(Self::MatcherLimit),
            "redirect-limit" => Some(Self::RedirectLimit),
            "redirect-route-denied" => Some(Self::RedirectRouteDenied),
            "redirect-loop" => Some(Self::RedirectLoop),
            "variables-runtime-error" => Some(Self::VariableRuntime),
            _ => None,
        }
    }
}

impl fmt::Display for ExecutionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::CommandLimit => "sieve execution limit exceeded",
            Self::MatcherLimit => "sieve matcher work limit exceeded",
            Self::RedirectLimit => "sieve redirect limit exceeded",
            Self::RedirectRouteDenied => "sieve redirect route denied",
            Self::RedirectLoop => "sieve redirect hop limit exceeded",
            Self::VariableRuntime => "sieve variables runtime error",
        })
    }
}

impl std::error::Error for ExecutionError {}

/// Отличает неявный keep от явно запрошенного действия с тем же результатом.
enum KeepState {
    Implicit,
    Cancelled,
    Explicit,
}

/// Владеет изменяемым состоянием одного script execution.
struct ExecutionState<'a> {
    plan: DeliveryPlan,
    stopped: bool,
    remaining: usize,
    keep_state: KeepState,
    match_variables: condition::MatchVariables,
    variables: VariableStore,
    variables_enabled: bool,
    flags: FlagSet,
    queries: &'a mut dyn MailboxQueries,
}

impl DeliveryPlan {
    /// Имена запланированных папок в порядке действий скрипта.
    pub fn folder_names(&self) -> Vec<&str> {
        self.folders
            .iter()
            .map(|folder| folder.name.as_str())
            .collect()
    }
}

/// Запускает script над заголовками и исходным размером с fixed budget команд.
pub fn execute(
    script: &Script,
    headers: &[(String, String)],
    message_size: usize,
) -> Result<DeliveryPlan, ExecutionError> {
    execute_with_envelope(script, headers, message_size, "", "")
}

/// Исполняет правило с SMTP MAIL FROM и конкретным RCPT TO текущей доставки.
pub fn execute_with_envelope(
    script: &Script,
    headers: &[(String, String)],
    message_size: usize,
    envelope_from: &str,
    envelope_to: &str,
) -> Result<DeliveryPlan, ExecutionError> {
    let mut queries = NoMailboxQueries;
    execute_with_context(
        script,
        headers,
        message_size,
        envelope_from,
        envelope_to,
        None,
        &mut queries,
    )
}

/// Исполняет правило с доступом к каталогу папок и metadata владельца Store.
pub fn execute_with_context(
    script: &Script,
    headers: &[(String, String)],
    message_size: usize,
    envelope_from: &str,
    envelope_to: &str,
    raw: Option<&[u8]>,
    queries: &mut dyn MailboxQueries,
) -> Result<DeliveryPlan, ExecutionError> {
    execute_state_with_context(
        script,
        headers,
        message_size,
        envelope_from,
        envelope_to,
        raw,
        queries,
    )
    .map(|(plan, _)| plan)
}

/// Исполняет script без доступа к каталогу папок для integration tests.
#[cfg(test)]
fn execute_state(
    script: &Script,
    headers: &[(String, String)],
    message_size: usize,
    envelope_from: &str,
    envelope_to: &str,
) -> Result<(DeliveryPlan, VariableStore), ExecutionError> {
    let mut queries = NoMailboxQueries;
    execute_state_with_context(
        script,
        headers,
        message_size,
        envelope_from,
        envelope_to,
        None,
        &mut queries,
    )
}

/// Исполняет script с портом запросов к владельцу Store.
fn execute_state_with_context(
    script: &Script,
    headers: &[(String, String)],
    message_size: usize,
    envelope_from: &str,
    envelope_to: &str,
    raw: Option<&[u8]>,
    queries: &mut dyn MailboxQueries,
) -> Result<(DeliveryPlan, VariableStore), ExecutionError> {
    let mut state = ExecutionState {
        plan: DeliveryPlan {
            keep: true,
            keep_flags: FlagSet::default(),
            discard: false,
            folders: Vec::new(),
            redirects: Vec::new(),
            vacations: Vec::new(),
        },
        stopped: false,
        remaining: 128,
        keep_state: KeepState::Implicit,
        match_variables: condition::MatchVariables::default(),
        variables: VariableStore::default(),
        variables_enabled: script
            .requires
            .iter()
            .any(|capability| matches!(capability, Capability::Variables)),
        flags: FlagSet::default(),
        queries,
    };
    let context = condition::MessageContext {
        headers,
        size: message_size,
        envelope_from,
        envelope_to,
        raw,
        body: condition::BodyContext::new(message_size),
        variables_enabled: script
            .requires
            .iter()
            .any(|capability| matches!(capability, Capability::Variables)),
    };
    commands(&script.commands, &context, &mut state)?;
    if matches!(state.keep_state, KeepState::Implicit) {
        state.plan.keep_flags = state.flags.clone();
    }
    Ok((state.plan, state.variables))
}

fn commands(
    items: &[Command],
    context: &condition::MessageContext<'_>,
    state: &mut ExecutionState<'_>,
) -> Result<(), ExecutionError> {
    for command in items {
        if state.stopped {
            return Ok(());
        }
        match state.remaining.checked_sub(1) {
            Some(value) => state.remaining = value,
            None => return Err(ExecutionError::CommandLimit),
        }
        match command {
            Command::Action(action) => apply(action, state)?,
            Command::If {
                condition,
                then_commands,
                else_commands,
            } => {
                let selected = match condition::matches(
                    condition,
                    context,
                    &state.variables,
                    &mut state.match_variables,
                    &state.flags,
                    &mut *state.queries,
                )? {
                    true => then_commands,
                    false => else_commands,
                };
                commands(selected, context, state)?;
            }
        }
    }
    Ok(())
}

fn apply(action: &Action, state: &mut ExecutionState<'_>) -> Result<(), ExecutionError> {
    match action {
        Action::Keep => {
            state.plan.keep = true;
            state.plan.keep_flags = state.flags.clone();
            state.keep_state = KeepState::Explicit;
        }
        Action::KeepFlags(list) => {
            state.plan.keep = true;
            state.plan.keep_flags = flag_set(list, state)?;
            state.keep_state = KeepState::Explicit;
        }
        Action::Discard => {
            cancel_implicit_keep(state);
            state.plan.discard = true;
        }
        Action::FileInto(target) => {
            let default_name = dynamic::expand_octets(&target.mailbox, state)?;
            let (name, special_use) = match target.special_use.as_ref() {
                Some(attribute) => {
                    let attribute = dynamic::expand_octets(attribute, state)?;
                    if !crate::special_use::SpecialUse::valid_attribute_syntax(&attribute) {
                        return Err(ExecutionError::VariableRuntime);
                    }
                    let holders = state.queries.special_use_mailboxes(&attribute);
                    if holders.is_empty() {
                        if !super::validate::safe_name(&default_name) {
                            return Err(ExecutionError::VariableRuntime);
                        }
                        (default_name, Some(attribute))
                    } else {
                        let chosen = match holders
                            .iter()
                            .find(|name| same_mailbox(name, &default_name))
                        {
                            Some(name) => name.clone(),
                            None => holders
                                .first()
                                .cloned()
                                .ok_or(ExecutionError::VariableRuntime)?,
                        };
                        (chosen, None)
                    }
                }
                None => {
                    if !super::validate::safe_name(&default_name) {
                        return Err(ExecutionError::VariableRuntime);
                    }
                    (default_name, None)
                }
            };
            let flags = match target.flags.as_ref() {
                Some(list) => flag_set(list, state)?,
                None => state.flags.clone(),
            };
            if !target.copy {
                cancel_implicit_keep(state);
            }
            state.plan.folders.push(PlannedFolder {
                name,
                create: target.create,
                special_use,
                flags,
            });
        }
        Action::SetFlag(list) => {
            let operand = flag_set(list, state)?;
            state.flags.apply(FlagMutation::Replace, &operand);
        }
        Action::AddFlag(list) => {
            let operand = flag_set(list, state)?;
            state.flags.apply(FlagMutation::Add, &operand);
        }
        Action::RemoveFlag(list) => {
            let operand = flag_set(list, state)?;
            state.flags.apply(FlagMutation::Remove, &operand);
        }
        Action::Redirect(address) => {
            if state.plan.redirects.len() >= MAX_REDIRECTS_PER_EVALUATION {
                return Err(ExecutionError::RedirectLimit);
            }
            let address = dynamic::expand_octets(address, state)?;
            if !super::validate::valid_redirect_address(&address) {
                return Err(ExecutionError::VariableRuntime);
            }
            cancel_implicit_keep(state);
            state.plan.redirects.push(address);
        }
        Action::RedirectCopy(address) => {
            if state.plan.redirects.len() >= MAX_REDIRECTS_PER_EVALUATION {
                return Err(ExecutionError::RedirectLimit);
            }
            let address = dynamic::expand_octets(address, state)?;
            if !super::validate::valid_redirect_address(&address) {
                return Err(ExecutionError::VariableRuntime);
            }
            state.plan.redirects.push(address);
        }
        Action::Vacation(action) => {
            let expanded = dynamic::vacation(action, state)?;
            if super::validate::validate_expanded_vacation(&expanded).is_err() {
                return Err(ExecutionError::VariableRuntime);
            }
            state.plan.vacations.push(expanded);
        }
        Action::Set(action) => {
            let captures = state.match_variables.octets();
            state
                .variables
                .set_expanded(&action.name, &action.value, captures, &action.modifiers)
                .map_err(variable_error)?;
        }
        Action::Stop => state.stopped = true,
    }
    Ok(())
}

fn variable_error(_error: VariableError) -> ExecutionError {
    ExecutionError::VariableRuntime
}

/// Сравнивает имена ящиков с учётом особого INBOX и NFC-канонизации.
fn same_mailbox(left: &str, right: &str) -> bool {
    if left.eq_ignore_ascii_case("INBOX") || right.eq_ignore_ascii_case("INBOX") {
        return left.eq_ignore_ascii_case(right);
    }
    crate::unicode::nfc::normalize(left) == crate::unicode::nfc::normalize(right)
}

/// Разбирает flag-list с раскрытием Variables в точке действия.
fn flag_set(list: &[Vec<u8>], state: &ExecutionState<'_>) -> Result<FlagSet, ExecutionError> {
    let mut names = Vec::with_capacity(list.len());
    for value in list {
        names.push(dynamic::expand_octets(value, state)?.into_bytes());
    }
    FlagSet::parse(&names).map_err(|_| ExecutionError::VariableRuntime)
}

/// Delivery action отменяет implicit keep, но не ранее выполненный explicit keep.
fn cancel_implicit_keep(state: &mut ExecutionState<'_>) {
    if let KeepState::Implicit = state.keep_state {
        state.plan.keep = false;
        state.keep_state = KeepState::Cancelled;
    }
}

#[cfg(test)]
#[path = "execution_work_limit_tests.rs"]
mod work_limit_tests;

#[cfg(test)]
#[path = "execution_flags_tests.rs"]
mod flags_tests;

#[cfg(test)]
#[path = "execution_variables_tests.rs"]
mod variables_tests;

#[cfg(test)]
#[path = "execution_vacation_variables_tests.rs"]
mod vacation_variables_tests;
