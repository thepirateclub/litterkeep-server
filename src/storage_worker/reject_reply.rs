//! Формирует RFC 5429 SMTP reason с enhanced status code на каждой строке.

use crate::store::RecipientRejection;

/// Замена не-ASCII причины ereject по RFC 5429 §2.1.1.
pub(super) const ASCII_FALLBACK: &str = "message refused by recipient policy";
const ENHANCED_STATUS: &str = "5.7.1";
const MAX_LINE_CHARS: usize = 400;

/// Возвращает reason для Response::DeliveryRefused с CRLF между строками.
pub(super) fn smtp_reason(rejections: &[RecipientRejection]) -> String {
    let Some(first) = rejections.first() else {
        return format!("{ENHANCED_STATUS} {ASCII_FALLBACK}");
    };
    let raw = match (first.extended, first.reason.is_ascii()) {
        (true, false) => ASCII_FALLBACK.to_owned(),
        _ => first.reason.clone(),
    };
    let lines = format_lines(&raw);
    if lines.is_empty() {
        return format!("{ENHANCED_STATUS} {ASCII_FALLBACK}");
    }
    lines.join("\r\n")
}

/// Режет причину на SMTP-строки с пределом длины и без пустых строк.
fn format_lines(raw: &str) -> Vec<String> {
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut chars = raw.chars().peekable();
    while let Some(ch) = chars.next() {
        match ch {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                push_line(&current, &mut lines);
                current.clear();
            }
            '\n' => {
                push_line(&current, &mut lines);
                current.clear();
            }
            '\t' => current.push(' '),
            value if value.is_ascii_graphic() || value == ' ' => current.push(value),
            _ => current.push(' '),
        }
    }
    push_line(&current, &mut lines);
    lines
}

fn push_line(line: &str, output: &mut Vec<String>) {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return;
    }
    let mut chunk = String::new();
    let mut count = 0_usize;
    for ch in trimmed.chars() {
        if count == MAX_LINE_CHARS {
            output.push(format!("{ENHANCED_STATUS} {chunk}"));
            chunk.clear();
            count = 0;
        }
        chunk.push(ch);
        count += 1;
    }
    if !chunk.is_empty() {
        output.push(format!("{ENHANCED_STATUS} {chunk}"));
    }
}
