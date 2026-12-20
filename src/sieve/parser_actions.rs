//! Grammar Sieve delivery actions и их optional tagged arguments.

use super::super::ast::{Action, FileIntoAction};
use super::super::keywords::{CopyTag, FileIntoTag, KeepTag};
use super::super::lexer::Token;
use super::super::parser_values::{octet_string_list, one_octet_string};
use std::collections::VecDeque;

#[path = "parser_vacation.rs"]
mod vacation_action;
#[path = "parser_variables.rs"]
mod variables_action;

/// Разбирает tagged arguments `fileinto` перед обязательным mailbox string.
pub(super) fn fileinto(input: &mut VecDeque<Token>) -> Result<Action, &'static str> {
    let mut action = FileIntoAction {
        mailbox: Vec::new(),
        special_use: None,
        mailbox_id: None,
        copy: false,
        create: false,
        flags: None,
    };
    while let Some(Token::Atom(tag)) = input.front() {
        match FileIntoTag::parse(tag) {
            FileIntoTag::Copy => {
                if action.copy {
                    return Err("duplicate sieve fileinto tag");
                }
                let _ = input.pop_front();
                action.copy = true;
            }
            FileIntoTag::Create => {
                if action.create {
                    return Err("duplicate sieve fileinto tag");
                }
                let _ = input.pop_front();
                action.create = true;
            }
            FileIntoTag::Flags => {
                if action.flags.is_some() {
                    return Err("duplicate sieve fileinto tag");
                }
                let _ = input.pop_front();
                action.flags = Some(octet_string_list(input)?);
            }
            FileIntoTag::SpecialUse => {
                if action.special_use.is_some() {
                    return Err("duplicate sieve fileinto tag");
                }
                let _ = input.pop_front();
                action.special_use = Some(one_octet_string(input)?);
            }
            FileIntoTag::MailboxId => {
                if action.mailbox_id.is_some() {
                    return Err("duplicate sieve fileinto tag");
                }
                let _ = input.pop_front();
                action.mailbox_id = Some(one_octet_string(input)?);
            }
            FileIntoTag::Unknown if tag.starts_with(':') => {
                return Err("unsupported sieve fileinto tag");
            }
            FileIntoTag::Unknown => break,
        }
    }
    action.mailbox = one_octet_string(input)?;
    Ok(Action::FileInto(action))
}

/// Разбирает `keep` и его единственный RFC 5232 `:flags` аргумент.
pub(super) fn keep(input: &mut VecDeque<Token>) -> Result<Action, &'static str> {
    match input.front() {
        Some(Token::Atom(tag)) if KeepTag::parse(tag) == KeepTag::Flags => {
            let _ = input.pop_front();
            Ok(Action::KeepFlags(octet_string_list(input)?))
        }
        Some(Token::Atom(tag)) if tag.starts_with(':') => Err("unsupported sieve keep tag"),
        _ => Ok(Action::Keep),
    }
}

/// Разбирает flag-list одного из RFC 5232 flag actions.
pub(super) fn flag_action(
    input: &mut VecDeque<Token>,
    make: fn(Vec<Vec<u8>>) -> Action,
) -> Result<Action, &'static str> {
    if let Some(Token::Atom(tag)) = input.front()
        && tag.starts_with(':')
    {
        return Err("unsupported sieve flag action tag");
    }
    Ok(make(octet_string_list(input)?))
}

/// Разбирает RFC 3894 `redirect :copy`, сохраняя implicit keep.
pub(super) fn redirect(input: &mut VecDeque<Token>) -> Result<Action, &'static str> {
    match input.front() {
        Some(Token::Atom(tag)) if CopyTag::parse(tag) == CopyTag::Copy => {
            let _ = input.pop_front();
            Ok(Action::RedirectCopy(one_octet_string(input)?))
        }
        _ => Ok(Action::Redirect(one_octet_string(input)?)),
    }
}

/// Делегирует разбор RFC 5230 опций отдельной grammar-функции.
pub(super) fn vacation(input: &mut VecDeque<Token>) -> Result<Action, &'static str> {
    vacation_action::parse(input)
}

/// Разбирает RFC 5429 reject/ereject reason без tagged arguments.
pub(super) fn reject(input: &mut VecDeque<Token>) -> Result<Vec<u8>, &'static str> {
    one_octet_string(input)
}

/// Делегирует grammar RFC 5229 с shared modifier enum.
pub(super) fn set(input: &mut VecDeque<Token>) -> Result<Action, &'static str> {
    variables_action::parse_set(input)
}
