//! Wire-ответы RFC 9208 QUOTA на настоящей IMAP-сессии.

use super::{completed, refused};
use crate::reactor::{Kind, Session};
use crate::storage_worker::QuotaReport;
use std::io;
use std::net::{TcpListener, TcpStream};

fn new_session(authenticated: bool) -> (Session, TcpStream) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let peer = TcpStream::connect(listener.local_addr().expect("address")).expect("peer");
    let (stream, _) = listener.accept().expect("accept");
    let mut session = Session::new(Kind::Imap, stream, 1, None, None).expect("session");
    session.output.clear();
    if authenticated {
        session.authenticated_account = Some("alice".into());
    }
    (session, peer)
}

fn report(usage_bytes: u64, limit_bytes: u64) -> io::Result<Option<QuotaReport>> {
    Ok(Some(QuotaReport {
        usage_bytes,
        limit_bytes,
    }))
}

#[test]
fn getquotaroot_reports_the_root_and_storage_in_kibibytes() {
    let (mut session, _peer) = new_session(true);
    completed(
        &mut session,
        "A1".into(),
        Some("INBOX".into()),
        report(2048, 4096),
    )
    .expect("response");
    assert_eq!(
        session.output,
        b"* QUOTAROOT \"INBOX\" \"\"\r\n* QUOTA \"\" (STORAGE 2 4)\r\nA1 OK GETQUOTAROOT completed\r\n"
    );
}

#[test]
fn getquota_reports_only_the_quota_line() {
    let (mut session, _peer) = new_session(true);
    completed(&mut session, "A2".into(), None, report(1025, 1_048_576)).expect("response");
    assert_eq!(
        session.output,
        b"* QUOTA \"\" (STORAGE 2 1024)\r\nA2 OK GETQUOTA completed\r\n"
    );
}

#[test]
fn missing_mailbox_is_reported_as_nonexistent() {
    let (mut session, _peer) = new_session(true);
    completed(
        &mut session,
        "A3".into(),
        Some("Projects".into()),
        Err(io::Error::new(io::ErrorKind::NotFound, "missing")),
    )
    .expect("response");
    assert_eq!(
        session.output,
        b"A3 NO [NONEXISTENT] mailbox does not exist\r\n"
    );
}

#[test]
fn absent_quota_yields_no_roots_and_a_nonexistent_root() {
    let (mut session, _peer) = new_session(true);
    completed(&mut session, "A4".into(), Some("INBOX".into()), Ok(None)).expect("response");
    assert_eq!(
        session.output,
        b"* QUOTAROOT \"INBOX\"\r\nA4 OK GETQUOTAROOT completed\r\n"
    );

    let (mut session, _peer) = new_session(true);
    completed(&mut session, "A5".into(), None, Ok(None)).expect("response");
    assert_eq!(
        session.output,
        b"A5 NO [NONEXISTENT] quota root does not exist\r\n"
    );
}

#[test]
fn storage_failure_is_not_reported_as_a_quota_answer() {
    let (mut session, _peer) = new_session(true);
    completed(
        &mut session,
        "A6".into(),
        None,
        Err(io::Error::other("disk")),
    )
    .expect("response");
    assert_eq!(session.output, b"A6 NO QUOTA failed\r\n");
}

#[test]
fn setquota_is_refused_and_requires_authentication() {
    let (mut session, _peer) = new_session(true);
    refused(&mut session, "A7").expect("response");
    assert_eq!(session.output, b"A7 NO SETQUOTA is not permitted\r\n");

    let (mut session, _peer) = new_session(false);
    refused(&mut session, "A8").expect("response");
    assert_eq!(session.output, b"A8 NO authenticate first\r\n");
}
