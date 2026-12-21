use super::*;
use std::net::{TcpListener, TcpStream};
use std::thread;
/// Отвечает на каждую принятую строку очередным ответом.
fn peer(greeting: &'static str, replies: Vec<String>) -> (String, thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address").to_string();
    let handle = thread::spawn(move || {
        let (socket, _) = listener.accept().expect("accept");
        let mut reader = BufReader::new(socket.try_clone().expect("clone"));
        let mut writer = socket;
        let (mut replies, mut received, mut text) =
            (replies.into_iter(), Vec::new(), String::new());
        writer
            .write_all(greeting.as_bytes())
            .and_then(|()| writer.flush())
            .expect("greeting");
        while reader.read_line(&mut text).expect("read") > 0 {
            received.push(text.trim_end_matches(['\r', '\n']).to_owned());
            text.clear();
            let Some(reply) = replies.next() else { break };
            writer
                .write_all(reply.as_bytes())
                .and_then(|()| writer.flush())
                .expect("reply");
        }
        received
    });
    (address, handle)
}
const GREETING: &str =
    "\"IMPLEMENTATION\" \"litterkeep-server\"\r\n\"STARTTLS\"\r\nOK \"ready\"\r\n";
fn client(address: &str) -> SieveClient {
    let tcp = TcpStream::connect(address).expect("tcp");
    SieveClient::from_stream(BufReader::new(Stream::Plain(tcp)), None).expect("client")
}
#[test]
fn authenticates_and_lists_scripts() {
    let list = "\"main\" ACTIVE\r\n\"draft \\\"one\\\"\"\r\nOK \"list completed\"\r\n".to_owned();
    let auth = "\"SASL\" \"PLAIN SCRAM-SHA-1\"\r\nOK \"authenticated\"\r\n".to_owned();
    let (address, handle) = peer(GREETING, vec![auth, list, "OK \"bye\"\r\n".to_owned()]);
    let mut sieve = client(&address);
    sieve.authenticate("alice", b"secret").expect("auth");
    let scripts = sieve.list_scripts().expect("list");
    let expected = vec![
        SieveScript {
            name: "main".to_owned(),
            active: true,
        },
        SieveScript {
            name: "draft \"one\"".to_owned(),
            active: false,
        },
    ];
    assert_eq!(scripts, expected);
    sieve.logout().expect("logout");
    drop(sieve);
    let received = handle.join().expect("thread");
    assert_eq!(
        received[0],
        format!(
            "AUTHENTICATE \"PLAIN\" \"{}\"",
            encode_plain("alice", b"secret")
        )
    );
    assert_eq!(received[1..], ["LISTSCRIPTS", "LOGOUT"]);
}
#[test]
fn get_script_reads_literal_by_quoted_name() {
    let source = "if header :contains \"Subject\" \"test\" { keep; }";
    let reply = format!(
        "{{{}}}\r\n{}\r\nOK \"get completed\"\r\n",
        source.len(),
        source
    );
    let (address, handle) = peer(GREETING, vec![reply]);
    let mut sieve = client(&address);
    let script = sieve.get_script("a\"b\\c").expect("script");
    assert_eq!(script, source);
    drop(sieve);
    let received = handle.join().expect("thread");
    assert_eq!(received, ["GETSCRIPT \"a\\\"b\\\\c\""]);
}
#[test]
fn get_script_rejects_oversized_literal() {
    let (address, handle) = peer(GREETING, vec!["{18446744073709551615}\r\n".to_owned()]);
    let mut sieve = client(&address);
    let error = sieve.get_script("main").expect_err("oversized literal");
    assert!(
        matches!(&error, SieveError::Protocol(message) if message.contains("too large")),
        "{error:?}"
    );
    drop(sieve);
    assert_eq!(handle.join().expect("thread"), ["GETSCRIPT \"main\""]);
}
#[test]
fn rejected_authentication_is_reported() {
    let (address, handle) = peer(
        GREETING,
        vec!["NO \"authentication failed\"\r\n".to_owned()],
    );
    let mut sieve = client(&address);
    let error = sieve.authenticate("alice", b"wrong").expect_err("rejected");
    assert!(
        matches!(&error, SieveError::Rejected(message) if message.contains("authentication failed")),
        "{error:?}"
    );
    drop(sieve);
    assert_eq!(handle.join().expect("thread").len(), 1);
}
#[test]
fn starttls_without_advertisement_is_a_protocol_error() {
    let greeting = "\"IMPLEMENTATION\" \"litterkeep-server\"\r\nOK \"ready\"\r\n";
    let (address, handle) = peer(greeting, Vec::new());
    let tcp = TcpStream::connect(&address).expect("tcp");
    let tls = TlsConfig {
        ca_der: vec![vec![0; 8]],
        server_name: "mail.test".to_owned(),
    };
    let error = match SieveClient::from_stream(BufReader::new(Stream::Plain(tcp)), Some(&tls)) {
        Ok(_) => panic!("STARTTLS must fail"),
        Err(error) => error,
    };
    assert!(
        matches!(&error, SieveError::Protocol(message) if message.contains("STARTTLS")),
        "{error:?}"
    );
    handle.join().expect("thread");
}
