//! Проверки mode-aware кодирования mailbox имён в quoted IMAP responses.

use super::quote;
use crate::imap::tokenizer::StringMode;

/// UTF-8 mode сохраняет Unicode, а legacy использует modified UTF-7.
#[test]
fn quote_uses_the_session_string_mode() {
    assert_eq!(quote("旅行", StringMode::Utf8Accept), "\"旅行\"");
    assert_eq!(quote("旅行", StringMode::Legacy), "\"&ZcWITA-\"");
}

/// Оба режима одинаково экранируют синтаксис quoted-string.
#[test]
fn quote_escapes_protocol_delimiters_in_both_modes() {
    for mode in [StringMode::Legacy, StringMode::Utf8Accept] {
        assert_eq!(quote("a\\b\"c", mode), "\"a\\\\b\\\"c\"");
    }
}

/// OLDNAME передаёт исходное написание без NFC-нормализации.
#[test]
fn quote_verbatim_keeps_denormalized_input() {
    assert_eq!(
        super::quote_verbatim("cafe\u{0301}\"\\"),
        "\"cafe\u{0301}\\\"\\\\\""
    );
}

/// OLDNAME добавляется только после ENABLE IMAP4rev2.
#[test]
fn oldname_item_is_gated_by_rev2() {
    assert_eq!(
        super::oldname_item(true, Some("cafe\u{0301}")),
        " (\"OLDNAME\" (\"cafe\u{0301}\"))"
    );
    assert_eq!(super::oldname_item(false, Some("cafe\u{0301}")), "");
    assert_eq!(super::oldname_item(true, None), "");
}
