//! Проверки гейта UTF8=ONLY до ENABLE UTF8=ACCEPT (RFC 9755 §7).

use super::*;
use crate::reactor::imap_search_literal::LiteralCommand;
use crate::reactor::{Kind, Session};

/// До ENABLE команды с потенциальным UTF-8 получают NO [CANNOT] и literal не принимается.
#[test]
fn utf8_only_blocks_commands_and_literals_before_enable() {
    let (mut session, _peer) = session(true, true);
    let parsed = imap::parse("A1 SELECT \"INBOX\"\r\n");
    let rejected = reject_before_enable(&mut session, &parsed.tag, &parsed.command).expect("gate");
    assert!(rejected);
    assert_eq!(
        session.output,
        b"A1 NO [CANNOT] ENABLE UTF8=ACCEPT required\r\n"
    );
    assert!(blocks_literal(&session, LiteralCommand::Append));
}

/// Управляющие команды остаются доступными до ENABLE UTF8=ACCEPT.
#[test]
fn utf8_only_allows_control_commands_before_enable() {
    let (mut session, _peer) = session(true, true);
    for wire in [
        "A2 ENABLE UTF8=ACCEPT\r\n",
        "A3 NOOP\r\n",
        "A4 CAPABILITY\r\n",
    ] {
        let parsed = imap::parse(wire);
        assert!(
            !reject_before_enable(&mut session, &parsed.tag, &parsed.command).expect("gate"),
            "{wire:?}"
        );
    }
    assert!(session.output.is_empty());
}

/// После ENABLE UTF8=ACCEPT сессия переходит в Utf8Accept и гейт снимается.
#[test]
fn utf8_only_releases_commands_after_enable_utf8_accept() {
    let (mut session, _peer) = session(true, true);
    session.imap_string_mode = imap::tokenizer::StringMode::Utf8Accept;
    let parsed = imap::parse("A5 SELECT \"INBOX\"\r\n");
    assert!(!reject_before_enable(&mut session, &parsed.tag, &parsed.command).expect("gate"));
    assert!(!blocks_literal(&session, LiteralCommand::Append));
    assert!(session.output.is_empty());
}

/// Стандартный профиль не ограничивает команды и литералы до ENABLE.
#[test]
fn standard_profile_never_blocks_commands_or_literals() {
    let (mut session, _peer) = session(true, false);
    let parsed = imap::parse("A6 SELECT \"INBOX\"\r\n");
    assert!(!reject_before_enable(&mut session, &parsed.tag, &parsed.command).expect("gate"));
    assert!(!blocks_literal(&session, LiteralCommand::Search));
}

fn session(authenticated: bool, utf8_only: bool) -> (Session, std::net::TcpStream) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("listener");
    let peer = std::net::TcpStream::connect(listener.local_addr().expect("address")).expect("peer");
    let (stream, _) = listener.accept().expect("accept");
    let mut session = Session::new(Kind::Imap, stream, 1, None, None).expect("session");
    session.output.clear();
    session.imap_utf8_only = utf8_only;
    if authenticated {
        session.authenticated_account = Some("alice".into());
    }
    (session, peer)
}
