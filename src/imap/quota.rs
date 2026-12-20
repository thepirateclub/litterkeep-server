//! Грамматика RFC 9208 QUOTA: GETQUOTAROOT, GETQUOTA и SETQUOTA.

use super::Command;
use super::tokenizer::{StringMode, Token};

/// GETQUOTAROOT принимает ровно одно имя mailbox.
pub(super) fn parse_quota_root(
    tokens: &mut impl Iterator<Item = Token>,
    mode: StringMode,
) -> Command {
    let Some(name) = next_text(tokens) else {
        return Command::Unsupported;
    };
    let Some(mailbox) = super::folder::mailbox_with_mode(name, mode) else {
        return Command::Unsupported;
    };
    match tokens.next() {
        None => Command::GetQuotaRoot { mailbox },
        Some(_) => Command::Unsupported,
    }
}

/// GETQUOTA принимает ровно одно имя quota root.
pub(super) fn parse_get_quota(tokens: &mut impl Iterator<Item = Token>) -> Command {
    match (next_text(tokens), tokens.next()) {
        (Some(root), None) => Command::GetQuota { root },
        _ => Command::Unsupported,
    }
}

/// SETQUOTA разбирается целиком, чтобы отказ был типизированным, а не синтаксическим.
pub(super) fn parse_set_quota(tokens: &mut impl Iterator<Item = Token>) -> Command {
    let Some(root) = next_text(tokens) else {
        return Command::Unsupported;
    };
    if !matches!(tokens.next(), Some(Token::ListStart)) {
        return Command::Unsupported;
    }
    let mut depth = 1_usize;
    for token in tokens {
        match token {
            Token::ListStart => depth += 1,
            Token::ListEnd => {
                depth -= 1;
                if depth == 0 {
                    return Command::SetQuota { root };
                }
            }
            _ => {}
        }
    }
    Command::Unsupported
}

fn next_text(tokens: &mut impl Iterator<Item = Token>) -> Option<String> {
    match tokens.next()? {
        Token::Text(value) | Token::Quoted(value) => Some(value),
        Token::Literal(value) => String::from_utf8(value).ok(),
        Token::ListStart | Token::ListEnd => None,
    }
}
