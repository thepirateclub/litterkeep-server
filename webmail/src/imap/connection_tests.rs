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
fn login_uses_sasl_plain_and_enables_utf8_after_login() {
    let script = concat!(
        "W2 OK AUTHENTICATE completed\r\n",
        "* ENABLED UTF8=ACCEPT\r\n",
        "W3 OK ENABLE completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    client
        .login("alice@litterkeep.test", b"pa\"ss\\1")
        .expect("login");
    drop(client);
    let initial = litterkeep_server::sasl::encode_plain("alice@litterkeep.test", b"pa\"ss\\1");
    assert_eq!(
        text(handle.join().expect("thread")),
        format!("W1 CAPABILITY\r\nW2 AUTHENTICATE PLAIN {initial}\r\nW3 ENABLE UTF8=ACCEPT\r\n")
    );
}

#[test]
fn login_without_utf8_sends_authenticate_directly() {
    let script = concat!(
        "* OK ready\r\n",
        "* CAPABILITY IMAP4rev1 UIDPLUS\r\n",
        "W1 OK CAPABILITY completed\r\n",
        "W2 OK AUTHENTICATE completed\r\n",
    );
    let (stream, handle) = serve(script);
    let mut client = Client::from_stream(BufReader::new(stream), None).expect("client");
    client.login("bob", b"secret").expect("login");
    drop(client);
    let initial = litterkeep_server::sasl::encode_plain("bob", b"secret");
    assert_eq!(
        text(handle.join().expect("thread")),
        format!("W1 CAPABILITY\r\nW2 AUTHENTICATE PLAIN {initial}\r\n")
    );
}

#[test]
fn cyrillic_credentials_survive_the_server_parser_over_sasl_plain() {
    let account = "пользователь@litterkeep.test";
    let password = "пароль-на-кириллице";
    let script = concat!(
        "* OK ready\r\n",
        "* CAPABILITY IMAP4rev1 UIDPLUS\r\n",
        "W1 OK CAPABILITY completed\r\n",
        "W2 OK AUTHENTICATE completed\r\n",
    );
    let (stream, handle) = serve(script);
    let mut client = Client::from_stream(BufReader::new(stream), None).expect("client");
    client.login(account, password.as_bytes()).expect("login");
    drop(client);
    let sent = text(handle.join().expect("thread"));
    let line = sent
        .split("\r\n")
        .find(|line| line.starts_with("W2 AUTHENTICATE "))
        .expect("authenticate line");
    assert!(line.is_ascii());
    let parsed = litterkeep_server::imap::parse(&format!("{line}\r\n"));
    let litterkeep_server::imap::Command::Authenticate {
        mechanism,
        initial_response,
    } = parsed.command
    else {
        panic!("not an AUTHENTICATE command");
    };
    assert_eq!(
        mechanism,
        litterkeep_server::imap::AuthenticationMechanism::Plain
    );
    let litterkeep_server::imap::InitialResponse::Present(response) = initial_response else {
        panic!("initial response is missing");
    };
    let credentials = litterkeep_server::sasl::parse_plain(&response).expect("plain credentials");
    assert_eq!(credentials.account, account);
    assert_eq!(credentials.password, password.as_bytes().to_vec());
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
