//! Грамматика RFC 5464 METADATA: GETMETADATA и SETMETADATA без options.

use super::Command;
use super::tokenizer::{StringMode, Token};

/// GETMETADATA принимает mailbox и непустой список entry.
pub(super) fn parse_get(tokens: &mut impl Iterator<Item = Token>, mode: StringMode) -> Command {
    let Some(name) = next_text(tokens) else {
        return Command::Unsupported;
    };
    let Some(mailbox) = super::folder::mailbox_with_mode(name, mode) else {
        return Command::Unsupported;
    };
    if !matches!(tokens.next(), Some(Token::ListStart)) {
        return Command::Unsupported;
    }
    let mut entries = Vec::new();
    loop {
        match tokens.next() {
            Some(Token::Text(value)) | Some(Token::Quoted(value)) => entries.push(value),
            Some(Token::Literal(value)) => match String::from_utf8(value) {
                Ok(value) => entries.push(value),
                Err(_) => return Command::Unsupported,
            },
            Some(Token::ListEnd) => break,
            Some(Token::ListStart) | None => return Command::Unsupported,
        }
    }
    match (entries.is_empty(), tokens.next()) {
        (false, None) => Command::GetMetadata { mailbox, entries },
        _ => Command::Unsupported,
    }
}

/// SETMETADATA принимает пары entry и nstring; NIL означает удаление.
pub(super) fn parse_set(tokens: &mut impl Iterator<Item = Token>, mode: StringMode) -> Command {
    let Some(name) = next_text(tokens) else {
        return Command::Unsupported;
    };
    let Some(mailbox) = super::folder::mailbox_with_mode(name, mode) else {
        return Command::Unsupported;
    };
    if !matches!(tokens.next(), Some(Token::ListStart)) {
        return Command::Unsupported;
    }
    let mut changes = Vec::new();
    loop {
        let entry = match tokens.next() {
            Some(Token::Text(value)) | Some(Token::Quoted(value)) => value,
            Some(Token::Literal(value)) => match String::from_utf8(value) {
                Ok(value) => value,
                Err(_) => return Command::Unsupported,
            },
            Some(Token::ListEnd) => break,
            Some(Token::ListStart) | None => return Command::Unsupported,
        };
        let value = match tokens.next() {
            Some(Token::Quoted(value)) => Some(value.into_bytes()),
            Some(Token::Literal(value)) => Some(value),
            Some(Token::Text(value)) if value.eq_ignore_ascii_case("NIL") => None,
            Some(_) | None => return Command::Unsupported,
        };
        changes.push((entry, value));
    }
    match (changes.is_empty(), tokens.next()) {
        (false, None) => Command::SetMetadata { mailbox, changes },
        _ => Command::Unsupported,
    }
}

fn next_text(tokens: &mut impl Iterator<Item = Token>) -> Option<String> {
    match tokens.next()? {
        Token::Text(value) | Token::Quoted(value) => Some(value),
        Token::Literal(value) => String::from_utf8(value).ok(),
        Token::ListStart | Token::ListEnd => None,
    }
}
