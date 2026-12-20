//! Реализация порядка и преобразований RFC 5229 для set modifiers.

use super::super::ast::VariableModifier;
use super::VariableError;
use std::collections::HashSet;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
enum PrecedenceGroup {
    Case,
    FirstCharacter,
    WildcardQuote,
    Length,
}

impl VariableModifier {
    /// Возвращает приоритет применения из RFC 5229 §4.1.
    fn precedence(self) -> u8 {
        match self {
            Self::Lower | Self::Upper => 40,
            Self::LowerFirst | Self::UpperFirst => 30,
            Self::QuoteWildcard => 20,
            Self::Length => 10,
        }
    }

    /// Разделяет modifiers, конфликтующие на одном уровне приоритета.
    fn group(self) -> PrecedenceGroup {
        match self {
            Self::Lower | Self::Upper => PrecedenceGroup::Case,
            Self::LowerFirst | Self::UpperFirst => PrecedenceGroup::FirstCharacter,
            Self::QuoteWildcard => PrecedenceGroup::WildcardQuote,
            Self::Length => PrecedenceGroup::Length,
        }
    }
}

/// Проверяет конфликты и применяет modifiers в нормативном порядке.
pub(super) fn apply(
    source: &[u8],
    modifiers: &[VariableModifier],
) -> Result<Vec<u8>, VariableError> {
    validate_unique_groups(modifiers)?;
    let mut ordered = modifiers.to_vec();
    ordered.sort_by_key(|modifier| std::cmp::Reverse(modifier.precedence()));
    let mut value = source.to_vec();
    for modifier in ordered {
        value = apply_one(&value, modifier);
    }
    Ok(value)
}

/// RFC 5229 запрещает больше одного modifier-а одной группы precedence.
pub(super) fn validate_unique_groups(modifiers: &[VariableModifier]) -> Result<(), VariableError> {
    let mut groups = HashSet::new();
    for modifier in modifiers {
        if !groups.insert(modifier.group()) {
            return Err(VariableError::InvalidModifiers);
        }
    }
    Ok(())
}

/// Выполняет ровно одно преобразование octet-строки.
fn apply_one(source: &[u8], modifier: VariableModifier) -> Vec<u8> {
    match modifier {
        VariableModifier::Lower => {
            let mut value = source.to_vec();
            value.make_ascii_lowercase();
            value
        }
        VariableModifier::Upper => {
            let mut value = source.to_vec();
            value.make_ascii_uppercase();
            value
        }
        VariableModifier::LowerFirst => first_byte(source, u8::to_ascii_lowercase),
        VariableModifier::UpperFirst => first_byte(source, u8::to_ascii_uppercase),
        VariableModifier::QuoteWildcard => quote_wildcards(source),
        VariableModifier::Length => super::char_count(source).to_string().into_bytes(),
    }
}

/// Меняет регистр только первого ASCII octet, оставляя остальные octets точными.
fn first_byte(source: &[u8], transform: fn(&u8) -> u8) -> Vec<u8> {
    let mut value = source.to_vec();
    if let Some(first) = value.first_mut() {
        *first = transform(first);
    }
    value
}

/// Экранирует все glob metacharacters для последующего Sieve :matches.
fn quote_wildcards(source: &[u8]) -> Vec<u8> {
    let mut result = Vec::with_capacity(source.len());
    for byte in source {
        match byte {
            b'*' | b'?' | b'\\' => result.push(b'\\'),
            _ => {}
        }
        result.push(*byte);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn modifiers_follow_rfc_precedence_instead_of_source_order() {
        let output = apply(
            b"juMBlEd lETteRS",
            &[VariableModifier::UpperFirst, VariableModifier::Lower],
        )
        .expect("distinct modifier levels");

        assert_eq!(output, b"Jumbled letters");
    }

    #[test]
    fn length_counts_unicode_characters_and_case_conversion_is_ascii_only() {
        let output = apply(
            "éA".as_bytes(),
            &[VariableModifier::Upper, VariableModifier::Length],
        )
        .expect("distinct modifier levels");

        assert_eq!(output, b"2");
        assert_eq!(
            apply("éA".as_bytes(), &[VariableModifier::Upper]).expect("valid modifier"),
            "éA".as_bytes()
        );
    }

    #[test]
    fn wildcard_quoting_escapes_star_question_and_backslash() {
        assert_eq!(
            apply(b"a*?\\b", &[VariableModifier::QuoteWildcard]).expect("valid modifier"),
            b"a\\*\\?\\\\b"
        );
    }

    #[test]
    fn binary_octets_survive_modifiers_and_length_counts_invalid_octets() {
        assert_eq!(
            apply(&[0xff, 0x80, b'a'], &[VariableModifier::Upper]).expect("valid modifier"),
            vec![0xff, 0x80, b'A']
        );
        assert_eq!(
            apply(&[0xff, 0x80], &[VariableModifier::Length]).expect("valid modifier"),
            b"2"
        );
    }

    #[test]
    fn same_precedence_modifiers_are_rejected() {
        assert_eq!(
            apply(
                b"value",
                &[VariableModifier::Upper, VariableModifier::Lower]
            ),
            Err(VariableError::InvalidModifiers)
        );
        assert_eq!(
            apply(
                b"value",
                &[VariableModifier::UpperFirst, VariableModifier::LowerFirst]
            ),
            Err(VariableError::InvalidModifiers)
        );
    }
}
