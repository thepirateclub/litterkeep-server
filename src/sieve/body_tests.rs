//! RFC 5173 body: transforms, MIME boundaries, variables и бюджеты.

use super::*;

fn plan(script: &str, raw: &[u8]) -> Result<DeliveryPlan, ExecutionError> {
    let parsed = parse(script).expect("valid body script");
    let mut queries = NoMailboxQueries;
    execute_with_context(&parsed, &[], raw.len(), "", "", Some(raw), &mut queries)
}

fn matched(condition: &str, raw: &[u8]) -> bool {
    let script = format!("require [\"body\"]; if {condition} {{ discard; }}");
    plan(&script, raw).expect("execute").discard
}

fn multipart_message() -> &'static [u8] {
    b"Content-Type: multipart/alternative; boundary=b\r\n\r\npreamble\r\n--b\r\nContent-Type: text/plain; charset=us-ascii\r\n\r\nHello plain\r\n--b\r\nContent-Type: text/html\r\n\r\n<b>Hello html</b>\r\n--b--\r\nepilogue\r\n"
}

#[test]
fn raw_searches_undecoded_body_and_ignores_mime_structure() {
    let raw = b"Content-Type: multipart/mixed; boundary=x\r\n\r\n--x\r\nContent-Type: text/plain\r\nContent-Transfer-Encoding: base64\r\n\r\nc2VjcmV0\r\n--x--\r\n";
    assert!(!matched("body :raw :contains \"secret\"", raw));
    assert!(matched("body :raw :contains \"c2VjcmV0\"", raw));
    assert!(matched(
        "body :raw :contains \"Content-Type: text/plain\"",
        raw
    ));
    assert!(matched("body :raw :contains \"--x\"", raw));
}

#[test]
fn raw_uses_first_empty_line_even_without_strict_rfc_headers() {
    let broken = b"Subject: broken\nX: y\n\nSENTINEL BODY";
    assert!(matched("body :raw :contains \"SENTINEL BODY\"", broken));
    assert!(!matched(
        "body :content \"text\" :contains \"SENTINEL BODY\"",
        broken
    ));
    let header_only = b"Subject: only\r\nX: y";
    assert!(!matched("body :raw :is \"\"", header_only));
    assert!(!matched("body :raw :contains \"only\"", header_only));
    let empty_body = b"Subject: only\r\n\r\n";
    assert!(matched("body :raw :is \"\"", empty_body));
}

#[test]
fn text_decodes_transfer_encoding_and_converts_charset_to_utf8() {
    let raw = b"Content-Type: text/plain; charset=iso-8859-1\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\ncaf=E9 latte";
    assert!(matched("body :text :contains \"café\"", raw));
    assert!(matched("body :contains \"café\"", raw));
    assert!(matched("body :text :contains \"latte\"", raw));
    assert!(!matched("body :raw :contains \"café\"", raw));
    assert!(matched("body :raw :contains \"caf=E9\"", raw));
    let base64 = b"Content-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: base64\r\n\r\nc2VjcmV0";
    assert!(matched("body :text :contains \"secret\"", base64));
}

#[test]
fn content_filters_parts_by_type_and_never_crosses_boundaries() {
    let raw = multipart_message();
    assert!(matched(
        "body :content \"text/plain\" :contains \"Hello plain\"",
        raw
    ));
    assert!(!matched(
        "body :content \"text/plain\" :contains \"Hello html\"",
        raw
    ));
    assert!(matched(
        "body :content \"text/html\" :contains \"<b>Hello\"",
        raw
    ));
    assert!(matched(
        "body :content \"TEXT/PLAIN\" :contains \"Hello\"",
        raw
    ));
    assert!(matched(
        "body :content \"text\" :contains \"Hello html\"",
        raw
    ));
    assert!(!matched(
        "body :content \"text\" :contains \"Hello plainHello html\"",
        raw
    ));
    assert!(matched("body :text :contains \"Hello plain\"", raw));
    assert!(!matched(
        "body :text :contains \"Hello plainHello html\"",
        raw
    ));
    assert!(matched(
        "body :content \"multipart/alternative\" :contains \"preamble\"",
        raw
    ));
    assert!(matched(
        "body :content \"multipart\" :contains \"epilogue\"",
        raw
    ));
    assert!(!matched(
        "body :content \"multipart\" :contains \"Hello plain\"",
        raw
    ));
    assert!(matched("body :content \"\" :contains \"Hello html\"", raw));
    assert!(!matched("body :content \"image/png\" :contains \"\"", raw));
    for spec in ["/text", "text/", "text/plain/extra"] {
        let condition = format!("body :content \"{spec}\" :contains \"Hello\"");
        assert!(!matched(&condition, raw), "invalid spec matched: {spec}");
    }
}

#[test]
fn content_searches_rfc822_header_and_nested_body_separately() {
    let raw = b"Content-Type: message/rfc822\r\n\r\nSubject: nested-header\r\n\r\nnested-body";
    assert!(matched(
        "body :content \"message/rfc822\" :contains \"nested-header\"",
        raw
    ));
    assert!(!matched(
        "body :content \"message/rfc822\" :contains \"nested-body\"",
        raw
    ));
    assert!(matched(
        "body :content \"text/plain\" :contains \"nested-body\"",
        raw
    ));
    assert!(!matched(
        "body :content \"text/plain\" :contains \"nested-header\"",
        raw
    ));
}

#[test]
fn content_decodes_base64_leaf_parts_for_non_text_types() {
    let raw = b"Content-Type: multipart/mixed; boundary=b\r\n\r\n--b\r\nContent-Type: application/octet-stream\r\nContent-Transfer-Encoding: base64\r\n\r\nc2VjcmV0LWJ5dGVz\r\n--b--\r\n";
    assert!(matched(
        "body :content \"application/octet-stream\" :contains \"secret-bytes\"",
        raw
    ));
    assert!(matched(
        "body :content \"application\" :contains \"secret-bytes\"",
        raw
    ));
    assert!(!matched("body :raw :contains \"secret-bytes\"", raw));
}

#[test]
fn body_expands_variables_and_never_sets_match_captures() {
    let raw = b"Content-Type: text/plain\r\n\r\nxxneedlezz";
    let script = "require [\"body\", \"variables\", \"fileinto\"]; set \"kind\" \"text\"; set \"needle\" \"needle\"; if body :content \"${kind}\" :matches \"*${needle}*\" { fileinto \"Matches-${1}\"; }";
    let plan = plan(script, raw).expect("execute");
    assert_eq!(plan.folder_names(), vec!["Matches-"]);
}

#[test]
fn body_accepts_tags_in_any_order_and_honors_comparator() {
    let raw = b"Subject: x\r\n\r\nHello World";
    assert!(matched(
        "body :contains :comparator \"i;octet\" :raw \"Hello\"",
        raw
    ));
    assert!(matched(
        "body :comparator \"i;octet\" :raw :contains \"Hello\"",
        raw
    ));
    assert!(!matched(
        "body :comparator \"i;octet\" :raw :contains \"hello\"",
        raw
    ));
    assert!(matched("body :raw :contains \"hello\"", raw));
    assert!(matched(
        "body :content \"text\" :is :comparator \"i;octet\" \"Hello World\"",
        raw
    ));
    let dynamic = "require [\"body\", \"variables\"]; set \"cmp\" \"i;octet\"; if body :comparator \"${cmp}\" :raw :contains \"hello\" { discard; }";
    assert!(!plan(dynamic, raw).expect("dynamic comparator").discard);
}

#[test]
fn malformed_mime_disables_content_but_not_raw() {
    let raw = b"Content-Type: multipart/mixed\r\n\r\nBODY-SENTINEL";
    assert!(matched("body :raw :contains \"BODY-SENTINEL\"", raw));
    assert!(!matched(
        "body :content \"\" :contains \"BODY-SENTINEL\"",
        raw
    ));
    assert!(!matched("body :text :contains \"BODY-SENTINEL\"", raw));
}

#[test]
fn repeated_body_scans_stop_at_the_execution_budget() {
    let body = "x".repeat(200_000);
    let mut raw = b"Content-Type: text/plain\r\n\r\n".to_vec();
    raw.extend_from_slice(body.as_bytes());
    let conditions = vec!["if body :raw :is \"\" { }"; 50].join(" ");
    let script = format!("require \"body\"; {conditions}");
    let error = plan(&script, &raw).expect_err("scan budget must be enforced");
    assert_eq!(error, ExecutionError::MatcherLimit);
}
