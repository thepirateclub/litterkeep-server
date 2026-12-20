//! CAPABILITY объявляет только те расширения, у которых есть wire-путь.

use super::write;
use crate::reactor::{Kind, Session};
use std::net::{TcpListener, TcpStream};

#[test]
fn capability_advertises_quota_and_metadata() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let peer = TcpStream::connect(listener.local_addr().expect("address")).expect("peer");
    let (stream, _) = listener.accept().expect("accept");
    let mut session = Session::new(Kind::Imap, stream, 1, None, None).expect("session");
    session.output.clear();
    write(&mut session, "A1").expect("capability");
    let output = String::from_utf8(session.output.clone()).expect("utf8");
    assert!(output.contains("QUOTA METADATA"), "{output}");
    assert!(output.ends_with("A1 OK CAPABILITY completed\r\n"));
    drop(peer);
}
