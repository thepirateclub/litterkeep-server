use super::*;
use crate::config::Timeouts;
use std::io::{Read, Write};
use std::net::TcpListener;
use std::thread;
use std::time::Duration;

fn timeouts() -> Timeouts {
    Timeouts {
        connect: Duration::from_secs(2),
        read: Duration::from_secs(2),
        write: Duration::from_secs(2),
    }
}

fn echo_server() -> (String, thread::JoinHandle<Vec<u8>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address").to_string();
    let handle = thread::spawn(move || {
        let (mut socket, _) = listener.accept().expect("accept");
        let mut received = Vec::new();
        socket.read_to_end(&mut received).expect("read");
        received
    });
    (address, handle)
}

#[test]
fn connect_round_trips_bytes_over_plain_stream() {
    let (address, handle) = echo_server();
    let mut stream = Stream::Plain(connect(&address, timeouts()).expect("connect"));
    stream.write_all(b"ping").expect("write");
    stream.flush().expect("flush");
    drop(stream);
    assert_eq!(handle.join().expect("thread"), b"ping".to_vec());
}

#[test]
fn connect_to_closed_port_fails() {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address").to_string();
    drop(listener);
    assert!(connect(&address, timeouts()).is_err());
}

#[test]
fn implicit_with_invalid_server_name_is_rejected() {
    let (address, _handle) = echo_server();
    let stream = connect(&address, timeouts()).expect("connect");
    let tls = TlsConfig {
        ca_der: vec![vec![0; 4]],
        server_name: "bad name".to_owned(),
    };
    let error = implicit(stream, &tls).expect_err("server name");
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
}

#[test]
fn implicit_with_unreadable_ca_is_rejected() {
    let (address, _handle) = echo_server();
    let stream = connect(&address, timeouts()).expect("connect");
    let tls = TlsConfig {
        ca_der: vec![vec![0; 4]],
        server_name: "mail.test".to_owned(),
    };
    let error = implicit(stream, &tls).expect_err("ca");
    assert_eq!(error.kind(), io::ErrorKind::Other);
}
