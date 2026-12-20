//! Parser, validator и executor семантика RFC 5230 vacation action.

use super::{Action, VacationAction, execute, parse};

#[test]
fn vacation_requires_capability_and_parses_typed_parameters() {
    assert!(parse("vacation \"Away\";").is_err());
    let script = parse(
        "require \"vacation\"; vacation :days 14 :subject \"Gone\" :from \"away@test\" :addresses [\"bob@test\", \"bobby@test\"] :mime :handle \"summer\" \"Content-Type: text/plain\r\n\r\nAway\r\n\";",
    )
    .expect("valid vacation script");
    let Some(Action::Vacation(action)) = script.commands.first().and_then(action_of) else {
        panic!("typed vacation action expected");
    };
    assert_eq!(
        action,
        &VacationAction {
            interval: Some(super::VacationInterval::Days(14)),
            subject: Some(b"Gone".to_vec()),
            from: Some(b"away@test".to_vec()),
            addresses: vec![b"bob@test".to_vec(), b"bobby@test".to_vec()],
            mime: true,
            handle: Some(b"summer".to_vec()),
            reason: b"Content-Type: text/plain\r\n\r\nAway\r\n".to_vec(),
        }
    );
}

#[test]
fn vacation_is_single_per_script_including_nested_branches() {
    let duplicate =
        "require \"vacation\"; if true { vacation \"first\"; } else { vacation \"second\"; }";
    assert!(parse(duplicate).is_err());
}

#[test]
fn vacation_preserves_keep_and_coexists_with_discard() {
    let vacation_only = parse("require \"vacation\"; vacation \"Away\";").expect("valid vacation");
    assert!(execute(&vacation_only, &[], 1).expect("keep").keep);

    let script =
        parse("require \"vacation\"; vacation \"Away\"; discard;").expect("valid mixed actions");
    let plan = execute(&script, &[], 1).expect("plan");
    assert!(!plan.keep);
    assert!(plan.discard);
    assert_eq!(plan.vacations.len(), 1);
    assert!(plan.redirects.is_empty());
}

#[test]
fn vacation_rejects_duplicate_parameters_and_invalid_addresses() {
    assert!(parse("require \"vacation\"; vacation :days 1 :days 2 \"Away\";").is_err());
    assert!(parse("require \"vacation\"; vacation :from \"bad address\" \"Away\";").is_err());
    assert!(
        parse("require \"vacation\"; vacation :addresses [\"one@test, two@test\"] \"Away\";")
            .is_err()
    );
}

#[test]
fn response_identity_uses_handle_or_distinct_typed_parameters() {
    let first = parse("require \"vacation\"; vacation :subject \"A\" \"Away\";").expect("first");
    let second = parse("require \"vacation\"; vacation :subject \"B\" \"Away\";").expect("second");
    let first_action = vacation_action(&first);
    let second_action = vacation_action(&second);
    assert_ne!(
        super::response_identity(first_action).expect("identity"),
        super::response_identity(second_action).expect("identity"),
    );
}

#[test]
fn generated_utf8_reply_has_safe_headers_and_decodable_body() {
    let script =
        parse("require \"vacation\"; vacation :subject \"Отсутствую\" \"Вернусь завтра\";")
            .expect("script");
    let headers = vec![
        ("subject".to_owned(), "Original".to_owned()),
        ("message-id".to_owned(), "<one@peer.test>".to_owned()),
    ];
    let response = super::build_vacation_response(
        vacation_action(&script),
        "bob@litterkeep.test",
        "alice@peer.test",
        &headers,
        1_790_000_000,
    )
    .expect("reply");
    assert!(
        response
            .windows(b"Auto-Submitted: auto-replied\r\n".len())
            .any(|part| part == b"Auto-Submitted: auto-replied\r\n")
    );
    assert!(
        response
            .windows(b"In-Reply-To: <one@peer.test>\r\n".len())
            .any(|part| part == b"In-Reply-To: <one@peer.test>\r\n")
    );
    let parsed = crate::mime::header_block::parse(&response).expect("response headers");
    let body = response.get(parsed.body_offset..).expect("body");
    assert_eq!(
        crate::mime::quoted_printable::decode(body).expect("decode"),
        "Вернусь завтра\r\n".as_bytes()
    );
}

#[test]
fn encoded_binary_vacation_reason_is_preserved_in_quoted_printable_body() {
    let script = parse("require [\"vacation\", \"encoded-character\"]; vacation \"${hex:00 FF}\";")
        .expect("binary Sieve reason");
    let response = super::build_vacation_response(
        vacation_action(&script),
        "bob@litterkeep.test",
        "alice@peer.test",
        &[],
        1_790_000_000,
    )
    .expect("binary-safe generated reply");
    let parsed = crate::mime::header_block::parse(&response).expect("reply headers");
    assert!(
        response
            .windows(b"Content-Type: application/octet-stream\r\n".len())
            .any(|part| part == b"Content-Type: application/octet-stream\r\n")
    );
    let body = response.get(parsed.body_offset..).expect("reply body");
    assert_eq!(
        crate::mime::quoted_printable::decode(body),
        Ok(vec![0, 0xff, b'\r', b'\n'])
    );
}

#[test]
fn mime_vacation_accepts_ascii_entity_and_rejects_unsafe_entities() {
    let valid = mime_script(
        "Content-Type: text/plain; charset=UTF-8\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\nOl=E1\r\n",
    );
    assert!(parse(&valid).is_ok(), "{:?}", parse(&valid));
    assert!(
        parse(&mime_script(
            "Bcc: victim@test\r\nContent-Type: text/plain\r\n\r\nhello\r\n"
        ))
        .is_err()
    );
    assert!(
        parse(&mime_script(
            "Content-Type: text/plain\r\nX-Name: café\r\n\r\nhello\r\n"
        ))
        .is_err()
    );
    assert!(parse(&mime_script("Content-Type: text/plain\r\n\r\nпривет\r\n")).is_err());
}

#[test]
fn mime_vacation_accepts_lowercase_rfc2231_filename_escapes() {
    let entity =
        "Content-Type: application/octet-stream; name*=UTF-8''r%c3%a9sum%C3%A9.bin\r\n\r\nx\r\n";

    assert!(parse(&mime_script(entity)).is_ok());
}

#[test]
fn mime_vacation_rejects_malformed_transfer_encoding_and_duplicate_fields() {
    for entity in [
        "Content-Type: text/plain\r\nContent-Transfer-Encoding: base64\r\n\r\n%%%\r\n",
        "Content-Type: text/plain\r\nContent-Transfer-Encoding: base64\r\n\r\naGVsbG8=AAAA\r\n",
        "Content-Type: text/plain\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\nbad=QZ\r\n",
        "Content-Type: text/plain\r\nContent-Transfer-Encoding: 7bit\r\n\r\nhello\u{00e9}\r\n",
        "Content-Type: text/plain\r\nContent-Transfer-Encoding: base64\r\nContent-Transfer-Encoding: 7bit\r\n\r\naGVsbG8=\r\n",
    ] {
        assert!(parse(&mime_script(entity)).is_err(), "accepted {entity:?}");
    }
}

#[test]
fn mime_vacation_parses_ascii_cte_comments_and_rejects_unicode_space() {
    let commented =
        b"Content-Type: text/plain\r\nContent-Transfer-Encoding: (before) base64 (after)\r\n\r\naGVsbG8=\r\n";
    assert!(super::vacation_mime::validate_reason(commented).is_ok());

    let invalid =
        "Content-Type: text/plain\r\nContent-Transfer-Encoding: base64\u{00a0}\r\n\r\naGVsbG8=\r\n";
    assert!(super::vacation_mime::validate_reason(invalid.as_bytes()).is_err());
}

#[test]
fn mime_vacation_requires_one_supported_mime_version() {
    for entity in [
        "MIME-Version: 2.0\r\nContent-Type: text/plain\r\n\r\nbody",
        "MIME-Version: 1.0\r\nMIME-Version: 1.0\r\n\r\nbody",
        "MIME-Version: one\r\n\r\nbody",
        "MIME-Version: 1 . 0\r\n\r\nbody",
        "MIME-Version: 1. 0\r\n\r\nbody",
    ] {
        assert!(
            super::vacation_mime::validate_reason(entity.as_bytes()).is_err(),
            "accepted unsupported version declaration: {entity}"
        );
    }
    let commented =
        b"MIME-Version: (before) 1.(inside)0 (after)\r\nContent-Type: text/plain\r\n\r\nbody";
    assert!(super::vacation_mime::validate_reason(commented).is_ok());
}

#[test]
fn mime_vacation_enforces_wire_line_lengths_and_7bit_octets() {
    let maximum_7bit = format!("Content-Type: text/plain\r\n\r\n{}", "a".repeat(998));
    assert!(super::vacation_mime::validate_reason(maximum_7bit.as_bytes()).is_ok());
    let oversized_7bit = format!("Content-Type: text/plain\r\n\r\n{}", "a".repeat(999));
    assert!(super::vacation_mime::validate_reason(oversized_7bit.as_bytes()).is_err());

    let oversized_base64 = format!(
        "Content-Type: text/plain\r\nContent-Transfer-Encoding: base64\r\n\r\n{}",
        "A".repeat(77)
    );
    assert!(super::vacation_mime::validate_reason(oversized_base64.as_bytes()).is_err());
    let oversized_qp = format!(
        "Content-Type: text/plain\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n{}",
        "A".repeat(77)
    );
    assert!(super::vacation_mime::validate_reason(oversized_qp.as_bytes()).is_err());
    assert!(super::vacation_mime::validate_reason(b"Content-Type: text/plain\r\n\r\nx\0").is_err());
    assert!(
        super::vacation_mime::validate_reason(b"Content-Type: text/plain\r\n\r\nx\ny").is_err()
    );
    assert!(super::vacation_mime::validate_reason(
        b"Content-Type: text/plain\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\nx =\r\n"
    )
    .is_ok());
}

#[test]
fn mime_vacation_rejects_encoded_composite_entities() {
    let encoded = [
        "Content-Type: multipart/mixed; boundary=x\r\nContent-Transfer-Encoding: base64\r\n\r\naGVsbG8=",
        "Content-Type: multipart (note)/related; boundary=\"x(y)\"\r\nContent-Transfer-Encoding: base64\r\n\r\naGVsbG8=",
        "Content-Type: message/partial\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\nhello",
        "Content-Type: multipart/related; boundary=x\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\nhello",
    ];
    for entity in encoded {
        assert!(
            super::vacation_mime::validate_reason(entity.as_bytes()).is_err(),
            "accepted composite transfer encoding: {entity}"
        );
    }

    let valid_multipart = b"Content-Type: multipart/mixed; boundary=x\r\n\r\n--x\r\nContent-Type: text/plain\r\n\r\nbody\r\n--x--\r\n";
    assert!(super::vacation_mime::validate_reason(valid_multipart).is_ok());
    assert!(
        super::vacation_mime::validate_reason(
            b"Content-Type: text/plain\r\nContent-Type: application/octet-stream\r\n\r\nbody"
        )
        .is_err()
    );
}

fn mime_script(entity: &str) -> String {
    format!("require \"vacation\"; vacation :mime \"{entity}\";")
}

#[test]
fn response_policy_suppresses_null_daemon_list_and_automated_messages() {
    let ordinary = vec![("auto-submitted".to_owned(), "no".to_owned())];
    assert!(super::may_respond("alice@peer.test", &ordinary));
    assert!(!super::may_respond("", &[]));
    assert!(!super::may_respond("mailer-daemon@peer.test", &[]));
    assert!(!super::may_respond(
        "alice@peer.test",
        &[("list-id".to_owned(), "<announce.test>".to_owned())],
    ));
    assert!(!super::may_respond(
        "alice@peer.test",
        &[("auto-submitted".to_owned(), "auto-generated".to_owned())],
    ));
}

#[test]
fn vacation_requires_a_personal_header_and_addresses_are_additional() {
    let extra = vec![b"alternate@litterkeep.test".to_vec()];
    let final_recipient = "bob@litterkeep.test";
    assert!(super::personal_message(
        final_recipient,
        &extra,
        &[("to".into(), "bob@litterkeep.test".into())],
    ));
    assert!(super::personal_message(
        final_recipient,
        &extra,
        &[("cc".into(), "alternate@litterkeep.test".into())],
    ));
    assert!(!super::personal_message(
        final_recipient,
        &extra,
        &[("x-recipient".into(), "bob@litterkeep.test".into())],
    ));
    assert!(!super::personal_message(
        final_recipient,
        &extra,
        &[("to".into(), "alice@litterkeep.test".into())],
    ));
    assert!(!super::personal_message(final_recipient, &extra, &[]));
}

fn action_of(command: &super::ast::Command) -> Option<&Action> {
    match command {
        super::ast::Command::Action(action) => Some(action),
        super::ast::Command::If { .. } => None,
    }
}

fn vacation_action(script: &super::Script) -> &VacationAction {
    let Some(Action::Vacation(action)) = script.commands.first().and_then(action_of) else {
        panic!("vacation action expected");
    };
    action
}
