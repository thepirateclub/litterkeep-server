//! Проверки RFC 5429 форматирования SMTP reason.

use super::reject_reply::{ASCII_FALLBACK, smtp_reason};
use crate::store::RecipientRejection;

fn rejection(reason: &str, extended: bool) -> RecipientRejection {
    RecipientRejection {
        recipient_index: 0,
        reason: reason.to_owned(),
        extended,
    }
}

#[test]
fn ascii_reject_reason_gets_enhanced_status_and_multiline_prefixes() {
    let reason = smtp_reason(&[rejection("first line\r\nsecond line", false)]);
    assert_eq!(reason, "5.7.1 first line\r\n5.7.1 second line");
}

#[test]
fn ereject_replaces_non_ascii_reason_with_ascii_fallback() {
    let reason = smtp_reason(&[rejection("отказ", true)]);
    assert_eq!(reason, format!("5.7.1 {ASCII_FALLBACK}"));
}

#[test]
fn ereject_ascii_reason_is_preserved() {
    let reason = smtp_reason(&[rejection("no spam here", true)]);
    assert_eq!(reason, "5.7.1 no spam here");
}

#[test]
fn control_characters_are_stripped_and_long_lines_split() {
    let long = "a".repeat(450);
    let reason = smtp_reason(&[rejection(&format!("\u{0007}{long}"), false)]);
    let lines: Vec<&str> = reason.split("\r\n").collect();
    assert_eq!(lines.len(), 2);
    assert!(lines.iter().all(|line| line.starts_with("5.7.1 ")));
    assert!(lines.iter().all(|line| line.len() <= 406));
}

#[test]
fn empty_reject_list_and_blank_reason_use_ascii_fallback() {
    assert_eq!(smtp_reason(&[]), format!("5.7.1 {ASCII_FALLBACK}"));
    assert_eq!(
        smtp_reason(&[rejection(" \r\n", false)]),
        format!("5.7.1 {ASCII_FALLBACK}")
    );
}
