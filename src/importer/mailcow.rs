//! Разбор раскладки mailcow без доступа к её базе данных.
//!
//! Ожидается каталог vmail вида `<domain>/<local>/Maildir` и, при наличии,
//! `<domain>/<local>/sieve` с файлами скриптов dovecot. Активный скрипт mailcow
//! отмечен символической ссылкой `<vmail>/sieve/<address>.sieve` на файл скрипта
//! (настройка dovecot `sieve = /var/vmail/sieve/%u.sieve`).
//! Алиасы читаются из TSV-выгрузки таблицы alias.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

/// Одна учётная запись, найденная в каталоге vmail.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MailcowAccount {
    pub address: String,
    pub maildir: PathBuf,
    /// Каталог скриптов рядом с ящиком (`<local>/sieve`).
    pub sieve: Option<PathBuf>,
    /// Имя активного скрипта из ссылки Pigeonhole `<vmail>/sieve/<address>.sieve`.
    pub active_sieve: Option<String>,
}

/// Полная раскладка vmail: домены и учётные записи.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct MailcowLayout {
    pub domains: Vec<String>,
    pub accounts: Vec<MailcowAccount>,
}

fn is_maildir(path: &Path) -> bool {
    path.join("cur").is_dir() || path.join("new").is_dir()
}

/// Находит Maildir и каталог Sieve одной учётной записи.
fn account_paths(local: &Path) -> Option<(PathBuf, Option<PathBuf>)> {
    let nested = local.join("Maildir");
    let maildir = match is_maildir(&nested) {
        true => nested,
        false if is_maildir(local) => local.to_path_buf(),
        false => return None,
    };
    let sieve = local.join("sieve");
    Some((maildir, sieve.is_dir().then_some(sieve)))
}

/// Читает имя активного скрипта из символической ссылки Pigeonhole.
fn active_sieve_name(link: &Path) -> Option<String> {
    if !fs::symlink_metadata(link).ok()?.file_type().is_symlink() {
        return None;
    }
    script_name_from_target(&fs::read_link(link).ok()?)
}

/// Берёт имя скрипта из последнего компонента цели ссылки без `.sieve`.
pub(super) fn script_name_from_target(target: &Path) -> Option<String> {
    let name = target.file_name()?.to_str()?.strip_suffix(".sieve")?;
    match name.is_empty() {
        true => None,
        false => Some(name.to_owned()),
    }
}

/// Перечисляет домены и учётные записи каталога vmail в устойчивом порядке.
pub fn discover(vmail: &Path) -> io::Result<MailcowLayout> {
    if !fs::metadata(vmail)?.is_dir() {
        return Err(invalid("vmail root is not a directory"));
    }
    let mut layout = MailcowLayout::default();
    let sieve_root = vmail.join("sieve");
    for domain in fs::read_dir(vmail)? {
        let domain = domain?;
        if !domain.file_type()?.is_dir() {
            continue;
        }
        let Some(domain_name) = domain.file_name().to_str().map(str::to_owned) else {
            continue;
        };
        if domain_name.starts_with('.') {
            continue;
        }
        let domain_name = domain_name.to_ascii_lowercase();
        let mut found = false;
        for local in fs::read_dir(domain.path())? {
            let local = local?;
            if !local.file_type()?.is_dir() {
                continue;
            }
            let Some(local_name) = local.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            if local_name.starts_with('.') {
                continue;
            }
            let Some((maildir, sieve)) = account_paths(&local.path()) else {
                continue;
            };
            found = true;
            let address = format!("{local_name}@{domain_name}");
            let active_sieve = active_sieve_name(&sieve_root.join(format!("{address}.sieve")));
            layout.accounts.push(MailcowAccount {
                address,
                maildir,
                sieve,
                active_sieve,
            });
        }
        if found {
            layout.domains.push(domain_name);
        }
    }
    layout.domains.sort();
    layout
        .accounts
        .sort_by(|left, right| left.address.cmp(&right.address));
    Ok(layout)
}

/// Читает TSV-выгрузку алиасов mailcow вида `address<TAB>goto`.
///
/// Поле goto может содержать несколько целей через запятую. Пустые строки и
/// строки без разделителя отклоняются, чтобы ошибка выгрузки не терялась.
pub fn read_aliases(path: &Path) -> io::Result<Vec<(String, String)>> {
    let text = fs::read_to_string(path)?;
    let mut aliases = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let Some((address, targets)) = line.split_once('\t') else {
            return Err(invalid_alias(index + 1));
        };
        let address = address.trim();
        if address.is_empty() {
            return Err(invalid_alias(index + 1));
        }
        for target in targets.split(',') {
            let target = target.trim();
            if target.is_empty() || target.eq_ignore_ascii_case(address) {
                continue;
            }
            aliases.push((address.to_owned(), target.to_owned()));
        }
    }
    Ok(aliases)
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

fn invalid_alias(line: usize) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("alias export line {line} is malformed"),
    )
}
