//! Проверки octet store, expansion и bounded-правил RFC 5229 Variables.

use super::{
    MAX_VARIABLE_VALUE_CHARS, MAX_VARIABLES, VariableError, VariableModifier, VariableStore,
};

#[test]
fn names_are_ascii_case_insensitive_and_scoped_to_store() {
    let mut first = VariableStore::default();
    let second = VariableStore::default();
    first.set("Folder", b"Invoices").expect("valid name");

    assert_eq!(first.get("FOLDER"), Some(b"Invoices".as_slice()));
    assert_eq!(second.get("folder"), None);
}

#[test]
fn expansion_is_single_pass_and_unknown_reference_is_empty() {
    let mut store = VariableStore::default();
    store.set("word", b"${missing}").expect("valid name");

    assert_eq!(
        store.expand(b"${WORD}/${other}", &[]).expect("bounded"),
        b"${missing}/".to_vec()
    );
}

#[test]
fn malformed_reference_stays_literal_and_nested_valid_reference_expands() {
    let mut store = VariableStore::default();
    store.set("company", b"ACME").expect("valid name");

    assert_eq!(
        store
            .expand(b"${doh!} ${foo.bar!} ${BAD${Company}", &[])
            .expect("bounded"),
        b"${doh!} ${foo.bar!} ${BADACME".to_vec()
    );
}

#[test]
fn numeric_references_allow_leading_zeroes_and_out_of_range_is_empty() {
    let store = VariableStore::default();
    let captures = vec![b"whole".to_vec(), b"list".to_vec()];

    assert_eq!(
        store
            .expand(b"${0}:${1}:${01}:${9}", &captures)
            .expect("bounded"),
        b"whole:list:list:".to_vec()
    );
    assert_eq!(
        store.expand(b"${10}:${999999}", &captures),
        Ok(b":".to_vec())
    );
    assert_eq!(
        store.expand(b"${999999999999999999999999}", &captures),
        Err(VariableError::InvalidIndex)
    );
    assert_eq!(
        store.expand(b"${vendor.value}", &captures),
        Err(VariableError::UnsupportedNamespace)
    );
}

#[test]
fn expansion_rejects_output_above_the_explicit_runtime_budget() {
    let mut store = VariableStore::default();
    store
        .set("wide", "x".repeat(MAX_VARIABLE_VALUE_CHARS).as_bytes())
        .expect("valid name");
    let source = "${wide}".repeat(17);

    assert_eq!(
        store.expand(source.as_bytes(), &[]),
        Err(VariableError::ExpansionLimit)
    );
}

#[test]
fn store_enforces_name_and_count_limits_and_truncates_by_unicode_character() {
    let mut store = VariableStore::default();
    assert_eq!(store.set("9bad", b"x"), Err(VariableError::InvalidName));
    let long_value = "я".repeat(MAX_VARIABLE_VALUE_CHARS + 3);
    store.set("v0", long_value.as_bytes()).expect("valid name");
    let stored = store.get("V0").expect("stored value");
    assert_eq!(stated_char_count(stored), 4_000);
    for number in 1..MAX_VARIABLES {
        store
            .set(&format!("v{number}"), b"x")
            .expect("within variable limit");
    }
    assert_eq!(
        store.set("overflow", b"x"),
        Err(VariableError::TooManyVariables)
    );
}

#[test]
fn set_modified_applies_case_and_unicode_length_before_storage() {
    let mut store = VariableStore::default();
    store
        .set_modified(
            "summary",
            "Jumbled É".as_bytes(),
            &[VariableModifier::Lower, VariableModifier::Length],
        )
        .expect("valid variable and modifiers");

    assert_eq!(store.get("SUMMARY"), Some(b"9".as_slice()));
}

/// RFC 5229 раскрывает текущее значение до применения set modifiers.
#[test]
fn set_expanded_uses_current_values_captures_then_modifies_once() {
    let mut store = VariableStore::default();
    store
        .set("greeting", b"juMBlEd lETteRS")
        .expect("valid name");
    let captures = vec![b"unused".to_vec(), b"*".to_vec()];

    store
        .set_expanded(
            "result",
            b"${greeting} ${1}",
            &captures,
            &[
                VariableModifier::UpperFirst,
                VariableModifier::Lower,
                VariableModifier::QuoteWildcard,
            ],
        )
        .expect("expand before modifiers");

    assert_eq!(store.get("result"), Some(b"Jumbled letters \\*".as_slice()));
}

/// Произвольные octets проходят store и expansion без UTF-8 замены.
#[test]
fn binary_octets_expand_without_lossy_utf8_and_malformed_ref_is_literal() {
    let mut store = VariableStore::default();
    store.set("raw", &[0xff, 0x80]).expect("binary value");

    assert_eq!(
        store.expand(b"AZ", &[]).expect("literal copy"),
        b"AZ".to_vec()
    );
    let mut source = b"A".to_vec();
    source.extend_from_slice(b"${raw}Z");
    assert_eq!(
        store.expand(&source, &[]).expect("binary expansion"),
        vec![b'A', 0xff, 0x80, b'Z']
    );
    let malformed = [b'$', b'{', 0xff, b'}'];
    assert_eq!(
        store.expand(&malformed, &[]).expect("malformed literal"),
        malformed.to_vec()
    );
}

/// Хранилище ограничивает двоичное значение 4000 символами без потери octet.
#[test]
fn binary_value_is_truncated_by_character_budget_without_splitting_utf8() {
    let mut store = VariableStore::default();
    let mut value = vec![0xff; MAX_VARIABLE_VALUE_CHARS + 5];
    value.extend_from_slice("é".as_bytes());
    store.set("raw", &value).expect("valid name");
    assert_eq!(
        store.get("raw").map(<[u8]>::len),
        Some(MAX_VARIABLE_VALUE_CHARS)
    );
}

fn stated_char_count(value: &[u8]) -> usize {
    std::str::from_utf8(value)
        .expect("unicode value")
        .chars()
        .count()
}
