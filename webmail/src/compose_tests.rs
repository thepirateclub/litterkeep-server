use super::*;
use litterkeep_server::mime::disposition::DispositionKind;
use litterkeep_server::mime::encoded_word;
use litterkeep_server::mime::parameters::MediaType;
use litterkeep_server::mime::tree;
fn outgoing() -> Outgoing {
    Outgoing {
        from: "alice@litterkeep.test".to_owned(),
        to: vec!["bob@litterkeep.test".to_owned()],
        cc: Vec::new(),
        bcc: vec!["hidden@litterkeep.test".to_owned()],
        subject: "Hello Bob".to_owned(),
        text: "Hi!\nBye".to_owned(),
        in_reply_to: Some("<one@litterkeep.test>".to_owned()),
        references: vec!["<zero@litterkeep.test>".to_owned()],
        attachments: Vec::new(),
    }
}
#[test]
fn plain_message_has_headers_and_quoted_printable_body() {
    let raw = build(&outgoing(), "seed").expect("build");
    let text = String::from_utf8(raw.clone()).expect("ascii");
    assert!(text.starts_with(
        "From: alice@litterkeep.test\r\nTo: bob@litterkeep.test\r\nSubject: Hello Bob\r\nDate: "
    ));
    assert!(text.contains("\r\nIn-Reply-To: <one@litterkeep.test>\r\nReferences: <zero@litterkeep.test>\r\nMIME-Version: 1.0\r\n"));
    assert!(text.contains("Content-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\nHi!\r\nBye"));
    assert!(!text.contains("hidden@litterkeep.test") && !text.contains("Bcc:"));
    let entity = tree::parse(&raw).expect("mime");
    assert_eq!(entity.media_type, MediaType::TextPlain);
    assert_eq!(entity.decoded_body(&raw).expect("body"), b"Hi!\r\nBye");
}
#[test]
fn cyrillic_subject_uses_rfc2047_and_body_stays_seven_bit() {
    let mut message = outgoing();
    message.subject = "Привет, Боб!".to_owned();
    message.text = "Здравствуй!\nЭто тест.".to_owned();
    let raw = build(&message, "seed").expect("build");
    assert!(raw.is_ascii());
    let entity = tree::parse(&raw).expect("mime");
    let subject = entity
        .headers
        .iter()
        .find(|field| field.name == "subject")
        .expect("subject");
    let encoded = std::str::from_utf8(&subject.value).expect("ascii");
    assert!(encoded.starts_with("=?UTF-8?B?"));
    assert_eq!(
        encoded_word::decode_header(encoded).expect("decode"),
        "Привет, Боб!"
    );
    assert_eq!(
        entity.decoded_body(&raw).expect("body"),
        "Здравствуй!\r\nЭто тест.".as_bytes()
    );
}
#[test]
fn attachments_become_base64_parts() {
    let mut message = outgoing();
    message.text = "see attached".to_owned();
    message.cc = vec!["carol@litterkeep.test".to_owned()];
    message.attachments = vec![
        OutgoingAttachment {
            filename: "отчёт.pdf".to_owned(),
            media_type: "application/pdf".to_owned(),
            bytes: b"%PDF-1.4\n".to_vec(),
        },
        OutgoingAttachment {
            filename: "a.txt".to_owned(),
            media_type: "text/plain".to_owned(),
            bytes: vec![b'x'; 90],
        },
    ];
    let raw = build(&message, "seed-1").expect("build");
    let text = String::from_utf8(raw.clone()).expect("ascii");
    assert!(text.contains("Cc: carol@litterkeep.test\r\n"));
    assert!(text.contains("Content-Type: multipart/mixed; boundary=\"----litterkeep-seed-1\"\r\n"));
    assert!(text.contains(
        "Content-Disposition: attachment; filename*=UTF-8''%D0%BE%D1%82%D1%87%D1%91%D1%82.pdf\r\n"
    ));
    assert!(text.contains("Content-Disposition: attachment; filename=\"a.txt\"\r\n"));
    let encoded = encode_base64(&[b'x'; 90]);
    assert!(text.contains(&format!("{}\r\n{}\r\n", &encoded[..76], &encoded[76..])));
    let entity = tree::parse(&raw).expect("mime");
    assert_eq!(entity.media_type, MediaType::MultipartMixed);
    assert_eq!(entity.children.len(), 3);
    let pdf = entity.children.get(1).expect("pdf");
    let disposition = pdf.disposition.as_ref().expect("disposition");
    assert_eq!(disposition.kind, DispositionKind::Attachment);
    assert_eq!(
        disposition.parameters.get("filename").map(String::as_str),
        Some("отчёт.pdf")
    );
    assert_eq!(pdf.decoded_body(&raw).expect("pdf bytes"), b"%PDF-1.4\n");
    assert_eq!(
        entity
            .children
            .first()
            .and_then(|part| part.decoded_body(&raw).ok()),
        Some(b"see attached".to_vec())
    );
    assert_eq!(
        entity
            .children
            .get(2)
            .and_then(|part| part.decoded_body(&raw).ok()),
        Some(vec![b'x'; 90])
    );
}
#[test]
fn header_injection_and_missing_recipients_are_rejected() {
    let mut injected = outgoing();
    injected.subject = "hi\r\nBcc: evil@litterkeep.test".to_owned();
    assert_eq!(
        build(&injected, "seed"),
        Err(ComposeError::InvalidHeader("Subject"))
    );
    let mut empty = outgoing();
    empty.to.clear();
    empty.bcc.clear();
    assert_eq!(build(&empty, "seed"), Err(ComposeError::NoRecipients));
    let draft = String::from_utf8(build_draft(&empty, "seed").expect("draft")).expect("ascii");
    assert!(draft.starts_with("From: alice@litterkeep.test\r\nSubject: Hello Bob\r\n"));
    let mut bad_type = outgoing();
    bad_type.attachments = vec![OutgoingAttachment {
        filename: "a.txt".to_owned(),
        media_type: "text/plain\r\nX".to_owned(),
        bytes: Vec::new(),
    }];
    assert_eq!(
        build(&bad_type, "seed"),
        Err(ComposeError::InvalidHeader("Content-Type"))
    );
}
#[test]
fn long_ascii_subject_and_recipients_are_folded_below_the_line_limit() {
    let subject = vec!["word"; 300].join(" ");
    assert!(subject.len() > MAX_HEADER_LINE);
    let recipients: Vec<String> = (0..80)
        .map(|index| format!("user{index}@litterkeep.test"))
        .collect();
    let mut message = outgoing();
    message.subject = subject.clone();
    message.to = recipients.clone();
    let raw = build(&message, "seed").expect("build");
    assert!(
        raw.split(|byte| *byte == b'\n')
            .all(|line| line.len() <= MAX_HEADER_LINE + 1),
        "a line above the RFC 5322 limit"
    );
    let entity = tree::parse(&raw).expect("mime");
    let subject_field = entity
        .headers
        .iter()
        .find(|field| field.name == "subject")
        .expect("subject");
    assert_eq!(subject_field.value, subject.as_bytes());
    let to_field = entity
        .headers
        .iter()
        .find(|field| field.name == "to")
        .expect("to");
    assert_eq!(to_field.value, recipients.join(", ").as_bytes());
    assert!(String::from_utf8(raw).expect("ascii").contains("\r\n "));
}
#[test]
fn unfoldable_long_ascii_headers_are_rejected() {
    let mut long_subject = outgoing();
    long_subject.subject = "a".repeat(1200);
    assert_eq!(
        build(&long_subject, "seed"),
        Err(ComposeError::InvalidHeader("Subject"))
    );
    let mut long_recipient = outgoing();
    long_recipient.to = vec![format!("{}@litterkeep.test", "b".repeat(1200))];
    assert_eq!(
        build(&long_recipient, "seed"),
        Err(ComposeError::InvalidHeader("To"))
    );
}
#[test]
fn rfc5322_date_formats_known_epochs() {
    assert_eq!(rfc5322_date(0), "Thu, 1 Jan 1970 00:00:00 +0000");
    assert_eq!(
        rfc5322_date(1_797_760_800),
        "Sun, 20 Dec 2026 10:00:00 +0000"
    );
}
