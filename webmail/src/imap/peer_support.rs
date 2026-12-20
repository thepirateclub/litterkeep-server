//! Скриптовый IMAP-peer на локальном TCP для тестов клиента.

use super::{Client, Timeouts};
use crate::net::{self, Stream};
use std::io::{BufReader, Read, Write};
use std::net::TcpListener;
use std::thread;

/// Приветствие, CAPABILITY и завершение первой команды тестового клиента.
pub(crate) const HANDSHAKE: &str =
    "* OK ready\r\n* CAPABILITY IMAP4rev1 UIDPLUS UTF8=ACCEPT\r\nW1 OK CAPABILITY completed\r\n";

pub(crate) fn timeouts() -> Timeouts {
    Timeouts {
        connect: std::time::Duration::from_secs(2),
        read: std::time::Duration::from_secs(2),
        write: std::time::Duration::from_secs(2),
    }
}

/// Отдаёт клиенту скрипт и возвращает поток с журналом запросов.
pub(crate) fn serve(script: &str) -> (Stream, thread::JoinHandle<Vec<u8>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address");
    let bytes = script.as_bytes().to_vec();
    let handle = thread::spawn(move || {
        let (mut socket, _) = listener.accept().expect("accept");
        socket.write_all(&bytes).expect("write");
        socket.flush().expect("flush");
        let mut received = Vec::new();
        socket.read_to_end(&mut received).expect("read");
        received
    });
    let stream = net::connect(&address.to_string(), timeouts()).expect("connect");
    (Stream::Plain(stream), handle)
}

/// Создаёт клиента, прошедшего приветствие и CAPABILITY.
pub(crate) fn client_with(script: &str) -> (Client, thread::JoinHandle<Vec<u8>>) {
    let (stream, handle) = serve(&format!("{HANDSHAKE}{script}"));
    let client = Client::from_stream(BufReader::new(stream), None).expect("client");
    (client, handle)
}
