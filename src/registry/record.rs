//! Строгие версионированные записи реестра с контрольной суммой.
//!
//! Запись публикуется через временный файл, `sync_all` и атомарное
//! переименование, после чего синхронизируется каталог. Любое неизвестное
//! поле, дубликат или повреждённая сумма отвергаются целиком.

use super::{Account, Alias, Domain, DomainKind};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const HEADER: &str = "litterkeep-registry v1";
const MAX_RECORD_BYTES: usize = 4096;
const MAX_KEY_BYTES: usize = 320;
static NEXT_TEMPORARY: AtomicU64 = AtomicU64::new(1);

/// Вид записи определяет каталог, расширение и набор полей.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Kind {
    Domain,
    Account,
    Alias,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Self::Domain => "domain",
            Self::Account => "account",
            Self::Alias => "alias",
        }
    }

    fn extension(self) -> &'static str {
        self.name()
    }

    fn parse(name: &str) -> io::Result<Self> {
        match name {
            "domain" => Ok(Self::Domain),
            "account" => Ok(Self::Account),
            "alias" => Ok(Self::Alias),
            _ => Err(invalid("unknown registry record kind")),
        }
    }
}

/// Разобранные поля одной записи без секретов.
pub(super) type Fields = BTreeMap<String, String>;

/// Перечисляет записи одного вида, не следуя по символическим ссылкам.
pub(super) fn entries(directory: &Path, kind: Kind) -> io::Result<Vec<(String, PathBuf)>> {
    let mut result = Vec::new();
    let read = match fs::read_dir(directory) {
        Ok(read) => read,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(result),
        Err(error) => return Err(error),
    };
    for entry in read {
        let path = entry?.path();
        if path.extension().and_then(|value| value.to_str()) != Some(kind.extension()) {
            continue;
        }
        if !fs::symlink_metadata(&path)?.file_type().is_file() {
            return Err(invalid("registry record is not a regular file"));
        }
        let stem = path
            .file_stem()
            .and_then(|value| value.to_str())
            .ok_or_else(|| invalid("non-utf8 registry key"))?;
        result.push((decode_hex(stem)?, path));
    }
    Ok(result)
}

/// Читает и проверяет одну запись целиком.
pub(super) fn read(path: &Path) -> io::Result<Fields> {
    let bytes = fs::read(path)?;
    if bytes.len() > MAX_RECORD_BYTES {
        return Err(invalid("registry record is too large"));
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| invalid("registry record is not utf8"))?;
    parse(text)
}

/// Публикует запись атомарно и синхронизирует каталог.
pub(super) fn write(
    directory: &Path,
    kind: Kind,
    key: &str,
    fields: &[(&str, String)],
) -> io::Result<()> {
    for (_, value) in fields {
        if value.contains(['\n', '\r']) {
            return Err(invalid("registry field value contains a line break"));
        }
    }
    fs::create_dir_all(directory)?;
    let path = path_for(directory, kind, key);
    let temporary = temporary_path(directory, &path)?;
    let text = encode(kind, fields);
    let written = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        file.write_all(text.as_bytes())?;
        file.sync_all()
    })();
    if let Err(error) = written {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    if let Err(error) = fs::rename(&temporary, &path) {
        let _ = fs::remove_file(&temporary);
        return Err(error);
    }
    sync_directory(directory)
}

/// Удаляет запись и сообщает, существовала ли она.
pub(super) fn remove(directory: &Path, kind: Kind, key: &str) -> io::Result<bool> {
    let path = path_for(directory, kind, key);
    match fs::remove_file(&path) {
        Ok(()) => {
            sync_directory(directory)?;
            Ok(true)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

/// Имя файла записи для ключа и расширения.
pub(super) fn hex_name(key: &str, extension: &str) -> String {
    format!("{}.{}", encode_hex(key.as_bytes()), extension)
}

fn path_for(directory: &Path, kind: Kind, key: &str) -> PathBuf {
    directory.join(hex_name(key, kind.extension()))
}

fn temporary_path(directory: &Path, target: &Path) -> io::Result<PathBuf> {
    let stem = target
        .file_name()
        .and_then(|value| value.to_str())
        .ok_or_else(|| invalid("registry record has no file name"))?;
    let timestamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let identifier = NEXT_TEMPORARY.fetch_add(1, Ordering::Relaxed);
    Ok(directory.join(format!(
        ".{stem}.tmp-{}-{timestamp}-{identifier}",
        std::process::id()
    )))
}

fn encode(kind: Kind, fields: &[(&str, String)]) -> String {
    let mut body = format!("{HEADER} {}\n", kind.name());
    for (key, value) in fields {
        body.push_str(key);
        body.push('=');
        body.push_str(value);
        body.push('\n');
    }
    format!("{body}checksum={:016x}\n", checksum(body.as_bytes()))
}

fn parse(text: &str) -> io::Result<Fields> {
    let trimmed = text
        .strip_suffix('\n')
        .ok_or_else(|| invalid("registry record has no final newline"))?;
    let separator = trimmed
        .rfind('\n')
        .ok_or_else(|| invalid("registry record has no checksum line"))?;
    let protected = &text[..=separator];
    let sum_line = &trimmed[separator + 1..];
    let expected = sum_line
        .strip_prefix("checksum=")
        .ok_or_else(|| invalid("registry record checksum line is malformed"))?;
    let expected =
        u64::from_str_radix(expected, 16).map_err(|_| invalid("bad registry checksum"))?;
    if checksum(protected.as_bytes()) != expected {
        return Err(invalid("registry record checksum mismatch"));
    }
    let mut lines = protected.lines();
    let header = lines
        .next()
        .ok_or_else(|| invalid("empty registry record"))?;
    let (prefix, kind) = header
        .rsplit_once(' ')
        .ok_or_else(|| invalid("registry record header is malformed"))?;
    if prefix != HEADER {
        return Err(invalid("unsupported registry record version"));
    }
    Kind::parse(kind)?;
    let mut fields = Fields::new();
    for line in lines {
        let (key, value) = line
            .split_once('=')
            .ok_or_else(|| invalid("registry record field is malformed"))?;
        if key.is_empty() || key.contains(char::is_whitespace) {
            return Err(invalid("registry record field name is invalid"));
        }
        if fields.insert(key.to_owned(), value.to_owned()).is_some() {
            return Err(invalid("duplicate registry record field"));
        }
    }
    Ok(fields)
}

/// Собирает домен из проверенных полей.
pub(super) fn domain(fields: &Fields, key: &str) -> io::Result<Domain> {
    expect_only(fields, &["name", "kind", "primary", "catch_all"])?;
    let name = required(fields, "name")?;
    if name != key || name.contains('@') || !is_safe_key(name) {
        return Err(invalid("domain record does not match its key"));
    }
    let kind = match required(fields, "kind")? {
        "owned" => DomainKind::Owned,
        "peer" => DomainKind::Peer,
        _ => return Err(invalid("unknown domain kind")),
    };
    let primary = boolean(fields, "primary")?;
    let catch_all = match fields.get("catch_all") {
        Some(value) => Some(canonical_address(value)?),
        None => None,
    };
    Ok(Domain {
        name: name.to_owned(),
        kind,
        primary,
        catch_all,
    })
}

/// Собирает политику учётной записи из проверенных полей.
pub(super) fn account(fields: &Fields, key: &str) -> io::Result<Account> {
    expect_only(
        fields,
        &[
            "address",
            "key",
            "must_change_password",
            "quota_bytes",
            "enabled",
        ],
    )?;
    let address = required(fields, "address")?;
    let canonical = canonical_address(address)?;
    if canonical != address || address != key {
        return Err(invalid("account record does not match its key"));
    }
    let owner = required(fields, "key")?;
    if !is_safe_key(owner) {
        return Err(invalid("account owner key is unsafe"));
    }
    let quota_bytes = required(fields, "quota_bytes")?
        .parse::<u64>()
        .map_err(|_| invalid("account quota is not a number"))?;
    Ok(Account {
        address: address.to_owned(),
        key: owner.to_owned(),
        must_change_password: boolean(fields, "must_change_password")?,
        quota_bytes,
        enabled: boolean(fields, "enabled")?,
    })
}

/// Собирает алиас из проверенных полей.
pub(super) fn alias(fields: &Fields, key: &str) -> io::Result<Alias> {
    expect_only(fields, &["address", "target"])?;
    let address = required(fields, "address")?;
    if canonical_address(address)? != address || address != key {
        return Err(invalid("alias record does not match its key"));
    }
    let target = required(fields, "target")?;
    let target = canonical_address(target)?;
    Ok(Alias {
        address: address.to_owned(),
        target,
    })
}

/// Готовит поля домена к записи.
pub(super) fn domain_fields(domain: &Domain) -> Vec<(&'static str, String)> {
    let mut fields = vec![
        ("name", domain.name.clone()),
        (
            "kind",
            match domain.kind {
                DomainKind::Owned => "owned",
                DomainKind::Peer => "peer",
            }
            .to_owned(),
        ),
        ("primary", flag(domain.primary)),
    ];
    if let Some(catch_all) = domain.catch_all.as_ref() {
        fields.push(("catch_all", catch_all.clone()));
    }
    fields
}

/// Готовит поля учётной записи к записи.
pub(super) fn account_fields(account: &Account) -> Vec<(&'static str, String)> {
    vec![
        ("address", account.address.clone()),
        ("key", account.key.clone()),
        ("must_change_password", flag(account.must_change_password)),
        ("quota_bytes", account.quota_bytes.to_string()),
        ("enabled", flag(account.enabled)),
    ]
}

/// Готовит поля алиаса к записи.
pub(super) fn alias_fields(alias: &Alias) -> Vec<(&'static str, String)> {
    vec![
        ("address", alias.address.clone()),
        ("target", alias.target.clone()),
    ]
}

/// Проверяет домен тем же разбором, что и чтение с диска.
pub(super) fn check_domain(domain: &Domain) -> io::Result<()> {
    let fields = into_fields(domain_fields(domain));
    self::domain(&fields, &domain.name).map(|_| ())
}

/// Проверяет учётную запись тем же разбором, что и чтение с диска.
pub(super) fn check_account(account: &Account) -> io::Result<()> {
    let fields = into_fields(account_fields(account));
    self::account(&fields, &account.address).map(|_| ())
}

/// Проверяет алиас тем же разбором, что и чтение с диска.
pub(super) fn check_alias(alias: &Alias) -> io::Result<()> {
    let fields = into_fields(alias_fields(alias));
    self::alias(&fields, &alias.address).map(|_| ())
}

fn into_fields(values: Vec<(&'static str, String)>) -> Fields {
    values
        .into_iter()
        .map(|(key, value)| (key.to_owned(), value))
        .collect()
}

fn expect_only(fields: &Fields, allowed: &[&str]) -> io::Result<()> {
    match fields.keys().all(|key| allowed.contains(&key.as_str())) {
        true => Ok(()),
        false => Err(invalid("unknown registry record field")),
    }
}

fn required<'a>(fields: &'a Fields, name: &str) -> io::Result<&'a str> {
    fields
        .get(name)
        .map(String::as_str)
        .ok_or_else(|| invalid("missing registry record field"))
}

fn boolean(fields: &Fields, name: &str) -> io::Result<bool> {
    match required(fields, name)? {
        "1" => Ok(true),
        "0" => Ok(false),
        _ => Err(invalid("registry flag is not 0 or 1")),
    }
}

fn flag(value: bool) -> String {
    match value {
        true => "1".to_owned(),
        false => "0".to_owned(),
    }
}

/// Требует канонический адрес без переписывания значения.
fn canonical_address(value: &str) -> io::Result<String> {
    let (local, domain) = crate::smtp::canonical_parts(value)
        .ok_or_else(|| invalid("registry address is not a mailbox"))?;
    let canonical = format!("{local}@{domain}");
    match canonical == value && is_safe_key(&canonical) {
        true => Ok(canonical),
        false => Err(invalid("registry address is not canonical")),
    }
}

fn is_safe_key(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= MAX_KEY_BYTES
        && value
            .chars()
            .all(|character| !character.is_control() && !matches!(character, '/' | '\\'))
}

fn encode_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut encoded = String::with_capacity(bytes.len().saturating_mul(2));
    for byte in bytes {
        encoded.push(char::from(DIGITS[usize::from(byte >> 4)]));
        encoded.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    encoded
}

fn decode_hex(value: &str) -> io::Result<String> {
    let mut bytes = Vec::with_capacity(value.len() / 2);
    let (pairs, remainder) = value.as_bytes().as_chunks::<2>();
    for pair in pairs {
        let high = hex_value(pair[0]);
        let low = hex_value(pair[1]);
        match (high, low) {
            (Some(high), Some(low)) => bytes.push((high << 4) | low),
            _ => return Err(invalid("invalid encoded registry key")),
        }
    }
    if !remainder.is_empty() {
        return Err(invalid("odd encoded registry key"));
    }
    String::from_utf8(bytes).map_err(|_| invalid("encoded registry key is not utf8"))
}

fn hex_value(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    }
}

fn checksum(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// Синхронизирует каталог на Linux и проверяет его наличие на Windows.
#[cfg(target_os = "linux")]
fn sync_directory(path: &Path) -> io::Result<()> {
    fs::File::open(path)?.sync_all()
}

#[cfg(not(target_os = "linux"))]
fn sync_directory(path: &Path) -> io::Result<()> {
    match path.try_exists()? {
        true => Ok(()),
        false => Err(io::Error::new(
            io::ErrorKind::NotFound,
            "directory does not exist",
        )),
    }
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
