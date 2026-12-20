//! Статическая policy validation до атомарной публикации script версии.

use super::ast::{Action, AddressPart, BodyTransform, Capability, Command, Condition, Script};
#[path = "validate_dynamic.rs"]
mod dynamic;
#[path = "mailbox_id_validation.rs"]
mod mailbox_id_validation;
#[path = "validate_namespace.rs"]
mod namespace;
#[path = "reject_validation.rs"]
mod reject_validation;
#[path = "vacation_validation.rs"]
mod vacation_validation;

pub(super) fn script(script: &Script) -> Result<(), &'static str> {
    if script
        .requires
        .iter()
        .any(|value| matches!(value, Capability::Unsupported(_)))
    {
        return Err("unsupported sieve require");
    }
    let mut count = 0;
    let fileinto = script
        .requires
        .iter()
        .any(|value| matches!(value, Capability::FileInto));
    let copy = script
        .requires
        .iter()
        .any(|value| matches!(value, Capability::Copy));
    let subaddress = script
        .requires
        .iter()
        .any(|value| matches!(value, Capability::Subaddress));
    let envelope = script
        .requires
        .iter()
        .any(|value| matches!(value, Capability::Envelope));
    let vacation = script
        .requires
        .iter()
        .any(|value| matches!(value, Capability::Vacation | Capability::VacationSeconds));
    let vacation_seconds = script
        .requires
        .iter()
        .any(|value| matches!(value, Capability::VacationSeconds));
    let variables = script
        .requires
        .iter()
        .any(|value| matches!(value, Capability::Variables));
    let mailbox = script
        .requires
        .iter()
        .any(|value| matches!(value, Capability::Mailbox));
    let imap4flags = script
        .requires
        .iter()
        .any(|value| matches!(value, Capability::Imap4Flags));
    let mboxmetadata = script
        .requires
        .iter()
        .any(|value| matches!(value, Capability::MboxMetadata));
    let special_use = script
        .requires
        .iter()
        .any(|value| matches!(value, Capability::SpecialUse));
    let body = script
        .requires
        .iter()
        .any(|value| matches!(value, Capability::Body));
    let reject = script
        .requires
        .iter()
        .any(|value| matches!(value, Capability::Reject));
    let ereject = script
        .requires
        .iter()
        .any(|value| matches!(value, Capability::Ereject));
    let mailboxid = script
        .requires
        .iter()
        .any(|value| matches!(value, Capability::MailboxId));
    let policy = ValidationPolicy {
        fileinto,
        copy,
        subaddress,
        envelope,
        variables,
        mailbox,
        imap4flags,
        mboxmetadata,
        special_use,
        body,
        reject,
        ereject,
        mailboxid,
    };
    commands(&script.commands, 0, &mut count, policy)?;
    reject_validation::rules(&script.commands)?;
    vacation_validation::actions(&script.commands, vacation, vacation_seconds, variables)
}

pub(super) fn validate_expanded_vacation(
    action: &super::ast::VacationAction,
) -> Result<(), &'static str> {
    vacation_validation::validate_expanded(action)
}

#[derive(Clone, Copy)]
struct ValidationPolicy {
    fileinto: bool,
    copy: bool,
    subaddress: bool,
    envelope: bool,
    variables: bool,
    mailbox: bool,
    imap4flags: bool,
    mboxmetadata: bool,
    special_use: bool,
    body: bool,
    reject: bool,
    ereject: bool,
    mailboxid: bool,
}

fn commands(
    items: &[Command],
    depth: usize,
    count: &mut usize,
    policy: ValidationPolicy,
) -> Result<(), &'static str> {
    if depth > 16 {
        return Err("sieve nesting limit exceeded");
    }
    for command in items {
        *count = count.saturating_add(1);
        if *count > 128 {
            return Err("sieve command limit exceeded");
        }
        match command {
            Command::Action(action) => action_valid(action, policy)?,
            Command::If {
                condition,
                then_commands,
                else_commands,
            } => {
                condition_valid(condition, depth, policy)?;
                commands(then_commands, depth.saturating_add(1), count, policy)?;
                commands(else_commands, depth.saturating_add(1), count, policy)?;
            }
        }
    }
    Ok(())
}

/// Проверяет ограничения mailbox и обязательное объявление optional fileinto.
fn action_valid(action: &Action, policy: ValidationPolicy) -> Result<(), &'static str> {
    if policy.variables {
        namespace::action(action)?;
    }
    match action {
        Action::FileInto(_) if !policy.fileinto => Err("fileinto extension must be required"),
        Action::FileInto(target) => {
            if target.copy && !policy.copy {
                return Err("copy extension must be required");
            }
            if target.create && !policy.mailbox {
                return Err("mailbox extension must be required");
            }
            if let Some(attribute) = target.special_use.as_ref() {
                if !policy.special_use {
                    return Err("special-use extension must be required");
                }
                special_use_attribute(attribute, policy.variables)?;
            }
            if let Some(object_id) = target.mailbox_id.as_ref() {
                if !policy.mailboxid {
                    return Err("mailboxid extension must be required");
                }
                if target.special_use.is_some() {
                    return Err("mailboxid is incompatible with special-use");
                }
                mailbox_id_validation::value(object_id, policy.variables)?;
            }
            if let Some(flags) = target.flags.as_ref() {
                if !policy.imap4flags {
                    return Err("imap4flags extension must be required");
                }
                super::flags::FlagSet::parse(flags)?;
            }
            fileinto_target(&target.mailbox)
        }
        Action::RedirectCopy(_) if !policy.copy => Err("copy extension must be required"),
        Action::KeepFlags(flags)
        | Action::SetFlag(flags)
        | Action::AddFlag(flags)
        | Action::RemoveFlag(flags) => {
            if !policy.imap4flags {
                return Err("imap4flags extension must be required");
            }
            super::flags::FlagSet::parse(flags).map(|_| ())
        }
        Action::Redirect(address) | Action::RedirectCopy(address) => {
            redirect_target(address, policy.variables)
        }
        Action::Reject(reason) => {
            if !policy.reject {
                return Err("reject extension must be required");
            }
            reject_reason(reason, policy.variables)
        }
        Action::Ereject(reason) => {
            if !policy.ereject {
                return Err("ereject extension must be required");
            }
            reject_reason(reason, policy.variables)
        }
        Action::Set(_) if !policy.variables => Err("variables extension must be required"),
        Action::Set(action) => {
            super::variables::VariableStore::validate_name(&action.name)
                .map_err(|_| "invalid variables name")?;
            super::variables::VariableStore::validate_modifiers(&action.modifiers)
                .map_err(|_| "conflicting variables modifiers")
        }
        Action::Keep | Action::Discard | Action::Stop | Action::Vacation(_) => Ok(()),
    }
}

/// RFC 5429 reason это UTF-8 string; шаблон с переменной проверяется runtime.
fn reject_reason(value: &[u8], variables: bool) -> Result<(), &'static str> {
    if variables && value.windows(2).any(|marker| marker == b"${") {
        return Ok(());
    }
    std::str::from_utf8(value)
        .map(|_| ())
        .map_err(|_| "invalid sieve reject reason")
}

/// Проверяет mailbox path как UTF-8; бинарные Sieve-строки откладывает runtime.
fn fileinto_target(value: &[u8]) -> Result<(), &'static str> {
    match std::str::from_utf8(value) {
        Ok(name) if safe_name(name) => Ok(()),
        Err(_) => Ok(()),
        _ => Err("unsafe sieve action target"),
    }
}

/// Проверяет annotation literal; шаблон с переменной раскрывается runtime.
fn metadata_annotation(value: &[u8], variables: bool) -> Result<(), &'static str> {
    match std::str::from_utf8(value) {
        Err(_) => Ok(()),
        Ok(name) if variables && name.contains("${") => Ok(()),
        Ok(name) if crate::metadata_entry::valid_entry(name) => Ok(()),
        _ => Err("invalid sieve metadata annotation"),
    }
}

/// Проверяет special-use атрибут; шаблон с переменной раскрывается runtime.
fn special_use_attribute(value: &[u8], variables: bool) -> Result<(), &'static str> {
    match std::str::from_utf8(value) {
        Err(_) => Ok(()),
        Ok(attribute) if variables && attribute.contains("${") => Ok(()),
        Ok(attribute) if crate::special_use::SpecialUse::valid_attribute_syntax(attribute) => {
            Ok(())
        }
        _ => Err("invalid sieve special-use attribute"),
    }
}

/// Проверяет redirect адрес либо оставляет бинарное значение для runtime error.
fn redirect_target(value: &[u8], variables: bool) -> Result<(), &'static str> {
    match std::str::from_utf8(value) {
        Err(_) => Ok(()),
        Ok(address) if variables && address.contains("${") => Ok(()),
        Ok(address) if valid_redirect_address(address) => Ok(()),
        _ => Err("unsafe sieve action target"),
    }
}

/// Проверяет capability, единственность script-wide и адресные параметры.
/// Применяет RFC 5322 mailbox parser и запрещает sieve-address route/group формы.
pub(super) fn valid_redirect_address(value: &str) -> bool {
    if has_route_or_group_syntax(value) {
        return false;
    }
    match crate::mime::envelope_address::parse_value(value) {
        Ok(mailboxes) => mailboxes.len() == 1,
        Err(_) => false,
    }
}

#[derive(Clone, Copy)]
enum RedirectSyntaxState {
    Text,
    Quoted,
    Comment(usize),
    DomainLiteral,
}

/// Отличает запрещённые route/group-разделители от текста в quote/comment/domain.
fn has_route_or_group_syntax(value: &str) -> bool {
    let mut state = RedirectSyntaxState::Text;
    let mut escaped = false;
    for character in value.chars() {
        if escaped {
            escaped = false;
            continue;
        }
        match state {
            RedirectSyntaxState::Text => match character {
                '"' => state = RedirectSyntaxState::Quoted,
                '(' => state = RedirectSyntaxState::Comment(1),
                '[' => state = RedirectSyntaxState::DomainLiteral,
                ':' | ';' => return true,
                _ => {}
            },
            RedirectSyntaxState::Quoted => match character {
                '\\' => escaped = true,
                '"' => state = RedirectSyntaxState::Text,
                _ => {}
            },
            RedirectSyntaxState::Comment(depth) => match character {
                '\\' => escaped = true,
                '(' => state = RedirectSyntaxState::Comment(depth.saturating_add(1)),
                ')' if depth <= 1 => state = RedirectSyntaxState::Text,
                ')' => state = RedirectSyntaxState::Comment(depth.saturating_sub(1)),
                _ => {}
            },
            RedirectSyntaxState::DomainLiteral => match character {
                '\\' => escaped = true,
                ']' => state = RedirectSyntaxState::Text,
                _ => {}
            },
        }
    }
    false
}

fn condition_valid(
    condition: &Condition,
    depth: usize,
    policy: ValidationPolicy,
) -> Result<(), &'static str> {
    if !policy.variables && dynamic::has_string_selector(condition) {
        return Err("variables extension must be required");
    }
    if policy.variables {
        namespace::condition(condition)?;
    }
    if depth > 16 {
        return Err("sieve nesting limit exceeded");
    }
    match condition {
        Condition::Header { names, matcher } => string_match_valid(names.len(), matcher),
        Condition::String { .. } if !policy.variables => {
            Err("variables extension must be required")
        }
        Condition::String { sources, matcher } => {
            if sources.is_empty() {
                return Err("empty sieve string source list");
            }
            string_match_valid(sources.len(), matcher)
        }
        Condition::Address {
            part: AddressPart::User | AddressPart::Detail,
            ..
        } if !policy.subaddress => Err("subaddress extension must be required"),
        Condition::Address { names, matcher, .. } => string_match_valid(names.len(), matcher),
        Condition::Body { transform, matcher } => {
            if !policy.body {
                return Err("body extension must be required");
            }
            if let BodyTransform::Content(types) = transform
                && types.is_empty()
            {
                return Err("empty sieve body content type list");
            }
            matcher_keys_valid(matcher)
        }
        Condition::Envelope { .. } if !policy.envelope => {
            Err("envelope extension must be required")
        }
        Condition::Envelope {
            part: AddressPart::User | AddressPart::Detail,
            ..
        } if !policy.subaddress => Err("subaddress extension must be required"),
        Condition::Envelope { matcher, .. } => matcher_keys_valid(matcher),
        Condition::Exists { names } if names.is_empty() => Err("empty sieve exists list"),
        Condition::Not(value) => condition_valid(value, depth.saturating_add(1), policy),
        Condition::AllOf(values) | Condition::AnyOf(values) if values.is_empty() => {
            Err("empty sieve condition list")
        }
        Condition::AllOf(values) | Condition::AnyOf(values) => values
            .iter()
            .try_for_each(|value| condition_valid(value, depth.saturating_add(1), policy)),
        Condition::MailboxExists(name) if !policy.mailbox => {
            Err("mailbox extension must be required")
        }
        Condition::MailboxExists(name) => fileinto_target(name),
        Condition::MailboxIdExists(identifiers) => {
            if !policy.mailboxid {
                return Err("mailboxid extension must be required");
            }
            mailbox_id_validation::values(identifiers, policy.variables)
        }
        Condition::Metadata {
            mailbox,
            annotation,
            matcher,
        } => {
            if !policy.mboxmetadata {
                return Err("mboxmetadata extension must be required");
            }
            fileinto_target(mailbox)?;
            metadata_annotation(annotation, policy.variables)?;
            matcher_keys_valid(matcher)
        }
        Condition::MetadataExists {
            mailbox,
            annotations,
        } => {
            if !policy.mboxmetadata {
                return Err("mboxmetadata extension must be required");
            }
            fileinto_target(mailbox)?;
            if annotations.is_empty() {
                return Err("empty sieve metadata annotation list");
            }
            annotations
                .iter()
                .try_for_each(|annotation| metadata_annotation(annotation, policy.variables))
        }
        Condition::SpecialUseExists {
            mailbox,
            attributes,
        } => {
            if !policy.special_use {
                return Err("special-use extension must be required");
            }
            if let Some(mailbox) = mailbox {
                fileinto_target(mailbox)?;
            }
            if attributes.is_empty() {
                return Err("empty sieve special-use attribute list");
            }
            attributes
                .iter()
                .try_for_each(|attribute| special_use_attribute(attribute, policy.variables))
        }
        Condition::HasFlag { flags, .. } if !policy.imap4flags => {
            Err("imap4flags extension must be required")
        }
        Condition::HasFlag { flags, .. } => super::flags::FlagSet::parse(flags).map(|_| ()),
        Condition::True | Condition::False | Condition::Exists { .. } | Condition::Size { .. } => {
            Ok(())
        }
    }
}

fn string_match_valid(
    value_count: usize,
    matcher: &super::ast::StringMatch,
) -> Result<(), &'static str> {
    if value_count == 0 {
        return Err("empty sieve string matcher");
    }
    matcher_keys_valid(matcher)
}

/// Строковый comparator обязан иметь хотя бы один key.
fn matcher_keys_valid(matcher: &super::ast::StringMatch) -> Result<(), &'static str> {
    if matcher.keys.is_empty() {
        return Err("empty sieve string matcher");
    }
    Ok(())
}

pub(super) fn safe_name(name: &str) -> bool {
    if name.is_empty() {
        return false;
    }
    name.split('/').all(safe_folder_part)
}

/// Не допускает пустой segment и переходы за пределы mail account.
fn safe_folder_part(part: &str) -> bool {
    !matches!(part, "" | "." | "..")
}
