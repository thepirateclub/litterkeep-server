//! Проверки резолвера против локальных UDP и TCP серверов.

use super::*;
use crate::dns::message::{TYPE_A, TYPE_MX};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::Arc;
use std::thread;

type Handler = Arc<dyn Fn(&[u8]) -> Vec<u8> + Send + Sync>;

fn push_name(packet: &mut Vec<u8>, name: &str) {
    if name.is_empty() {
        packet.push(0);
        return;
    }
    for label in name.split('.') {
        packet.push(label.len() as u8);
        packet.extend_from_slice(label.as_bytes());
    }
    packet.push(0);
}

fn query_parts(query: &[u8]) -> (u16, String, u16) {
    let id = u16::from_be_bytes([query[0], query[1]]);
    let mut offset = 12;
    let mut labels = Vec::new();
    loop {
        let length = usize::from(query[offset]);
        offset += 1;
        if length == 0 {
            break;
        }
        labels.push(
            std::str::from_utf8(&query[offset..offset + length])
                .expect("label")
                .to_owned(),
        );
        offset += length;
    }
    let qtype = u16::from_be_bytes([query[offset], query[offset + 1]]);
    (id, labels.join("."), qtype)
}

struct Record {
    name: String,
    rtype: u16,
    rdata: Vec<u8>,
}

fn mx(name: &str, preference: u16, exchange: &str) -> Record {
    let mut rdata = preference.to_be_bytes().to_vec();
    push_name(&mut rdata, exchange);
    Record {
        name: name.to_owned(),
        rtype: TYPE_MX,
        rdata,
    }
}

fn address(name: &str, octets: [u8; 4]) -> Record {
    Record {
        name: name.to_owned(),
        rtype: TYPE_A,
        rdata: octets.to_vec(),
    }
}

fn build(id: u16, qname: &str, qtype: u16, flags: u16, records: &[Record]) -> Vec<u8> {
    let mut packet = Vec::new();
    packet.extend_from_slice(&id.to_be_bytes());
    packet.extend_from_slice(&flags.to_be_bytes());
    packet.extend_from_slice(&1_u16.to_be_bytes());
    packet.extend_from_slice(&(records.len() as u16).to_be_bytes());
    packet.extend_from_slice(&0_u16.to_be_bytes());
    packet.extend_from_slice(&0_u16.to_be_bytes());
    push_name(&mut packet, qname);
    packet.extend_from_slice(&qtype.to_be_bytes());
    packet.extend_from_slice(&1_u16.to_be_bytes());
    for record in records {
        push_name(&mut packet, &record.name);
        packet.extend_from_slice(&record.rtype.to_be_bytes());
        packet.extend_from_slice(&1_u16.to_be_bytes());
        packet.extend_from_slice(&60_u32.to_be_bytes());
        packet.extend_from_slice(&(record.rdata.len() as u16).to_be_bytes());
        packet.extend_from_slice(&record.rdata);
    }
    packet
}

/// Поднимает UDP-сервер на свободном порту и возвращает его адрес.
fn serve_udp(handler: Handler, requests: usize) -> SocketAddr {
    let socket = UdpSocket::bind("127.0.0.1:0").expect("bind udp");
    serve_udp_socket(socket, handler, requests)
}

/// Обслуживает уже привязанный UDP-сокет.
fn serve_udp_socket(socket: UdpSocket, handler: Handler, requests: usize) -> SocketAddr {
    let address = socket.local_addr().expect("udp address");
    thread::spawn(move || {
        let mut buffer = [0_u8; 4096];
        for _ in 0..requests {
            let Ok((length, peer)) = socket.recv_from(&mut buffer) else {
                break;
            };
            let response = handler(&buffer[..length]);
            if socket.send_to(&response, peer).is_err() {
                break;
            }
        }
    });
    address
}

/// Обслуживает уже привязанный TCP-listener для повтора усечённых ответов.
fn serve_tcp_listener(listener: TcpListener, handler: Handler) {
    thread::spawn(move || {
        for stream in listener.incoming() {
            let Ok(mut stream) = stream else {
                break;
            };
            let mut prefix = [0_u8; 2];
            if stream.read_exact(&mut prefix).is_err() {
                continue;
            }
            let length = usize::from(u16::from_be_bytes(prefix));
            let mut query = vec![0_u8; length];
            if stream.read_exact(&mut query).is_err() {
                continue;
            }
            let response = handler(&query);
            let size = u16::try_from(response.len()).expect("response size");
            let _ = stream.write_all(&size.to_be_bytes());
            let _ = stream.write_all(&response);
        }
    });
}

/// Привязывает UDP и TCP к одному свободному порту без гонки с другими тестами.
fn bind_pair() -> (UdpSocket, TcpListener) {
    for _ in 0..512 {
        let Ok(listener) = TcpListener::bind("127.0.0.1:0") else {
            continue;
        };
        let port = listener.local_addr().expect("tcp address").port();
        if let Ok(socket) = UdpSocket::bind(("127.0.0.1", port)) {
            return (socket, listener);
        }
    }
    panic!("no free udp and tcp port pair");
}

#[test]
fn mail_routes_follow_mx_preference_order() {
    let handler: Handler = Arc::new(|query: &[u8]| {
        let (id, name, qtype) = query_parts(query);
        let records: Vec<Record> = match (name.as_str(), qtype) {
            ("example.test", TYPE_MX) => vec![
                mx("example.test", 20, "backup.example.test"),
                mx("example.test", 10, "mail.example.test"),
            ],
            ("mail.example.test", TYPE_A) => {
                vec![address("mail.example.test", [192, 0, 2, 10])]
            }
            ("backup.example.test", TYPE_A) => {
                vec![address("backup.example.test", [192, 0, 2, 20])]
            }
            _ => Vec::new(),
        };
        build(id, &name, qtype, 0x8180, &records)
    });
    let server = serve_udp(handler, 32);
    let resolver = Resolver::with_servers(vec![server]);

    let routes = resolver.mail_routes("example.test").expect("routes");
    assert_eq!(
        routes,
        vec![
            "192.0.2.10:25".parse::<SocketAddr>().expect("first"),
            "192.0.2.20:25".parse::<SocketAddr>().expect("second"),
        ]
    );
}

#[test]
fn domain_without_mx_falls_back_to_its_own_address() {
    let handler: Handler = Arc::new(|query: &[u8]| {
        let (id, name, qtype) = query_parts(query);
        let records: Vec<Record> = match (name.as_str(), qtype) {
            ("plain.test", TYPE_A) => vec![address("plain.test", [198, 51, 100, 7])],
            _ => Vec::new(),
        };
        build(id, &name, qtype, 0x8180, &records)
    });
    let server = serve_udp(handler, 16);
    let resolver = Resolver::with_servers(vec![server]);

    let set = resolver.mx("plain.test").expect("mx");
    assert!(set.records.is_empty());
    assert!(!set.null_mx);
    let routes = resolver.mail_routes("plain.test").expect("routes");
    assert_eq!(
        routes,
        vec!["198.51.100.7:25".parse::<SocketAddr>().expect("route")]
    );
}

#[test]
fn null_mx_forbids_delivery() {
    let handler: Handler = Arc::new(|query: &[u8]| {
        let (id, name, qtype) = query_parts(query);
        let records: Vec<Record> = match (name.as_str(), qtype) {
            ("closed.test", TYPE_MX) => vec![mx("closed.test", 0, "")],
            _ => Vec::new(),
        };
        build(id, &name, qtype, 0x8180, &records)
    });
    let server = serve_udp(handler, 16);
    let resolver = Resolver::with_servers(vec![server]);

    let set = resolver.mx("closed.test").expect("mx");
    assert!(set.null_mx);
    assert!(
        resolver
            .mail_routes("closed.test")
            .expect("routes")
            .is_empty()
    );
}

#[test]
fn mx_query_follows_cname_chain() {
    let handler: Handler = Arc::new(|query: &[u8]| {
        let (id, name, qtype) = query_parts(query);
        match (name.as_str(), qtype) {
            ("alias.test", TYPE_MX) => {
                let mut rdata = Vec::new();
                push_name(&mut rdata, "real.test");
                let records = vec![Record {
                    name: "alias.test".to_owned(),
                    rtype: crate::dns::message::TYPE_CNAME,
                    rdata,
                }];
                build(id, &name, qtype, 0x8180, &records)
            }
            ("real.test", TYPE_MX) => {
                let records = vec![mx("real.test", 10, "mail.real.test")];
                build(id, &name, qtype, 0x8180, &records)
            }
            ("mail.real.test", TYPE_A) => {
                let records = vec![address("mail.real.test", [203, 0, 113, 5])];
                build(id, &name, qtype, 0x8180, &records)
            }
            _ => build(id, &name, qtype, 0x8180, &[]),
        }
    });
    let server = serve_udp(handler, 16);
    let resolver = Resolver::with_servers(vec![server]);

    let set = resolver.mx("alias.test").expect("mx");
    assert_eq!(set.records.len(), 1);
    assert_eq!(set.records[0].exchange, "mail.real.test");
}

#[test]
fn truncated_udp_answer_is_retried_over_tcp() {
    let full: Handler = Arc::new(|query: &[u8]| {
        let (id, name, qtype) = query_parts(query);
        let records: Vec<Record> = match (name.as_str(), qtype) {
            ("big.test", TYPE_MX) => vec![mx("big.test", 10, "mail.big.test")],
            ("mail.big.test", TYPE_A) => vec![address("mail.big.test", [192, 0, 2, 55])],
            _ => Vec::new(),
        };
        build(id, &name, qtype, 0x8180, &records)
    });
    let truncated: Handler = Arc::new(|query: &[u8]| {
        let (id, name, qtype) = query_parts(query);
        build(id, &name, qtype, 0x8380, &[])
    });
    let (udp_socket, tcp_listener) = bind_pair();
    let udp = serve_udp_socket(udp_socket, truncated, 64);
    serve_tcp_listener(tcp_listener, full);
    let resolver = Resolver::with_servers(vec![udp]);

    let set = resolver.mx("big.test").expect("mx over tcp");
    assert_eq!(set.records.len(), 1);
    let routes = resolver.mail_routes("big.test").expect("routes");
    assert_eq!(
        routes,
        vec!["192.0.2.55:25".parse::<SocketAddr>().expect("route")]
    );
}

#[test]
fn ip_literal_host_is_returned_without_query() {
    let resolver = Resolver::with_servers(Vec::new());
    let routes = resolver.addresses("203.0.113.9").expect("literal");
    assert_eq!(
        routes,
        vec!["203.0.113.9:25".parse::<SocketAddr>().expect("route")]
    );
}

#[test]
fn resolv_conf_parses_nameservers_and_options() {
    let root = std::env::temp_dir().join(format!(
        "litterkeep-resolv-{}-{}",
        std::process::id(),
        NEXT_ID.fetch_add(1, Ordering::Relaxed)
    ));
    fs::create_dir_all(&root).expect("root");
    let path = root.join("resolv.conf");
    fs::write(
        &path,
        "# comment
nameserver 192.0.2.1
nameserver 2001:db8::53
options timeout:2 attempts:3 ndots:1
",
    )
    .expect("write");
    let resolver = Resolver::from_resolv_conf(&path).expect("resolver");
    assert_eq!(resolver.servers.len(), 2);
    assert_eq!(resolver.servers[0].port(), 53);
    assert!(resolver.servers[1].is_ipv6());
    assert_eq!(resolver.timeout, Duration::from_secs(2));
    assert_eq!(resolver.attempts, 3);

    let empty = root.join("empty.conf");
    fs::write(
        &empty,
        "search example.test
",
    )
    .expect("write empty");
    assert!(Resolver::from_resolv_conf(&empty).is_err());
    let _ = fs::remove_dir_all(root);
}

#[test]
fn unknown_host_without_servers_is_an_error() {
    let resolver = Resolver::with_servers(Vec::new());
    assert!(resolver.addresses("missing.test").is_err());
    assert!(resolver.mx("missing.test").is_err());
}
