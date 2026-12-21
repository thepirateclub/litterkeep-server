use super::*;
use std::net::{TcpListener, TcpStream};
use std::thread;
/// Отвечает на каждую принятую строку очередным ответом; тело DATA копит до точки.
fn peer(
    greeting: &'static str,
    replies: Vec<&'static str>,
) -> (String, thread::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").expect("listener");
    let address = listener.local_addr().expect("address").to_string();
    let handle = thread::spawn(move || {
        let (socket, _) = listener.accept().expect("accept");
        let mut reader = BufReader::new(socket.try_clone().expect("clone"));
        let mut writer = socket;
        let (mut data, mut replies, mut received, mut text) =
            (false, replies.into_iter(), Vec::new(), String::new());
        writer
            .write_all(greeting.as_bytes())
            .and_then(|()| writer.flush())
            .expect("greeting");
        while reader.read_line(&mut text).expect("read") > 0 {
            let line = text.trim_end_matches(['\r', '\n']).to_owned();
            text.clear();
            let body_line = data && line != ".";
            data = line == "DATA" || (data && line != ".");
            received.push(line);
            if body_line {
                continue;
            }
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
fn client(address: &str) -> SmtpClient {
    let tcp = TcpStream::connect(address).expect("tcp");
    SmtpClient::from_stream(BufReader::new(Stream::Plain(tcp)), None, "webmail.test")
        .expect("client")
}
#[test]
fn sends_ehlo_auth_mail_rcpt_data_and_quit_with_dot_stuffing() {
    let (address, handle) = peer(
        "220 litterkeep.test ESMTP\r\n",
        vec![
            "250-litterkeep.test\r\n250-SIZE 26214400\r\n250 AUTH PLAIN\r\n",
            "235 2.7.0 authentication successful\r\n",
            "250 2.1.0 ok\r\n",
            "250 2.1.5 recipient accepted\r\n",
            "250 2.1.5 recipient accepted\r\n",
            "354 end with <CRLF>.<CRLF>\r\n",
            "250 2.0.0 ok\r\n",
            "221 2.0.0 bye\r\n",
        ],
    );
    let mut smtp = client(&address);
    smtp.authenticate("alice", b"secret").expect("auth");
    let recipients = [
        "bob@litterkeep.test".to_owned(),
        "carol@litterkeep.test".to_owned(),
    ];
    let message = b".lead\r\n..dots\r\nend\r\n";
    smtp.send("alice@litterkeep.test", &recipients, message)
        .expect("send");
    smtp.quit().expect("quit");
    drop(smtp);
    let received = handle.join().expect("thread");
    assert_eq!(received[0], "EHLO webmail.test");
    assert_eq!(
        received[1],
        format!("AUTH PLAIN {}", encode_plain("alice", b"secret"))
    );
    assert_eq!(
        received[2],
        format!("MAIL FROM:<alice@litterkeep.test> SIZE={}", message.len())
    );
    assert_eq!(
        received[3..6],
        [
            "RCPT TO:<bob@litterkeep.test>",
            "RCPT TO:<carol@litterkeep.test>",
            "DATA"
        ]
    );
    assert_eq!(received[6..], ["..lead", "...dots", "end", ".", "QUIT"]);
}
#[test]
fn size_declares_octets_after_added_crlf() {
    let (address, handle) = peer(
        "220 litterkeep.test ESMTP\r\n",
        vec![
            "250-litterkeep.test\r\n250 AUTH PLAIN\r\n",
            "250 2.1.0 ok\r\n",
            "250 2.1.5 recipient accepted\r\n",
            "354 end with <CRLF>.<CRLF>\r\n",
            "250 2.0.0 ok\r\n",
        ],
    );
    let mut smtp = client(&address);
    let message = b"Subject: x\r\n\r\nbody";
    smtp.send(
        "alice@litterkeep.test",
        &["bob@litterkeep.test".to_owned()],
        message,
    )
    .expect("send");
    drop(smtp);
    let received = handle.join().expect("thread");
    assert_eq!(
        received[1],
        format!(
            "MAIL FROM:<alice@litterkeep.test> SIZE={}",
            message.len() + 2
        )
    );
}
#[test]
fn rejected_recipient_returns_server_code_and_text() {
    let (address, handle) = peer(
        "220 litterkeep.test ESMTP\r\n",
        vec![
            "250-litterkeep.test\r\n250 AUTH PLAIN\r\n",
            "250 2.1.0 ok\r\n",
            "550 5.1.1 unknown local recipient\r\n",
        ],
    );
    let mut smtp = client(&address);
    let error = smtp.send(
        "alice@litterkeep.test",
        &["nobody@litterkeep.test".to_owned()],
        b"Subject: x\r\n\r\nx",
    );
    match error.expect_err("rejected") {
        SmtpError::Rejected { code, text } => {
            assert_eq!(code, 550);
            assert_eq!(text, "5.1.1 unknown local recipient");
        }
        other => panic!("unexpected error: {other:?}"),
    }
    drop(smtp);
    let received = handle.join().expect("thread");
    assert_eq!(
        received.last().map(String::as_str),
        Some("RCPT TO:<nobody@litterkeep.test>")
    );
}
#[test]
fn starttls_without_advertisement_is_a_protocol_error() {
    let (address, handle) = peer(
        "220 litterkeep.test ESMTP\r\n",
        vec!["250-litterkeep.test\r\n250 AUTH PLAIN\r\n"],
    );
    let tcp = TcpStream::connect(&address).expect("tcp");
    let tls = TlsConfig {
        ca_der: vec![vec![0; 8]],
        server_name: "mail.test".to_owned(),
    };
    let error = match SmtpClient::from_stream(
        BufReader::new(Stream::Plain(tcp)),
        Some(&tls),
        "webmail.test",
    ) {
        Ok(_) => panic!("STARTTLS must fail"),
        Err(error) => error,
    };
    assert!(
        matches!(&error, SmtpError::Protocol(message) if message.contains("STARTTLS")),
        "{error:?}"
    );
    assert_eq!(handle.join().expect("thread"), ["EHLO webmail.test"]);
}
