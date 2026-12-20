//! Обходит string arguments AST для compile-time Sieve namespace checks.

use super::super::ast::{Action, BodyTransform, Condition};

/// Проверяет все динамические strings у одного action.
pub(super) fn action(action: &Action) -> Result<(), &'static str> {
    match action {
        Action::FileInto(target) => {
            validate_octets(&target.mailbox)?;
            if let Some(attribute) = target.special_use.as_ref() {
                validate_octets(attribute)?;
            }
            if let Some(object_id) = target.mailbox_id.as_ref() {
                validate_octets(object_id)?;
            }
            match target.flags.as_ref() {
                Some(flags) => octets(flags),
                None => Ok(()),
            }
        }
        Action::KeepFlags(flags)
        | Action::SetFlag(flags)
        | Action::AddFlag(flags)
        | Action::RemoveFlag(flags) => octets(flags),
        Action::Redirect(value) | Action::RedirectCopy(value) => validate_octets(value),
        Action::Reject(reason) | Action::Ereject(reason) => validate_octets(reason),
        Action::Set(action) => validate_octets(&action.value),
        Action::Vacation(action) => {
            validate_octets(&action.reason)?;
            optional_octets(action.subject.as_deref())?;
            optional_octets(action.from.as_deref())?;
            optional_octets(action.handle.as_deref())?;
            action
                .addresses
                .iter()
                .try_for_each(|address| validate_octets(address))
        }
        Action::Keep | Action::Discard | Action::Stop => Ok(()),
    }
}

/// Проверяет namespaces у action octets без UTF-8 roundtrip.
fn validate_octets(value: &[u8]) -> Result<(), &'static str> {
    super::super::variables::VariableStore::validate_namespace_references_octets(value)
        .map_err(reference_error)
}

fn reference_error(error: super::super::variables::VariableError) -> &'static str {
    match error {
        super::super::variables::VariableError::UnsupportedNamespace => {
            "sieve variable namespace is not required"
        }
        _ => "sieve match variable index exceeds the supported range",
    }
}

/// Проверяет строки теста и рекурсивно обходит composed conditions.
pub(super) fn condition(value: &Condition) -> Result<(), &'static str> {
    match value {
        Condition::Header { names, matcher } | Condition::Address { names, matcher, .. } => {
            strings(names)?;
            octets(&matcher.keys)?;
            comparator(&matcher.comparator)
        }
        Condition::Envelope { parts, matcher, .. } => {
            parts.iter().try_for_each(|part| match part {
                super::super::ast::EnvelopePartSelector::Variable(source) => validate(source),
                super::super::ast::EnvelopePartSelector::Static(_) => Ok(()),
            })?;
            octets(&matcher.keys)?;
            comparator(&matcher.comparator)
        }
        Condition::String { sources, matcher } => {
            octets(sources)?;
            octets(&matcher.keys)?;
            comparator(&matcher.comparator)
        }
        Condition::Body { transform, matcher } => {
            if let BodyTransform::Content(types) = transform {
                octets(types)?;
            }
            octets(&matcher.keys)?;
            comparator(&matcher.comparator)
        }
        Condition::Exists { names } => strings(names),
        Condition::MailboxExists(name) => validate_octets(name),
        Condition::MailboxIdExists(identifiers) => octets(identifiers),
        Condition::Metadata {
            mailbox,
            annotation,
            matcher,
        } => {
            validate_octets(mailbox)?;
            validate_octets(annotation)?;
            octets(&matcher.keys)?;
            comparator(&matcher.comparator)
        }
        Condition::MetadataExists {
            mailbox,
            annotations,
        } => {
            validate_octets(mailbox)?;
            octets(annotations)
        }
        Condition::SpecialUseExists {
            mailbox,
            attributes,
        } => {
            if let Some(mailbox) = mailbox {
                validate_octets(mailbox)?;
            }
            octets(attributes)
        }
        Condition::HasFlag { flags, .. } => octets(flags),
        Condition::Not(nested) => condition(nested),
        Condition::AllOf(values) | Condition::AnyOf(values) => {
            values.iter().try_for_each(condition)
        }
        Condition::True | Condition::False | Condition::Size { .. } => Ok(()),
    }
}

fn strings(values: &[String]) -> Result<(), &'static str> {
    values.iter().try_for_each(|value| validate(value))
}

/// Проверяет namespaces во всех octet strings без потери бинарных литералов.
fn octets(values: &[Vec<u8>]) -> Result<(), &'static str> {
    values.iter().try_for_each(|value| validate_octets(value))
}

fn optional_octets(value: Option<&[u8]>) -> Result<(), &'static str> {
    match value {
        Some(value) => validate_octets(value),
        None => Ok(()),
    }
}

fn comparator(value: &super::super::ast::Comparator) -> Result<(), &'static str> {
    match value {
        super::super::ast::Comparator::Variable(source) => validate(source),
        super::super::ast::Comparator::AsciiCasemap | super::super::ast::Comparator::Octet => {
            Ok(())
        }
    }
}

fn validate(value: &str) -> Result<(), &'static str> {
    super::super::variables::VariableStore::validate_namespace_references(value)
        .map_err(reference_error)
}
