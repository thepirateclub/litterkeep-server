//! Проверки подписи DKIM на фиксированном тестовом ключе RSA-2048.

use super::*;
use ring::signature::{RSA_PKCS1_2048_8192_SHA256, UnparsedPublicKey};

const TEST_KEY: &str = "-----BEGIN RSA PRIVATE KEY-----
MIIEpAIBAAKCAQEAv52FY7F1uuxozGcxaSazEnyRgYnVy70Z03yCk/bJP8nzTk61
gGDgiWAO3Z9MFE5GvslbHoFYQQe6vl9cntd7EW27MXdlJwt5iDYSk1+4/o7xaBly
FEMM3Uwv78m5mk/ylqmgGELHSjKYng+/4pqmFU11H7bAVQ3M7Yr9bCgha5Vj8/pH
HR1dpFJr6O/jbFXWBN1EO7GgqLb0z5IoWUG14LPIy0s6aycjYw6qVWhT6yw0pgi/
7OjLMPvH+26L+4bXnf6xcXqhVWZ1SH/KU6+wd3hDXgaQ30ByvAzKBTsDgtfs4O1J
+M+/cMKQwPqdrDE0RGyz5G9A2TOC/YgiZtpb9QIDAQABAoIBAQCEolCWtVu8y6+u
7S8yjesePMOrWvF2WarqzSDFsumTEgMsjSbteiFydd9UYNOUqqolndNIxleEjAkj
hXbjLFyvr7kHgJGv+S1ir6sj//pZmjBX0mU4yUC6XeZAoO2sdvKAf2Gl6XNxVJx3
rIcyH8IetMMB9MolFaxoMPFCUHTxtf/1i4I6JnbsODXewN4tMVGL1zIV//adgFvX
j3NiHshGSu1vR1rqxdKyYqoaSdzhtKrgy4hU3hJl3Cvy5cZo0xDmAwqXM9JbGpYu
YRmzUtNPUAWDHhciMCx5C26NZvorifobMlEk8QOj84fdA8MviLo+uQrokGUpv6ww
l5yRyeDxAoGBAOTidzkIx8hC+q6rUmqi8N9/WIsO/AGjbmTSbThjoamivmegVb16
5AC+DO2nWdz0lj5dAmjMw8nBHcYwVUin+gRVHMD0gmd19PIhyvGf8eORhyqUTywF
+M6T5FkFqE+JfiUc83zOc5XoCthXJKDA2mYhfbrcsMVd5lo7FYUVRrfPAoGBANZQ
w67EWrledVIR8Y0F5I1wF69fCR13U+6AlzUoyS9QeQyY1vT9+4DFzDDyp+ufbD5x
WVt62guBQagMakUeFsgVGbyDNW9mPmwk1kEILxRI0K1pyJTzPh99Gb+pEJhJDhV6
Rc18VTTcOEB67P0albS+tqql2Vtks359fQlj3pz7AoGAOmd7Sqdt6zEELJv03NcV
JcKmAl3hej2MxtdXHWN29gVcFq84EbCRC4tzWxUv/gy/Zcxv9/QAJbRMd60PpgmO
55ocSzRZLjNQPJTY500L+SjCV+AeT7p6YaQlSX4DE8Ce2rOHghpgLilW0xtxcj+j
uxnirlLwHHy4cd/PvvTN5csCgYEAv2r9jFBWk/B5KydZrtKPk4CFtx5T/tyAu6pg
45sdLkRbCdRNUh6zjw2b1jA1qS8IODF3VUzCCbqWEOmd1UQNpwGprgUnKeuRX3f7
YbRUkHKE6A5umBM17lwHLndrmgjOKoK+a81cMU1sdLMWju46vmgEsSBWpdmotBaT
IlrwDxcCgYBj4BT6MM13fznkpq58gB6ho5Pgsoqe+SmKFnmEj3l6Q7rzrXPVlyaV
BU19cK4SBPOAnq1OvIIkeM9JhI3T8UOvQGUjXZWXUSaiQq6KRsfkStJ5tXkY9qf1
1WgxrLVAZ1OMp+49dvkuuuB6aPNISOvJWqwb5mDexg+h7bt4vwBW7Q==
-----END RSA PRIVATE KEY-----
";

const MESSAGE: &[u8] = b"From: Alice <alice@example.test>\r\nTo: Bob <bob@example.test>\r\nSubject: Hello  world \r\nDate: Mon, 1 Jan 2024 00:00:00 +0000\r\nMessage-ID: <1@example.test>\r\n\r\nBody line  \r\n\r\n\r\n";

/// Создаёт уникальный каталог одного теста, чтобы параллельные проверки не мешали.
fn root(name: &str) -> std::path::PathBuf {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "litterkeep-dkim-{name}-{}-{nanos}",
        std::process::id()
    ))
}

fn signer() -> Signer {
    let root = root("key");
    std::fs::create_dir_all(&root).expect("root");
    let path = root.join("key.pem");
    std::fs::write(&path, TEST_KEY).expect("write key");
    let signer = Signer::load("sel", "example.test", &path).expect("signer");
    let _ = std::fs::remove_dir_all(root);
    signer
}

fn header_value(signed: &[u8]) -> String {
    let text = String::from_utf8_lossy(signed);
    let line = text.lines().next().expect("header line");
    assert!(line.starts_with("DKIM-Signature:"));
    line.split_once(':').expect("colon").1.trim().to_owned()
}

fn tag(value: &str, name: &str) -> String {
    let prefix = format!("{name}=");
    value
        .split(';')
        .find_map(|part| part.trim().strip_prefix(&prefix))
        .unwrap_or_else(|| panic!("tag {name}"))
        .to_owned()
}

#[test]
fn signature_verifies_with_the_public_key() {
    let signer = signer();
    let signed = signer.sign(MESSAGE).expect("sign");
    let value = header_value(&signed);
    assert_eq!(tag(&value, "d"), "example.test");
    assert_eq!(tag(&value, "s"), "sel");
    assert_eq!(tag(&value, "a"), "rsa-sha256");
    assert_eq!(tag(&value, "c"), "relaxed/relaxed");
    assert_eq!(tag(&value, "h"), "from:to:subject:date:message-id");

    let headers = split_message(MESSAGE).0;
    let mut input = Vec::new();
    for name in tag(&value, "h").split(':') {
        let value = headers
            .iter()
            .find(|(candidate, _)| candidate.as_slice() == name.as_bytes())
            .map(|(_, value)| value.clone())
            .expect("signed header");
        input.extend_from_slice(&canonical_header(name.as_bytes(), &value));
        input.extend_from_slice(b"\r\n");
    }
    let without_b = value
        .rsplit_once("b=")
        .map(|(head, _)| format!("{head}b="))
        .expect("b tag");
    input.extend_from_slice(&canonical_header(b"dkim-signature", without_b.as_bytes()));

    let signature = pem::base64_decode(&tag(&value, "b")).expect("signature");
    let public = signer.key.public_key();
    UnparsedPublicKey::new(&RSA_PKCS1_2048_8192_SHA256, public.as_ref())
        .verify(&input, &signature)
        .expect("signature verifies");
}

#[test]
fn body_hash_matches_relaxed_canonicalization() {
    let signer = signer();
    let signed = signer.sign(MESSAGE).expect("sign");
    let value = header_value(&signed);
    let (_, body) = split_message(MESSAGE);
    assert_eq!(canonical_body(&body), b"Body line\r\n");
    let expected =
        pem::base64_encode(ring::digest::digest(&ring::digest::SHA256, b"Body line\r\n").as_ref());
    assert_eq!(tag(&value, "bh"), expected);
}

#[test]
fn eight_bit_body_keeps_every_octet() {
    let mut message = b"From: a@example.test\r\n\r\n".to_vec();
    message.extend_from_slice(&[0xff, 0xfe, b' ', b'\t', b'x', b'\r', b'\n']);
    assert_eq!(
        canonical_body(&message[message.len() - 7..]),
        vec![0xff, 0xfe, b' ', b'x', b'\r', b'\n']
    );
}

#[test]
fn signed_message_is_not_signed_twice() {
    let signer = signer();
    let once = signer.sign(MESSAGE).expect("sign");
    let twice = signer.sign(&once).expect("second sign");
    assert_eq!(once, twice);
    let count = String::from_utf8_lossy(&twice)
        .matches("DKIM-Signature:")
        .count();
    assert_eq!(count, 1);
}

#[test]
fn message_without_from_is_rejected() {
    let signer = signer();
    let message = b"Subject: no sender\r\n\r\nbody\r\n";
    assert!(signer.sign(message).is_err());
}

#[test]
fn dns_record_carries_der_public_key() {
    let signer = signer();
    let record = signer.dns_record();
    let encoded = record
        .strip_prefix("v=DKIM1; k=rsa; p=")
        .expect("record prefix");
    let der = pem::base64_decode(encoded).expect("public key");
    assert_eq!(der.first().copied(), Some(0x30));
    assert!(der.len() > 200);
}

#[test]
fn unsupported_key_material_is_rejected() {
    let root = root("bad");
    std::fs::create_dir_all(&root).expect("root");
    let path = root.join("ec.pem");
    std::fs::write(
        &path,
        "-----BEGIN EC PRIVATE KEY-----\nMIIB\n-----END EC PRIVATE KEY-----\n",
    )
    .expect("write");
    assert!(Signer::load("sel", "example.test", &path).is_err());
    std::fs::write(&path, "not a pem file").expect("write");
    assert!(Signer::load("sel", "example.test", &path).is_err());
    assert!(Signer::load("", "example.test", &path).is_err());
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn payload_is_unchanged_without_installed_signer() {
    assert!(current().is_none());
    assert_eq!(sign_payload(MESSAGE).expect("payload"), MESSAGE);
}
