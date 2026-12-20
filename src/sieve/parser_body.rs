//! Грамматика RFC 5173 body test с match-tags и transform в любом порядке.

use super::super::ast::{BodyTransform, Condition, StringMatch};
use super::super::keywords::BodyTag;
use super::super::lexer::Token;
use super::super::parser_values::octet_string_list;
use super::MatchOptions;
use std::collections::VecDeque;

/// Разбирает необязательные transform и match-tags до key-list.
pub(super) fn parse(input: &mut VecDeque<Token>) -> Result<Condition, &'static str> {
    let mut options = MatchOptions::new();
    let mut transform: Option<BodyTransform> = None;
    while let Some(Token::Atom(tag)) = input.front() {
        let body_tag = BodyTag::parse(tag);
        let colon_tag = tag.starts_with(':');
        match body_tag {
            BodyTag::Raw => {
                let _ = input.pop_front();
                set_transform(&mut transform, BodyTransform::Raw)?;
            }
            BodyTag::Text => {
                let _ = input.pop_front();
                set_transform(&mut transform, BodyTransform::Text)?;
            }
            BodyTag::Content => {
                let _ = input.pop_front();
                let types = octet_string_list(input)?;
                set_transform(&mut transform, BodyTransform::Content(types))?;
            }
            BodyTag::Unknown => {
                if options.parse_tag(input)? {
                    continue;
                }
                if colon_tag {
                    return Err("unsupported sieve body tag");
                }
                break;
            }
        }
    }
    let (match_type, comparator) = options.finish();
    Ok(Condition::Body {
        transform: transform.unwrap_or(BodyTransform::Text),
        matcher: StringMatch {
            match_type,
            comparator,
            keys: octet_string_list(input)?,
        },
    })
}

/// Запрещает повторный неоднозначный BODY-TRANSFORM.
fn set_transform(
    slot: &mut Option<BodyTransform>,
    value: BodyTransform,
) -> Result<(), &'static str> {
    match slot.replace(value) {
        Some(_) => Err("duplicate sieve body transform"),
        None => Ok(()),
    }
}
