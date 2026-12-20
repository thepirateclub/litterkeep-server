//! Импорт почты из Maildir в собственный Store.
//!
//! Импортёр работает офлайн через единственного владельца Store и не исполняет
//! Sieve: письма попадают в папки источника как есть. Флаги, ключевые слова и
//! INTERNALDATE берутся из имени файла и времени модификации.

#[path = "importer/journal.rs"]
pub mod journal;
#[path = "importer/mailcow.rs"]
pub mod mailcow;
#[path = "importer/maildir.rs"]
pub mod maildir;
#[cfg(test)]
#[path = "importer/tests.rs"]
mod tests;

use crate::store::{AppendMetadata, Store};
use journal::Journal;
use maildir::SourceMessage;
use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::Path;

/// Режим одного запуска импорта.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ImportOptions {
    /// Только разбор и отчёт: ни одной записи в каталог данных.
    pub dry_run: bool,
    /// Предел одного сообщения в октетах; `None` берёт процессный лимит.
    pub max_message_size: Option<u64>,
}

impl ImportOptions {
    /// Режим с процессным пределом размера сообщения.
    pub fn new(dry_run: bool) -> Self {
        Self {
            dry_run,
            max_message_size: None,
        }
    }

    /// Действующий предел одного сообщения этого запуска.
    fn limit(&self) -> u64 {
        self.max_message_size
            .unwrap_or_else(crate::limits::max_message_size)
    }
}

/// Отчёт одного импорта в устойчивом наборе счётчиков.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ImportReport {
    pub folders: usize,
    pub folders_created: usize,
    pub folders_renamed: usize,
    pub messages: usize,
    pub skipped: usize,
    pub oversize: usize,
    pub bytes: u64,
    pub unknown_flag_letters: usize,
    /// Файлы mail_crypt: на диске зашифрованы и не импортируются.
    pub encrypted: usize,
    /// Файлы zlib_save=lz4: на диске сжаты и не импортируются.
    pub compressed: usize,
    pub sieve_scripts: usize,
    pub sieve_rejected: usize,
}

impl ImportReport {
    /// Складывает счётчики нескольких учётных записей в один отчёт.
    pub fn absorb(&mut self, other: ImportReport) {
        self.folders += other.folders;
        self.folders_created += other.folders_created;
        self.folders_renamed += other.folders_renamed;
        self.messages += other.messages;
        self.skipped += other.skipped;
        self.oversize += other.oversize;
        self.bytes += other.bytes;
        self.unknown_flag_letters += other.unknown_flag_letters;
        self.encrypted += other.encrypted;
        self.compressed += other.compressed;
        self.sieve_scripts += other.sieve_scripts;
        self.sieve_rejected += other.sieve_rejected;
    }
}

/// Учитывает формат хранения dovecot; false означает, что файл не письмо.
fn account_encoding(path: &Path, report: &mut ImportReport) -> io::Result<bool> {
    match maildir::storage_encoding(path)? {
        Some(maildir::StorageEncoding::Encrypted) => {
            report.encrypted += 1;
            Ok(false)
        }
        Some(maildir::StorageEncoding::Lz4) => {
            report.compressed += 1;
            Ok(false)
        }
        None => Ok(true),
    }
}

/// Имена dovecot, которые отображаются на стандартные папки сервера.
fn canonical_folder(name: &str) -> &str {
    match name.to_ascii_lowercase().as_str() {
        "archives" => "Archive",
        "spam" => "Junk",
        _ => name,
    }
}

/// Находит существующую папку без учёта регистра, не создавая дубликат.
fn existing_folder(store: &mut Store, account: &str, name: &str) -> io::Result<Option<String>> {
    for folder in store.folders(account)? {
        if folder.name.eq_ignore_ascii_case(name) {
            return Ok(Some(folder.name));
        }
    }
    Ok(None)
}

/// Возвращает внутренний mailbox key папки, создавая недостающих родителей.
fn resolve_target(
    store: &mut Store,
    account: &str,
    folder: &str,
    options: ImportOptions,
    report: &mut ImportReport,
) -> io::Result<String> {
    let wanted = match folder.is_empty() {
        true => "INBOX",
        false => canonical_folder(folder),
    };
    if wanted != folder && !folder.is_empty() {
        report.folders_renamed += 1;
    }
    if let Some(existing) = existing_folder(store, account, wanted)? {
        return store.resolve_folder(account, &existing);
    }
    let mut prefix = String::new();
    for segment in wanted.split('/') {
        if !prefix.is_empty() {
            prefix.push('/');
        }
        prefix.push_str(segment);
        if store.folder_exists(account, &prefix) {
            continue;
        }
        report.folders_created += 1;
        if !options.dry_run {
            store.create_folder(account, &prefix)?;
        }
    }
    if options.dry_run {
        return Ok(String::new());
    }
    store.resolve_folder(account, wanted)
}

/// Импортирует одно дерево Maildir в папки одной учётной записи.
pub fn import_maildir(
    store: &mut Store,
    account: &str,
    maildir: &Path,
    journal: &mut Journal,
    options: ImportOptions,
) -> io::Result<ImportReport> {
    let (messages, summary) = maildir::scan(maildir)?;
    let mut report = ImportReport {
        folders: summary.folders,
        unknown_flag_letters: summary.unknown_flag_letters,
        ..ImportReport::default()
    };
    let limit = options.limit();
    let mut keys: BTreeMap<String, String> = BTreeMap::new();
    for message in &messages {
        let key = Journal::key(maildir, message);
        if journal.contains(&key) {
            report.skipped += 1;
            continue;
        }
        if message.size > limit {
            report.oversize += 1;
            continue;
        }
        if !account_encoding(&message.path, &mut report)? {
            continue;
        }
        let mailbox = match keys.get(&message.folder) {
            Some(mailbox) => mailbox.clone(),
            None => {
                let mailbox =
                    resolve_target(store, account, &message.folder, options, &mut report)?;
                keys.insert(message.folder.clone(), mailbox.clone());
                mailbox
            }
        };
        if options.dry_run {
            report.messages += 1;
            report.bytes += message.size;
            continue;
        }
        let raw = fs::read(&message.path)?;
        let canonical = crate::crlf::normalize_lf_to_crlf(&raw);
        let transaction = store.append_with_metadata(
            &mailbox,
            &canonical,
            AppendMetadata {
                flags: message.flags,
                keywords: message.keywords.clone(),
                internal_date: message.internal_date,
            },
        )?;
        journal.record(&key, transaction)?;
        report.messages += 1;
        report.bytes += message.size;
    }
    Ok(report)
}

/// Импортирует каталог Sieve-скриптов dovecot вместе с активным скриптом.
///
/// Имя активного скрипта приходит из ссылки mailcow; если его нет, активный
/// скрипт ищется по символической ссылке внутри самого каталога.
pub fn import_sieve_directory(
    store: &mut Store,
    account: &str,
    directory: &Path,
    active: Option<&str>,
    options: ImportOptions,
    report: &mut ImportReport,
) -> io::Result<()> {
    if !directory.is_dir() {
        return Ok(());
    }
    let mut active = active.map(str::to_owned);
    let mut sources: Vec<(String, String)> = Vec::new();
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        let name = entry.file_name();
        let Some(name) = name.to_str().map(str::to_owned) else {
            continue;
        };
        let file_type = entry.file_type()?;
        if file_type.is_symlink() {
            if active.is_none()
                && let Ok(target) = fs::read_link(entry.path())
                && let Some(target) = target.file_name().and_then(|value| value.to_str())
                && target.ends_with(".sieve")
            {
                active = Some(target.trim_end_matches(".sieve").to_owned());
            }
            continue;
        }
        if !file_type.is_file() {
            continue;
        }
        let Some(stem) = name.strip_suffix(".sieve") else {
            continue;
        };
        match fs::read_to_string(entry.path()) {
            Ok(source) => sources.push((stem.to_owned(), source)),
            Err(_) => report.sieve_rejected += 1,
        }
    }
    sources.sort();
    let mut imported = Vec::new();
    for (name, source) in sources {
        if install_sieve_script(store, account, &name, source, options, report)? {
            imported.push(name);
        }
    }
    if let Some(active) = active
        && imported.iter().any(|name| name == &active)
        && !options.dry_run
    {
        store.activate_sieve_script(account, Some(&active))?;
    }
    Ok(())
}

/// Проверяет и записывает один Sieve-скрипт; false означает отказ парсера или Store.
fn install_sieve_script(
    store: &mut Store,
    account: &str,
    name: &str,
    source: String,
    options: ImportOptions,
    report: &mut ImportReport,
) -> io::Result<bool> {
    if store.check_sieve_script(&source).is_err() {
        report.sieve_rejected += 1;
        return Ok(false);
    }
    if options.dry_run {
        report.sieve_scripts += 1;
        return Ok(true);
    }
    match store.put_sieve_script(account, name, source) {
        Ok(_) => report.sieve_scripts += 1,
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
        Err(_) => {
            report.sieve_rejected += 1;
            return Ok(false);
        }
    }
    Ok(true)
}

/// Разбирает источник без открытия Store.
///
/// Режим dry-run обязан не писать в каталог данных, поэтому Store не
/// открывается: отчёт содержит только факты источника и предел размера.
pub fn plan_maildir(maildir: &Path, options: ImportOptions) -> io::Result<ImportReport> {
    let (messages, summary) = maildir::scan(maildir)?;
    let limit = options.limit();
    let mut report = ImportReport {
        folders: summary.folders,
        unknown_flag_letters: summary.unknown_flag_letters,
        ..ImportReport::default()
    };
    for message in &messages {
        if message.size > limit {
            report.oversize += 1;
            continue;
        }
        if !account_encoding(&message.path, &mut report)? {
            continue;
        }
        report.messages += 1;
        report.bytes += message.size;
    }
    Ok(report)
}

/// Проверяет каталог Sieve-скриптов тем же парсером, без записи в Store.
pub fn plan_sieve_directory(directory: &Path, report: &mut ImportReport) -> io::Result<()> {
    if !directory.is_dir() {
        return Ok(());
    }
    for entry in fs::read_dir(directory)? {
        let entry = entry?;
        if !entry.file_type()?.is_file() {
            continue;
        }
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if !name.ends_with(".sieve") {
            continue;
        }
        match fs::read_to_string(entry.path()) {
            Ok(source) if crate::sieve::parse(&source).is_ok() => report.sieve_scripts += 1,
            Ok(_) | Err(_) => report.sieve_rejected += 1,
        }
    }
    Ok(())
}

/// Сообщения источника, которые импортёр не смог прочитать как обычные файлы.
pub fn source_messages(maildir: &Path) -> io::Result<Vec<SourceMessage>> {
    Ok(maildir::scan(maildir)?.0)
}
