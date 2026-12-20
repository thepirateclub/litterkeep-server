//! Проверки разбора PEM и base64.

use super::*;

#[test]
fn base64_roundtrips_every_tail_length() {
    for length in 0..32_usize {
        let bytes: Vec<u8> = (0..length).map(|value| (value * 7) as u8).collect();
        let encoded = base64_encode(&bytes);
        assert_eq!(base64_decode(&encoded).expect("decode"), bytes);
    }
}

#[test]
fn base64_rejects_foreign_symbols() {
    assert!(base64_decode("ab*c").is_err());
    assert_eq!(base64_decode("YQ==").expect("decode"), b"a");
}

#[test]
fn pem_block_returns_label_and_der() {
    let text = "-----BEGIN RSA PRIVATE KEY-----\nMIIB\nAgMB\n-----END RSA PRIVATE KEY-----\n";
    let (label, der) = decode(text).expect("decode");
    assert_eq!(label, "RSA PRIVATE KEY");
    assert_eq!(der, vec![0x30, 0x82, 0x01, 0x02, 0x03, 0x01]);
    assert!(decode("no block here").is_err());
}

#[test]
fn every_block_is_returned_in_file_order() {
    let text = "-----BEGIN CERTIFICATE-----\nYQ==\n-----END CERTIFICATE-----\n\
-----BEGIN PRIVATE KEY-----\nYg==\n-----END PRIVATE KEY-----\n";
    let found = blocks(text).expect("blocks");
    assert_eq!(found.len(), 2);
    assert_eq!(found[0].0, "CERTIFICATE");
    assert_eq!(found[0].1, b"a");
    assert_eq!(found[1].0, "PRIVATE KEY");
    assert_eq!(found[1].1, b"b");
    assert!(decode(text).is_err());
}

#[test]
fn unclosed_and_mismatched_blocks_are_rejected() {
    assert!(blocks("-----BEGIN CERTIFICATE-----\nYQ==\n").is_err());
    assert!(blocks("-----BEGIN CERTIFICATE-----\nYQ==\n-----END PRIVATE KEY-----\n").is_err());
    assert!(blocks("-----END CERTIFICATE-----\n").is_err());
}
