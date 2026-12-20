use crate::imap::ImapError;
use crate::imap::peer_support::client_with;

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).expect("utf8")
}

#[test]
fn search_uids_sends_partial_request_and_parses_uids() {
    let script = concat!(
        "* ESEARCH (TAG \"W2\") UID PARTIAL (-50:-1 10,11,12) COUNT 3\r\n",
        "W2 OK SEARCH completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let page = client.search_uids("ALL", 0, 50).expect("search");
    assert_eq!(page.uids, vec![10, 11, 12]);
    assert_eq!(page.total, 3);
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!(
            "W1 CAPABILITY\r\n",
            "W2 UID SEARCH RETURN (PARTIAL -50:-1 COUNT) ALL\r\n",
        )
    );
}

#[test]
fn search_uids_expands_ranges_from_second_page() {
    let script = concat!(
        "* ESEARCH (TAG \"W2\") UID PARTIAL (-100:-51 60:62,70) COUNT 40\r\n",
        "W2 OK SEARCH completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let page = client.search_uids("UNSEEN", 50, 50).expect("search");
    assert_eq!(page.uids, vec![60, 61, 62, 70]);
    assert_eq!(page.total, 40);
    drop(client);
    let received = text(handle.join().expect("thread"));
    assert!(
        received.contains("W2 UID SEARCH RETURN (PARTIAL -100:-51 COUNT) UNSEEN\r\n"),
        "{received}"
    );
}

#[test]
fn search_uids_handles_nil_and_zero_count() {
    let script = concat!(
        "* ESEARCH (TAG \"W2\") UID PARTIAL (-50:-1 NIL) COUNT 0\r\n",
        "W2 OK SEARCH completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let page = client.search_uids("ALL", 0, 50).expect("page");
    assert!(page.uids.is_empty());
    assert_eq!(page.total, 0);
    let empty = client.search_uids("ALL", 0, 0).expect("empty");
    assert!(empty.uids.is_empty());
    assert_eq!(empty.total, 0);
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!(
            "W1 CAPABILITY\r\n",
            "W2 UID SEARCH RETURN (PARTIAL -50:-1 COUNT) ALL\r\n",
        )
    );
}

#[test]
fn search_uids_reports_rejection_and_missing_esearch() {
    let script = concat!("W2 NO SEARCH failed\r\n", "W3 OK SEARCH completed\r\n",);
    let (mut client, handle) = client_with(script);
    let error = client.search_uids("ALL", 0, 50).expect_err("rejected");
    assert!(matches!(error, ImapError::Rejected { .. }));
    let error = client.search_uids("ALL", 0, 50).expect_err("missing");
    assert!(matches!(error, ImapError::Protocol(_)));
    drop(client);
    handle.join().expect("thread");
}

#[test]
fn fetch_summaries_parses_envelope_flags_and_attachment() {
    let script = concat!(
        "* 1 FETCH (UID 7 FLAGS (\\Seen) ENVELOPE (\"Mon, 1 Jan 2026 10:00:00 +0000\" \"Report\"",
        " ((\"Alice\" NIL \"alice\" \"litterkeep.test\")) ((\"Alice\" NIL \"alice\" \"litterkeep.test\"))",
        " ((\"Alice\" NIL \"alice\" \"litterkeep.test\")) ((\"Bob\" NIL \"bob\" \"litterkeep.test\"))",
        " NIL NIL NIL \"<report@litterkeep.test>\")",
        " BODYSTRUCTURE ((\"TEXT\" \"PLAIN\" (\"CHARSET\" \"UTF-8\") NIL NIL \"7BIT\" 5 1)",
        " (\"APPLICATION\" \"PDF\" (\"NAME\" \"a.pdf\") NIL NIL \"BASE64\" 100) \"MIXED\"))\r\n",
        "* 2 FETCH (UID 9 FLAGS () ENVELOPE (NIL \"Hi\" ((\"Bob\" NIL \"bob\" \"litterkeep.test\"))",
        " ((\"Bob\" NIL \"bob\" \"litterkeep.test\")) ((\"Bob\" NIL \"bob\" \"litterkeep.test\"))",
        " ((\"Alice\" NIL \"alice\" \"litterkeep.test\")) NIL NIL NIL NIL)",
        " BODYSTRUCTURE (\"TEXT\" \"PLAIN\" (\"CHARSET\" \"UTF-8\") NIL NIL \"7BIT\" 2 1))\r\n",
        "W2 OK FETCH completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let summaries = client.fetch_summaries(&[7, 9]).expect("fetch");
    assert_eq!(summaries.len(), 2);
    let first = &summaries[0];
    assert_eq!(first.uid, 7);
    assert_eq!(first.flags, vec!["\\Seen".to_owned()]);
    assert_eq!(first.envelope.subject, "Report");
    assert_eq!(first.envelope.from[0].mailbox, "alice");
    assert_eq!(first.envelope.to[0].mailbox, "bob");
    assert_eq!(first.envelope.message_id, "<report@litterkeep.test>");
    assert!(first.has_attachment);
    let second = &summaries[1];
    assert_eq!(second.uid, 9);
    assert!(second.flags.is_empty());
    assert_eq!(second.envelope.date, "");
    assert!(!second.has_attachment);
    drop(client);
    let received = text(handle.join().expect("thread"));
    assert!(
        received.contains("W2 UID FETCH 7,9 (UID FLAGS ENVELOPE BODYSTRUCTURE)\r\n"),
        "{received}"
    );
}

#[test]
fn fetch_message_returns_body_literal() {
    let script = concat!(
        "* 1 FETCH (UID 7 BODY[] {12}\r\n",
        "Subject: x\r\n",
        ")\r\n",
        "W2 OK FETCH completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let body = client.fetch_message(7).expect("message");
    assert_eq!(body, b"Subject: x\r\n");
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!("W1 CAPABILITY\r\n", "W2 UID FETCH 7 (BODY.PEEK[])\r\n",)
    );
}

#[test]
fn fetch_part_returns_literal_and_validates_section() {
    let script = concat!(
        "* 1 FETCH (UID 7 BODY[2] {5}\r\n",
        "hello)\r\n",
        "W2 OK FETCH completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let part = client.fetch_part(7, "2").expect("part");
    assert_eq!(part, b"hello");
    let error = client.fetch_part(7, "2] BOGUS").expect_err("section");
    assert!(matches!(error, ImapError::Protocol(_)));
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!("W1 CAPABILITY\r\n", "W2 UID FETCH 7 (BODY.PEEK[2])\r\n",)
    );
}

#[test]
fn fetch_message_requires_body_literal() {
    let script = "W2 OK FETCH completed\r\n";
    let (mut client, handle) = client_with(script);
    let error = client.fetch_message(9).expect_err("no body");
    assert!(matches!(error, ImapError::Protocol(_)));
    drop(client);
    handle.join().expect("thread");
}
