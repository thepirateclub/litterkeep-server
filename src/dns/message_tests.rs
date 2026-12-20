//! Проверки кодирования и разбора DNS-сообщений на ручных пакетах.

use super::*;

fn push_name(packet: &mut Vec<u8>, name: &str) {
    for label in name.split('.') {
        packet.push(label.len() as u8);
        packet.extend_from_slice(label.as_bytes());
    }
    packet.push(0);
}

fn header(id: u16, flags: u16, answers: u16) -> Vec<u8> {
    let mut packet = Vec::new();
    packet.extend_from_slice(&id.to_be_bytes());
    packet.extend_from_slice(&flags.to_be_bytes());
    packet.extend_from_slice(&1_u16.to_be_bytes());
    packet.extend_from_slice(&answers.to_be_bytes());
    packet.extend_from_slice(&0_u16.to_be_bytes());
    packet.extend_from_slice(&0_u16.to_be_bytes());
    packet
}

#[test]
fn query_encodes_header_question_and_recursion() {
    let query = encode_query(0x1234, "example.test", TYPE_MX).expect("query");
    assert_eq!(&query[0..2], &[0x12, 0x34]);
    assert_eq!(&query[2..4], &[0x01, 0x00]);
    assert_eq!(&query[4..6], &[0x00, 0x01]);
    assert_eq!(&query[6..12], &[0, 0, 0, 0, 0, 0]);
    let mut expected = Vec::new();
    push_name(&mut expected, "example.test");
    expected.extend_from_slice(&TYPE_MX.to_be_bytes());
    expected.extend_from_slice(&CLASS_IN.to_be_bytes());
    assert_eq!(&query[12..], expected.as_slice());
}

#[test]
fn query_rejects_invalid_names() {
    assert!(encode_query(1, "", TYPE_A).is_err());
    assert!(encode_query(1, "a..b", TYPE_A).is_err());
    assert!(encode_query(1, &"a".repeat(64), TYPE_A).is_err());
    assert!(encode_query(1, &format!("{}.test", "a".repeat(300)), TYPE_A).is_err());
    assert!(encode_query(1, "example.test.", TYPE_A).is_ok());
}

#[test]
fn response_decodes_mx_and_addresses_with_compression() {
    let mut packet = header(0x4321, 0x8180, 3);
    push_name(&mut packet, "example.test");
    packet.extend_from_slice(&TYPE_MX.to_be_bytes());
    packet.extend_from_slice(&CLASS_IN.to_be_bytes());
    let pointer = [0xc0, 0x0c];
    let mut mx_rdata = Vec::new();
    mx_rdata.extend_from_slice(&10_u16.to_be_bytes());
    push_name(&mut mx_rdata, "mail.example.test");
    packet.extend_from_slice(&pointer);
    packet.extend_from_slice(&TYPE_MX.to_be_bytes());
    packet.extend_from_slice(&CLASS_IN.to_be_bytes());
    packet.extend_from_slice(&300_u32.to_be_bytes());
    packet.extend_from_slice(&(mx_rdata.len() as u16).to_be_bytes());
    packet.extend_from_slice(&mx_rdata);
    packet.extend_from_slice(&pointer);
    packet.extend_from_slice(&TYPE_A.to_be_bytes());
    packet.extend_from_slice(&CLASS_IN.to_be_bytes());
    packet.extend_from_slice(&60_u32.to_be_bytes());
    packet.extend_from_slice(&4_u16.to_be_bytes());
    packet.extend_from_slice(&[192, 0, 2, 10]);
    packet.extend_from_slice(&pointer);
    packet.extend_from_slice(&TYPE_AAAA.to_be_bytes());
    packet.extend_from_slice(&CLASS_IN.to_be_bytes());
    packet.extend_from_slice(&60_u32.to_be_bytes());
    packet.extend_from_slice(&16_u16.to_be_bytes());
    packet.extend_from_slice(&[0x20, 0x01, 0x0d, 0xb8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1]);

    let response = decode_response(&packet, 0x4321).expect("decode");
    assert!(!response.truncated);
    assert_eq!(response.rcode, 0);
    assert_eq!(response.answers.len(), 3);
    assert_eq!(response.answers[0].name, "example.test");
    assert_eq!(
        response.answers[0].data,
        RecordData::Mx {
            preference: 10,
            exchange: "mail.example.test".to_owned()
        }
    );
    assert_eq!(
        response.answers[1].data,
        RecordData::A(Ipv4Addr::new(192, 0, 2, 10))
    );
    assert_eq!(
        response.answers[2].data,
        RecordData::Aaaa("2001:db8::1".parse::<Ipv6Addr>().expect("ipv6"))
    );
}

#[test]
fn response_rejects_foreign_id_and_broken_packets() {
    let mut packet = header(1, 0x8180, 0);
    push_name(&mut packet, "example.test");
    packet.extend_from_slice(&TYPE_A.to_be_bytes());
    packet.extend_from_slice(&CLASS_IN.to_be_bytes());
    assert!(decode_response(&packet, 2).is_err());
    assert!(decode_response(&packet[..6], 1).is_err());

    let mut query = header(7, 0x0100, 0);
    assert!(decode_response(&query, 7).is_err());
    query.clear();

    let mut loop_packet = header(9, 0x8180, 1);
    loop_packet.extend_from_slice(&[0xc0, 0x0c]);
    loop_packet.extend_from_slice(&TYPE_A.to_be_bytes());
    loop_packet.extend_from_slice(&CLASS_IN.to_be_bytes());
    loop_packet.extend_from_slice(&60_u32.to_be_bytes());
    loop_packet.extend_from_slice(&4_u16.to_be_bytes());
    loop_packet.extend_from_slice(&[10, 0, 0, 1]);
    assert!(decode_response(&loop_packet, 9).is_err());
}

#[test]
fn response_reports_truncation_and_nxdomain() {
    let mut packet = header(3, 0x8380, 0);
    push_name(&mut packet, "example.test");
    packet.extend_from_slice(&TYPE_MX.to_be_bytes());
    packet.extend_from_slice(&CLASS_IN.to_be_bytes());
    let response = decode_response(&packet, 3).expect("decode");
    assert!(response.truncated);
    assert!(response.answers.is_empty());

    let mut absent = header(4, 0x8183, 0);
    push_name(&mut absent, "missing.test");
    absent.extend_from_slice(&TYPE_MX.to_be_bytes());
    absent.extend_from_slice(&CLASS_IN.to_be_bytes());
    let response = decode_response(&absent, 4).expect("decode");
    assert_eq!(response.rcode, RCODE_NXDOMAIN);
}
