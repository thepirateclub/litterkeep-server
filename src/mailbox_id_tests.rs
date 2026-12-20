//! RFC 8474 objectid: синтаксис и генерация MAILBOXID папки.

use super::*;

#[test]
fn valid_accepts_rfc_objectid_alphabet_and_rejects_others() {
    assert!(valid("M1"));
    assert!(valid("M626f62_1"));
    assert!(valid("abc-DEF_09"));
    assert!(valid(&"a".repeat(MAX_LENGTH)));
    for invalid in ["", "a b", "a.b", "a/b", "отказ", "a=b"] {
        assert!(!valid(invalid), "accepted invalid objectid: {invalid}");
    }
    assert!(!valid(&"a".repeat(MAX_LENGTH + 1)));
}

#[test]
fn generated_mailboxid_is_stable_unique_and_safe() {
    let first = for_folder("bob", 1);
    assert_eq!(first, for_folder("bob", 1));
    assert_eq!(first, "M626f62_1");
    assert_ne!(first, for_folder("bob", 2));
    assert_ne!(first, for_folder("alice", 1));
    assert_eq!(for_folder("Проекты", 1), for_folder("Проекты", 1));
    assert_ne!(for_folder("Проекты", 1), for_folder("проекты", 1));
    for value in [first, for_folder("Проекты", u64::MAX)] {
        assert!(valid(&value), "generated invalid objectid: {value}");
        assert!(value.starts_with('M'));
    }
    let longest = for_folder(&"a".repeat(64), u64::MAX);
    assert!(longest.len() <= MAX_LENGTH, "length {}", longest.len());
    assert!(valid(&longest));
}
