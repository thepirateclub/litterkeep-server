//! Проверки RFC 5429 многострочного SMTP отказа.

use super::line;

#[test]
fn single_line_reason_keeps_smtp_reply_format() {
    assert_eq!(
        line(550, "5.7.1 refused", "fallback"),
        "550 5.7.1 refused\r\n"
    );
    assert_eq!(
        line(550, "", "rejected by policy"),
        "550 rejected by policy\r\n"
    );
}

#[test]
fn multiline_reason_uses_continuation_prefix_until_last_line() {
    assert_eq!(
        line(
            550,
            "5.7.1 first\r\n5.7.1 second\r\n5.7.1 third",
            "fallback"
        ),
        "550-5.7.1 first\r\n550-5.7.1 second\r\n550 5.7.1 third\r\n"
    );
}
