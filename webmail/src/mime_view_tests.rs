use super::*;
fn view(raw: &[u8]) -> MessageView {
    build(raw).expect("view")
}
#[test]
fn plain_text_message_is_decoded_from_quoted_printable() {
    let raw = b"From: Alice <alice@litterkeep.test>\r\nTo: Bob <bob@litterkeep.test>\r\nSubject: =?UTF-8?B?0J/RgNC40LLQtdGC?=\r\nDate: Sun, 20 Dec 2026 10:00:00 +0000\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n=D0=9F=D1=80=D0=B8=D0=B2=D0=B5=D1=82, Bob!";
    let view = view(raw);
    assert_eq!(view.from, "Alice <alice@litterkeep.test>");
    assert_eq!(view.to, "Bob <bob@litterkeep.test>");
    assert_eq!(view.cc, "");
    assert_eq!(view.subject, "Привет");
    assert_eq!(view.date, "Sun, 20 Dec 2026 10:00:00 +0000");
    assert_eq!(view.text.as_deref(), Some("Привет, Bob!"));
    assert_eq!(view.html, None);
    assert!(view.attachments.is_empty());
    assert!(
        view.headers
            .contains(&("subject".to_owned(), "Привет".to_owned()))
    );
}
#[test]
fn multipart_alternative_keeps_text_and_html() {
    let raw = concat!(
        "Subject: Alt\r\nMIME-Version: 1.0\r\nContent-Type: multipart/alternative; boundary=\"b\"\r\n\r\n",
        "--b\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nplain body\r\n",
        "--b\r\nContent-Type: text/html; charset=utf-8\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n<p>=D1=82=D0=B5=D0=BB=D0=BE</p>\r\n--b--\r\n",
    ).as_bytes();
    let view = view(raw);
    assert_eq!(view.text.as_deref(), Some("plain body"));
    assert_eq!(view.html.as_deref(), Some("<p>тело</p>"));
    assert!(view.attachments.is_empty());
}
#[test]
fn attachments_use_imap_sections_and_decoded_names() {
    let raw = concat!(
        "Subject: Files\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=\"m\"\r\n\r\n",
        "--m\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nsee attached\r\n",
        "--m\r\nContent-Type: application/pdf\r\nContent-Transfer-Encoding: base64\r\nContent-Disposition: attachment; filename*=UTF-8''%D0%BE%D1%82%D1%87%D1%91%D1%82.pdf\r\n\r\nJVBERi0xLjQK\r\n",
        "--m\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Disposition: attachment; filename=\"notes.txt\"\r\n\r\nnotes\r\n--m--\r\n",
    ).as_bytes();
    let view = view(raw);
    assert_eq!(view.text.as_deref(), Some("see attached"));
    let expected = vec![
        Attachment {
            section: "2".to_owned(),
            filename: "отчёт.pdf".to_owned(),
            media_type: "application/pdf".to_owned(),
            size: Some(9),
        },
        Attachment {
            section: "3".to_owned(),
            filename: "notes.txt".to_owned(),
            media_type: "text/plain".to_owned(),
            size: Some(5),
        },
    ];
    assert_eq!(view.attachments, expected);
}
#[test]
fn attachment_body_is_decoded_for_a_known_section() {
    let raw = concat!(
        "Subject: Files\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=\"m\"\r\n\r\n",
        "--m\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nsee attached\r\n",
        "--m\r\nContent-Type: application/pdf\r\nContent-Transfer-Encoding: base64\r\nContent-Disposition: attachment; filename=\"report.pdf\"\r\n\r\nJVBERi0xLjQK\r\n",
        "--m\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Disposition: attachment; filename=\"notes.txt\"\r\n\r\nnotes\r\n--m--\r\n",
    )
    .as_bytes();
    assert_eq!(
        attachment_body(raw, "2").expect("body"),
        Some(b"%PDF-1.4\n".to_vec())
    );
    assert_eq!(
        attachment_body(raw, "3").expect("body"),
        Some(b"notes".to_vec())
    );
    assert_eq!(attachment_body(raw, "9").expect("missing"), None);
    assert!(matches!(
        attachment_body(b"no header separator", "1"),
        Err(ViewError::Parse(_))
    ));
}

#[test]
fn malformed_message_is_a_parse_error() {
    assert!(matches!(
        build(b"no header separator"),
        Err(ViewError::Parse(_))
    ));
}
