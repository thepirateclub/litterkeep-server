//! Wire-ответы RFC 5464 METADATA на настоящей IMAP-сессии.

use super::{completed, set_completed};
use crate::reactor::{Kind, Session};
use std::io;
use std::net::{TcpListener, TcpStream};

fn new_session() -> (Session, TcpStream) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let peer = TcpStream::connect(listener.local_addr().expect("address")).expect("peer");
    let (stream, _) = listener.accept().expect("accept");
    let mut session = Session::new(Kind::Imap, stream, 1, None, None).expect("session");
    session.output.clear();
    session.authenticated_account = Some("alice".into());
    (session, peer)
}

#[test]
fn getmetadata_prints_entries_as_quoted_strings() {
    let (mut session, _peer) = new_session();
    completed(
        &mut session,
        "A1".into(),
        "INBOX".into(),
        Ok(vec![
            ("/private/comment".to_owned(), b"hello".to_vec()),
            ("/shared/label".to_owned(), b"a\"b\\c".to_vec()),
        ]),
    )
    .expect("response");
    assert_eq!(
        session.output,
        b"* METADATA \"INBOX\" (\"/private/comment\" \"hello\" \"/shared/label\" \"a\\\"b\\\\c\")\r\nA1 OK GETMETADATA completed\r\n"
    );
}

#[test]
fn getmetadata_uses_a_literal_for_unprintable_octets() {
    let (mut session, _peer) = new_session();
    completed(
        &mut session,
        "A2".into(),
        "INBOX".into(),
        Ok(vec![("/private/raw".to_owned(), vec![0xff, 0x00])]),
    )
    .expect("response");
    assert_eq!(
        session.output,
        b"* METADATA \"INBOX\" (\"/private/raw\" {2}\r\n\xff\x00)\r\nA2 OK GETMETADATA completed\r\n"
    );
}

#[test]
fn empty_result_uses_the_list_form() {
    let (mut session, _peer) = new_session();
    completed(&mut session, "A3".into(), "INBOX".into(), Ok(Vec::new())).expect("response");
    assert_eq!(
        session.output,
        b"* METADATA \"INBOX\" LIST ()\r\nA3 OK GETMETADATA completed\r\n"
    );
}

#[test]
fn missing_mailbox_and_storage_failure_are_distinct() {
    let (mut session, _peer) = new_session();
    completed(
        &mut session,
        "A4".into(),
        "Projects".into(),
        Err(io::Error::new(io::ErrorKind::NotFound, "missing")),
    )
    .expect("response");
    assert_eq!(
        session.output,
        b"A4 NO [NONEXISTENT] mailbox does not exist\r\n"
    );

    let (mut session, _peer) = new_session();
    completed(
        &mut session,
        "A5".into(),
        "INBOX".into(),
        Err(io::Error::other("disk")),
    )
    .expect("response");
    assert_eq!(session.output, b"A5 NO GETMETADATA failed\r\n");
}

#[test]
fn setmetadata_maps_typed_results_to_response_codes() {
    let (mut session, _peer) = new_session();
    set_completed(&mut session, "A6".into(), Ok(())).expect("response");
    assert_eq!(session.output, b"A6 OK SETMETADATA completed\r\n");

    let (mut session, _peer) = new_session();
    set_completed(
        &mut session,
        "A7".into(),
        Err(io::Error::new(io::ErrorKind::StorageFull, "limit")),
    )
    .expect("response");
    assert_eq!(
        session.output,
        b"A7 NO [METADATA TOOMANY] entry limit reached\r\n"
    );

    let (mut session, _peer) = new_session();
    set_completed(
        &mut session,
        "A8".into(),
        Err(io::Error::new(io::ErrorKind::InvalidInput, "value")),
    )
    .expect("response");
    assert_eq!(
        session.output,
        b"A8 NO [METADATA TOOBIG] metadata value is not accepted\r\n"
    );

    let (mut session, _peer) = new_session();
    set_completed(
        &mut session,
        "A9".into(),
        Err(io::Error::new(io::ErrorKind::NotFound, "missing")),
    )
    .expect("response");
    assert_eq!(
        session.output,
        b"A9 NO [NONEXISTENT] mailbox does not exist\r\n"
    );
}
