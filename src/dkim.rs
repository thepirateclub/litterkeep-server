//! DKIM-подпись исходящих сообщений по RFC 6376.
//!
//! Подпись RSA-2048 с канонизацией relaxed/relaxed и хешем тела SHA-256.
//! Канонизация работает на байтах: тело может быть 8BITMIME или BINARYMIME,
//! а relaxed схлопывает только SP и HTAB, не трогая остальные октеты.

use crate::pem;
#[cfg(test)]
#[path = "dkim/tests.rs"]
mod tests;

use ring::signature::{KeyPair, RsaKeyPair};
use std::io;
use std::path::Path;
use std::sync::{Arc, OnceLock, PoisonError, RwLock};

/// Заголовки, подписываемые в фиксированном порядке.
const SIGNED_HEADERS: [&str; 7] = [
    "from",
    "to",
    "subject",
    "date",
    "message-id",
    "mime-version",
    "content-type",
];

/// Владелец ключа подписи одного домена и селектора.
pub struct Signer {
    selector: String,
    domain: String,
    key: RsaKeyPair,
}

impl Signer {
    /// Загружает ключ из PEM-файла.
    pub fn load(selector: &str, domain: &str, key_path: &Path) -> io::Result<Self> {
        if selector.is_empty() || domain.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "dkim selector and domain must not be empty",
            ));
        }
        let text = std::fs::read_to_string(key_path)?;
        let (label, der) = pem::decode(&text)?;
        let key = match label.as_str() {
            "RSA PRIVATE KEY" => RsaKeyPair::from_der(&der),
            "PRIVATE KEY" => RsaKeyPair::from_pkcs8(&der),
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "unsupported pem label for rsa private key",
                ));
            }
        }
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "rsa private key rejected"))?;
        Ok(Self {
            selector: selector.to_owned(),
            domain: domain.to_owned(),
            key,
        })
    }

    /// Селектор подписи.
    pub fn selector(&self) -> &str {
        &self.selector
    }

    /// Домен подписи.
    pub fn domain(&self) -> &str {
        &self.domain
    }

    /// Публичная запись DNS для публикации ключа.
    pub fn dns_record(&self) -> String {
        format!(
            "v=DKIM1; k=rsa; p={}",
            pem::base64_encode(self.key.public_key().as_ref())
        )
    }

    /// Подписывает сообщение, добавляя заголовок DKIM-Signature в начало.
    pub fn sign(&self, message: &[u8]) -> io::Result<Vec<u8>> {
        let (headers, body) = split_message(message);
        if headers
            .iter()
            .any(|(name, _)| name.as_slice() == b"dkim-signature")
        {
            return Ok(message.to_vec());
        }
        let mut signed = Vec::new();
        let mut names: Vec<&str> = Vec::new();
        for wanted in SIGNED_HEADERS {
            let Some(value) = headers
                .iter()
                .find(|(name, _)| name.as_slice() == wanted.as_bytes())
                .map(|(_, value)| value.clone())
            else {
                continue;
            };
            signed.extend_from_slice(&canonical_header(wanted.as_bytes(), &value));
            signed.extend_from_slice(b"\r\n");
            names.push(wanted);
        }
        if !names.contains(&"from") {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "message has no From header to sign",
            ));
        }
        let body_hash = pem::base64_encode(
            ring::digest::digest(&ring::digest::SHA256, &canonical_body(&body)).as_ref(),
        );
        let value = format!(
            "v=1; a=rsa-sha256; c=relaxed/relaxed; d={}; s={}; h={}; bh={}; b=",
            self.domain,
            self.selector,
            names.join(":"),
            body_hash
        );
        let mut input = signed;
        input.extend_from_slice(&canonical_header(b"dkim-signature", value.as_bytes()));
        let mut signature = vec![0_u8; self.key.public().modulus_len()];
        self.key
            .sign(
                &ring::signature::RSA_PKCS1_SHA256,
                &ring::rand::SystemRandom::new(),
                &input,
                &mut signature,
            )
            .map_err(|_| io::Error::other("dkim signing failed"))?;
        let header = format!(
            "DKIM-Signature: {value}{}\r\n",
            pem::base64_encode(&signature)
        );
        let mut out = Vec::with_capacity(message.len() + header.len());
        out.extend_from_slice(header.as_bytes());
        out.extend_from_slice(message);
        Ok(out)
    }
}

/// Развёрнутый заголовок: имя в нижнем регистре и значение без краёвых пробелов.
type Header = (Vec<u8>, Vec<u8>);

/// Разделяет сообщение на развёрнутые заголовки и тело без потери октетов.
fn split_message(message: &[u8]) -> (Vec<Header>, Vec<u8>) {
    let (head, body) = match find_header_end(message) {
        Some((head, body)) => (head, body),
        None => (message, &[][..]),
    };
    let mut headers: Vec<Header> = Vec::new();
    for line in split_lines(head) {
        if matches!(line.first(), Some(b' ') | Some(b'\t')) {
            if let Some((_, value)) = headers.last_mut() {
                value.push(b' ');
                value.extend_from_slice(trim_wsp(line));
            }
            continue;
        }
        let Some(colon) = line.iter().position(|byte| *byte == b':') else {
            continue;
        };
        let name: Vec<u8> = trim_wsp(&line[..colon])
            .iter()
            .map(|byte| byte.to_ascii_lowercase())
            .collect();
        headers.push((name, trim_wsp(&line[colon + 1..]).to_vec()));
    }
    (headers, body.to_vec())
}

/// Находит границу заголовков и тела.
fn find_header_end(message: &[u8]) -> Option<(&[u8], &[u8])> {
    for index in 0..message.len() {
        let rest = &message[index..];
        if rest.starts_with(b"\r\n\r\n") {
            return Some((&message[..index], &message[index + 4..]));
        }
        if rest.starts_with(b"\n\n") {
            return Some((&message[..index], &message[index + 2..]));
        }
    }
    None
}

/// Делит блок на строки, снимая завершающий CR.
fn split_lines(bytes: &[u8]) -> Vec<&[u8]> {
    let mut lines = Vec::new();
    let mut start = 0;
    for (index, byte) in bytes.iter().enumerate() {
        if *byte != b'\n' {
            continue;
        }
        let end = match index > start && bytes[index - 1] == b'\r' {
            true => index - 1,
            false => index,
        };
        lines.push(&bytes[start..end]);
        start = index + 1;
    }
    if start < bytes.len() {
        lines.push(&bytes[start..]);
    }
    lines
}

/// Удаляет SP и HTAB по краям значения.
fn trim_wsp(bytes: &[u8]) -> &[u8] {
    let mut start = 0;
    let mut end = bytes.len();
    while start < end && matches!(bytes[start], b' ' | b'\t') {
        start += 1;
    }
    while end > start && matches!(bytes[end - 1], b' ' | b'\t') {
        end -= 1;
    }
    &bytes[start..end]
}

/// Схлопывает последовательности SP и HTAB в один SP, обрезая края.
fn collapse(value: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(value.len());
    let mut space = false;
    for byte in value {
        match byte {
            b' ' | b'\t' => space = !out.is_empty(),
            _ => {
                if space {
                    out.push(b' ');
                    space = false;
                }
                out.push(*byte);
            }
        }
    }
    out
}

/// Канонизация заголовка relaxed: `name:value` без окружающих пробелов.
fn canonical_header(name: &[u8], value: &[u8]) -> Vec<u8> {
    let mut out: Vec<u8> = name.iter().map(|byte| byte.to_ascii_lowercase()).collect();
    out.push(b':');
    out.extend_from_slice(&collapse(value));
    out
}

/// Канонизация тела relaxed: схлопывание SP и HTAB, удаление пустых строк в конце.
fn canonical_body(body: &[u8]) -> Vec<u8> {
    let mut lines: Vec<Vec<u8>> = split_lines(body).into_iter().map(collapse).collect();
    while lines.last().is_some_and(|line| line.is_empty()) {
        lines.pop();
    }
    let mut out = Vec::with_capacity(body.len());
    for line in lines {
        out.extend_from_slice(&line);
        out.extend_from_slice(b"\r\n");
    }
    out
}

static CURRENT: OnceLock<RwLock<Option<Arc<Signer>>>> = OnceLock::new();

fn slot() -> &'static RwLock<Option<Arc<Signer>>> {
    CURRENT.get_or_init(|| RwLock::new(None))
}

/// Устанавливает подписанта процесса до открытия listener-ов.
pub fn install(signer: Option<Signer>) {
    *slot().write().unwrap_or_else(PoisonError::into_inner) = signer.map(Arc::new);
}

/// Возвращает действующего подписанта процесса.
pub fn current() -> Option<Arc<Signer>> {
    slot()
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// Подписывает исходящее сообщение, если подписант установлен.
pub fn sign_payload(message: &[u8]) -> io::Result<Vec<u8>> {
    match current() {
        Some(signer) => signer.sign(message),
        None => Ok(message.to_vec()),
    }
}
