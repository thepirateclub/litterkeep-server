use super::*;
use crate::imap::peer_support::{client_with, serve};
use crate::net::TlsConfig;
use std::io::BufReader;

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).expect("utf8")
}

#[test]
fn from_stream_reads_greeting_and_capabilities() {
    let (client, handle) = client_with("");
    assert!(client.capability().contains("UIDPLUS"));
    assert!(client.capability().contains("UTF8=ACCEPT"));
    drop(client);
    assert_eq!(text(handle.join().expect("thread")), "W1 CAPABILITY\r\n");
}

#[test]
fn login_enables_utf8_after_login() {
    let script = concat!(
        "W2 OK LOGIN completed\r\n",
        "* ENABLED UTF8=ACCEPT\r\n",
        "W3 OK ENABLE completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    client
        .login("alice@litterkeep.test", b"pa\"ss\\1")
        .expect("login");
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!(
            "W1 CAPABILITY\r\n",
            r#"W2 LOGIN "alice@litterkeep.test" "pa\"ss\\1""#,
            "\r\n",
            "W3 ENABLE UTF8=ACCEPT\r\n",
        )
    );
}

#[test]
fn login_without_utf8_sends_login_directly() {
    let script = concat!(
        "* OK ready\r\n",
        "* CAPABILITY IMAP4rev1 UIDPLUS\r\n",
        "W1 OK CAPABILITY completed\r\n",
        "W2 OK LOGIN completed\r\n",
    );
    let (stream, handle) = serve(script);
    let mut client = Client::from_stream(BufReader::new(stream), None).expect("client");
    client.login("bob", b"secret").expect("login");
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!("W1 CAPABILITY\r\n", "W2 LOGIN \"bob\" \"secret\"\r\n")
    );
}

#[test]
fn execute_collects_untagged_lines_and_text() {
    let script = concat!(
        "* LIST () \"/\" \"INBOX\"\r\n",
        "W2 OK [READONLY] LIST completed\r\n",
        "* BYE logout\r\n",
        "W3 OK LOGOUT completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let response = client.execute("LIST \"\" \"*\"").expect("list");
    assert_eq!(
        response.untagged,
        vec![Untagged::Line("* LIST () \"/\" \"INBOX\"".to_owned())]
    );
    assert_eq!(response.text, "[READONLY] LIST completed");
    client.logout().expect("logout");
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!(
            "W1 CAPABILITY\r\n",
            "W2 LIST \"\" \"*\"\r\n",
            "W3 LOGOUT\r\n",
        )
    );
}

#[test]
fn execute_keeps_literal_after_line_with_placeholder() {
    let script = concat!(
        "* 3 FETCH (UID 5 BODY[] {5}\r\n",
        "hello)\r\n",
        "W2 OK FETCH completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let response = client.execute("UID FETCH 5 (BODY.PEEK[])").expect("fetch");
    assert_eq!(
        response.untagged,
        vec![
            Untagged::Line("* 3 FETCH (UID 5 BODY[] \0)".to_owned()),
            Untagged::Literal(b"hello".to_vec()),
        ]
    );
    drop(client);
    handle.join().expect("thread");
}

#[test]
fn execute_reports_no_and_bad_as_rejected() {
    let script = concat!(
        "W2 NO mailbox does not exist\r\n",
        "W3 BAD unknown command\r\n",
    );
    let (mut client, handle) = client_with(script);
    let error = client.execute("EXAMINE \"Missing\"").expect_err("no");
    assert!(matches!(
        error,
        ImapError::Rejected { status: Status::No, ref text } if text == "mailbox does not exist"
    ));
    let error = client.execute("BOGUS").expect_err("bad");
    assert!(matches!(
        error,
        ImapError::Rejected {
            status: Status::Bad,
            ..
        }
    ));
    drop(client);
    handle.join().expect("thread");
}

#[test]
fn execute_rejects_unexpected_continuation() {
    let (mut client, handle) = client_with("+ send literal\r\n");
    let error = client
        .execute("APPEND \"Drafts\" {1}")
        .expect_err("continuation");
    assert!(matches!(error, ImapError::Protocol(_)));
    drop(client);
    handle.join().expect("thread");
}

#[test]
fn starttls_sends_command_and_fails_on_plaintext_peer() {
    let script = concat!(
        "* OK ready\r\n",
        "W1 OK Begin TLS negotiation now\r\n",
        "W2 OK CAPABILITY completed\r\n",
    );
    let (stream, handle) = serve(script);
    let tls = TlsConfig {
        ca_der: vec![vec![0; 4]],
        server_name: "mail.test".to_owned(),
    };
    let result = Client::from_stream(BufReader::new(stream), Some(&tls));
    assert!(matches!(result, Err(ImapError::Io(_))));
    let received = String::from_utf8_lossy(&handle.join().expect("thread")).into_owned();
    assert!(received.starts_with("W1 STARTTLS\r\n"), "{received}");
}
