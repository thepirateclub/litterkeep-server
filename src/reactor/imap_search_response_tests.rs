//! Проверки сериализации RFC 9394 partial ESEARCH result data.

use super::*;

#[test]
fn partial_response_uses_result_positions_and_compact_sequence_sets() {
    let mut fields = Vec::new();
    let range = crate::imap::partial_range::PartialRange::parse("2:4").unwrap();
    append_item(&mut fields, ReturnItem::Partial(range), &[2, 4, 7, 8, 9]);
    assert_eq!(fields, vec!["PARTIAL (2:4 4,7:8)"]);
}

#[test]
fn out_of_range_partial_response_uses_nil() {
    let mut fields = Vec::new();
    let range = crate::imap::partial_range::PartialRange::parse("-8:-9").unwrap();
    append_item(&mut fields, ReturnItem::Partial(range), &[2, 4, 7]);
    assert_eq!(fields, vec!["PARTIAL (-8:-9 NIL)"]);
}

/// После ENABLE IMAP4rev2 legacy SEARCH всегда отдаёт ESEARCH с COUNT.
#[test]
fn rev2_legacy_search_becomes_esearch_with_mandatory_count() {
    let (mut session, _peer) = session();
    session.imap_rev2 = true;
    write(
        &mut session,
        Addressing::Uid,
        ResultRequest::Legacy,
        "A1",
        &[2, 4],
    )
    .expect("search");
    assert_eq!(
        session.output,
        b"* ESEARCH (TAG \"A1\") UID ALL 2,4 COUNT 2\r\nA1 OK SEARCH completed\r\n"
    );
}

/// Пустой результат rev2 сохраняет обязательный COUNT 0.
#[test]
fn rev2_empty_result_keeps_count_zero() {
    let (mut session, _peer) = session();
    session.imap_rev2 = true;
    write(
        &mut session,
        Addressing::Sequence,
        ResultRequest::Legacy,
        "A2",
        &[],
    )
    .expect("search");
    assert_eq!(
        session.output,
        b"* ESEARCH (TAG \"A2\") COUNT 0\r\nA2 OK SEARCH completed\r\n"
    );
}

/// В rev1 legacy SEARCH и явный RETURN (MIN) остаются без неявного COUNT.
#[test]
fn rev1_search_responses_remain_unchanged() {
    let (mut session, _peer) = session();
    write(
        &mut session,
        Addressing::Sequence,
        ResultRequest::Legacy,
        "A3",
        &[2, 4],
    )
    .expect("search");
    assert_eq!(
        session.output,
        b"* SEARCH 2 4\r\nA3 OK SEARCH completed\r\n"
    );
    session.output.clear();
    write(
        &mut session,
        Addressing::Sequence,
        ResultRequest::Extended(vec![ReturnItem::Min]),
        "A4",
        &[2, 4],
    )
    .expect("search");
    assert_eq!(
        session.output,
        b"* ESEARCH (TAG \"A4\") MIN 2\r\nA4 OK SEARCH completed\r\n"
    );
}

fn session() -> (crate::reactor::Session, std::net::TcpStream) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("listener");
    let peer = std::net::TcpStream::connect(listener.local_addr().expect("address")).expect("peer");
    let (stream, _) = listener.accept().expect("accept");
    let mut session =
        crate::reactor::Session::new(crate::reactor::Kind::Imap, stream, 1, None, None)
            .expect("session");
    session.output.clear();
    (session, peer)
}
