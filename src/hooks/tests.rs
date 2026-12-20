//! Тесты протокола хуков: кадр, поля, вердикты и предохранители.
//!
//! Проверки передают конфиг явно и не меняют глобальное состояние процесса,
//! поэтому параллельные тесты доставки не видят чужой сокет.

use super::*;

fn envelope() -> Envelope {
    Envelope {
        peer: "192.0.2.10:25".to_owned(),
        helo: "client.test".to_owned(),
        inbound: true,
        tls: false,
        authenticated: false,
        mail_from: Some("alice@example.test".to_owned()),
        rcpt_to: Some("bob@litterkeep.test".to_owned()),
    }
}

fn reply(fields: &[(&str, &str)]) -> Vec<u8> {
    let owned: Vec<(&str, String)> = fields
        .iter()
        .map(|(key, value)| (*key, (*value).to_owned()))
        .collect();
    wire::encode_fields(&owned, &[])
}

#[test]
fn frame_round_trip_preserves_kind_and_payload() {
    let payload = b"verdict: accept\r\n\r\n".to_vec();
    let frame = wire::encode(wire::KIND_RESPONSE, &payload).expect("frame");
    let header = wire::decode_header(&frame).expect("header");
    assert_eq!(header.kind, wire::KIND_RESPONSE);
    assert_eq!(header.length, payload.len());
    wire::verify_payload(&header, &frame[wire::HEADER_LEN..]).expect("payload");
}

#[test]
fn corrupted_payload_is_rejected() {
    let mut frame = wire::encode(wire::KIND_RESPONSE, b"verdict: accept\r\n\r\n").expect("frame");
    let last = frame.len() - 1;
    frame[last] ^= 0xff;
    let header = wire::decode_header(&frame).expect("header");
    assert!(wire::verify_payload(&header, &frame[wire::HEADER_LEN..]).is_err());
}

#[test]
fn unknown_magic_and_flags_are_rejected() {
    let mut frame = wire::encode(wire::KIND_REQUEST, b"x").expect("frame");
    frame[0] = b'X';
    assert!(wire::decode_header(&frame).is_err());
    let mut frame = wire::encode(wire::KIND_REQUEST, b"x").expect("frame");
    frame[5] = 1;
    assert!(wire::decode_header(&frame).is_err());
    assert!(wire::decode_header(&frame[..wire::HEADER_LEN - 1]).is_err());
}

#[test]
fn fields_and_binary_body_round_trip() {
    let fields = vec![("point", "data_end".to_owned()), ("size", "4".to_owned())];
    let body = vec![0_u8, 255, b'\r', b'\n'];
    let payload = wire::encode_fields(&fields, &body);
    let (parsed, restored) = wire::decode_fields(&payload).expect("fields");
    assert_eq!(parsed.get("point").map(String::as_str), Some("data_end"));
    assert_eq!(restored, body);
}

#[test]
fn duplicate_and_malformed_fields_are_rejected() {
    let payload = b"verdict: accept\r\nverdict: reject\r\n\r\n".to_vec();
    assert!(wire::decode_fields(&payload).is_err());
    assert!(wire::decode_fields(b"verdict accept\r\n\r\n").is_err());
    assert!(wire::decode_fields(b"verdict: accept").is_err());
}

#[test]
fn request_payload_declares_point_and_drops_control_octets() {
    let mut context = envelope();
    context.helo = "client\r\ninjected".to_owned();
    let payload = wire::request_payload(Point::DataEnd, &context, b"body");
    let (fields, body) = wire::decode_fields(&payload).expect("fields");
    assert_eq!(fields.get("point").map(String::as_str), Some("data_end"));
    assert_eq!(fields.get("version").map(String::as_str), Some("1"));
    assert_eq!(
        fields.get("helo").map(String::as_str),
        Some("clientinjected")
    );
    assert_eq!(fields.get("size").map(String::as_str), Some("4"));
    assert!(!fields.contains_key("password"));
    assert_eq!(body, b"body");
}

#[test]
fn verdicts_are_parsed_and_codes_normalized() {
    assert_eq!(
        parse_reply(&reply(&[("verdict", "accept")])).expect("accept"),
        Outcome::Accept
    );
    assert_eq!(
        parse_reply(&reply(&[("verdict", "quarantine")])).expect("quarantine"),
        Outcome::Quarantine
    );
    assert_eq!(
        parse_reply(&reply(&[("verdict", "reject"), ("code", "571")])).expect("reject"),
        Outcome::Reject {
            code: 571,
            reason: String::new()
        }
    );
    assert_eq!(
        parse_reply(&reply(&[("verdict", "reject"), ("code", "451")])).expect("reject"),
        Outcome::Reject {
            code: 550,
            reason: String::new()
        }
    );
    assert_eq!(
        parse_reply(&reply(&[("verdict", "tempfail")])).expect("tempfail"),
        Outcome::Tempfail {
            code: 451,
            reason: String::new()
        }
    );
}

#[test]
fn unknown_or_missing_verdict_is_a_protocol_error() {
    assert!(parse_reply(&reply(&[("verdict", "delete")])).is_err());
    assert!(parse_reply(&reply(&[("code", "550")])).is_err());
}

#[test]
fn reason_is_reduced_to_printable_ascii() {
    let outcome = parse_reply(&reply(&[
        ("verdict", "reject"),
        ("reason", "spam\u{7}\u{1} injected"),
    ]))
    .expect("reject");
    assert_eq!(
        outcome,
        Outcome::Reject {
            code: 550,
            reason: "spam injected".to_owned()
        }
    );
}

#[test]
fn injected_line_break_in_a_field_is_a_protocol_error() {
    let payload = reply(&[("verdict", "reject"), ("reason", "spam\r\n550 injected")]);
    assert!(parse_reply(&payload).is_err());
}

#[test]
fn quarantine_is_honored_only_at_data_end() {
    assert_eq!(
        normalize(Point::DataEnd, Outcome::Quarantine),
        Outcome::Quarantine
    );
    assert_eq!(
        normalize(Point::RcptTo, Outcome::Quarantine),
        Outcome::Accept
    );
    assert_eq!(
        normalize(
            Point::MailFrom,
            Outcome::Tempfail {
                code: 451,
                reason: String::new()
            }
        ),
        Outcome::Tempfail {
            code: 451,
            reason: String::new()
        }
    );
}

#[test]
fn absent_configuration_accepts_without_a_socket() {
    assert_eq!(
        consult_with(None, Point::DataEnd, &envelope(), b"body"),
        Outcome::Accept
    );
}

#[test]
fn configuration_rejects_out_of_range_values() {
    assert!(HookConfig::new(PathBuf::new(), 1000, 1024).is_err());
    assert!(HookConfig::new(PathBuf::from("/tmp/hook.sock"), 0, 1024).is_err());
    assert!(HookConfig::new(PathBuf::from("/tmp/hook.sock"), MAX_TIMEOUT_MS + 1, 1024).is_err());
    let config = HookConfig::new(PathBuf::from("/tmp/hook.sock"), 1000, 1024).expect("config");
    assert!(config.max_frame() > 1024);
}

#[cfg(unix)]
mod unix {
    use super::*;
    use std::io::{Read, Write};
    use std::os::unix::net::UnixListener;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn socket_path(name: &str) -> PathBuf {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        std::env::temp_dir().join(format!(
            "litterkeep-hook-{name}-{}-{stamp}.sock",
            std::process::id()
        ))
    }

    fn serve_once(path: &PathBuf, version: &str, reply: Vec<u8>) -> std::thread::JoinHandle<()> {
        let listener = UnixListener::bind(path).expect("bind");
        let version = version.to_owned();
        std::thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let greeting = wire::encode_fields(&[("version", version)], &[]);
            let frame = wire::encode(wire::KIND_GREETING, &greeting).expect("greeting");
            if stream.write_all(&frame).is_err() {
                return;
            }
            let mut header = [0_u8; wire::HEADER_LEN];
            if stream.read_exact(&mut header).is_err() {
                return;
            }
            let Ok(header) = wire::decode_header(&header) else {
                return;
            };
            let mut payload = vec![0_u8; header.length];
            if stream.read_exact(&mut payload).is_err() {
                return;
            }
            let Ok(frame) = wire::encode(wire::KIND_RESPONSE, &reply) else {
                return;
            };
            let _ = stream.write_all(&frame);
            let _ = stream.flush();
        })
    }

    #[test]
    fn live_socket_returns_the_filter_verdict() {
        let path = socket_path("verdict");
        let server = serve_once(&path, "1", reply(&[("verdict", "quarantine")]));
        let config = HookConfig::new(path.clone(), 2_000, 1024).expect("config");
        let outcome = consult_with(
            Some(&config),
            Point::DataEnd,
            &envelope(),
            b"Subject: x\r\n\r\nbody",
        );
        assert_eq!(outcome, Outcome::Quarantine);
        server.join().expect("server");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn envelope_point_keeps_reject_and_ignores_quarantine() {
        let path = socket_path("envelope");
        let server = serve_once(&path, "1", reply(&[("verdict", "reject"), ("code", "554")]));
        let config = HookConfig::new(path.clone(), 2_000, 1024).expect("config");
        let outcome = consult_with(Some(&config), Point::RcptTo, &envelope(), &[]);
        assert_eq!(
            outcome,
            Outcome::Reject {
                code: 554,
                reason: String::new()
            }
        );
        server.join().expect("server");
        let _ = std::fs::remove_file(&path);

        let path = socket_path("envelope-quarantine");
        let server = serve_once(&path, "1", reply(&[("verdict", "quarantine")]));
        let config = HookConfig::new(path.clone(), 2_000, 1024).expect("config");
        assert_eq!(
            consult_with(Some(&config), Point::RcptTo, &envelope(), &[]),
            Outcome::Accept
        );
        server.join().expect("server");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn unsupported_greeting_version_is_unavailable() {
        let path = socket_path("version");
        let server = serve_once(&path, "2", reply(&[("verdict", "accept")]));
        let config = HookConfig::new(path.clone(), 2_000, 1024).expect("config");
        assert_eq!(
            consult_with(Some(&config), Point::Connect, &envelope(), &[]),
            Outcome::Unavailable
        );
        server.join().expect("server");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn missing_socket_is_unavailable_and_opens_the_breaker() {
        let path = socket_path("missing");
        let config = HookConfig::new(path.clone(), 200, 1024).expect("config");
        for _ in 0..5 {
            assert_eq!(
                consult_with(Some(&config), Point::Connect, &envelope(), &[]),
                Outcome::Unavailable
            );
        }
        assert!(breaker_open(&path));
    }
}
