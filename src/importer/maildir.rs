//! Разбор Maildir++ без изменения исходных файлов.
//!
//! Источник читается только на чтение: имена файлов дают флаги и папку,
//! время модификации даёт INTERNALDATE, каталог tmp игнорируется.

use crate::mail_date::MailDate;
use crate::mail_flags::{KeywordFlag, MessageFlags, SystemFlag};
use std::collections::BTreeSet;
use std::fs;
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

/// Одно сообщение источника вместе с метаданными имени файла.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SourceMessage {
    /// Имя папки Maildir++ без ведущей точки; пустая строка означает INBOX.
    pub folder: String,
    pub path: PathBuf,
    pub flags: MessageFlags,
    pub keywords: BTreeSet<KeywordFlag>,
    pub internal_date: MailDate,
    pub size: u64,
    pub modified: i64,
}

/// Сводка разбора одного дерева Maildir.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ScanSummary {
    pub messages: usize,
    pub folders: usize,
    /// Буквы info, которые не отображаются на системные флаги IMAP.
    pub unknown_flag_letters: usize,
    /// Записи, пропущенные как не-обычные файлы или с не-UTF-8 именем.
    pub skipped_entries: usize,
}

/// Результат разбора info-части имени файла.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct NameInfo {
    pub flags: MessageFlags,
    pub keywords: BTreeSet<KeywordFlag>,
    pub unknown: usize,
}

/// Разбирает info-часть имени файла версии 2.
///
/// Известные буквы: D draft, S seen, R answered, F flagged, T deleted.
/// Остальные буквы не теряются молча: они считаются и попадают в отчёт.
pub fn parse_name(name: &str) -> NameInfo {
    let Some((_, info)) = name.rsplit_once(':') else {
        return NameInfo::default();
    };
    let Some(letters) = info.strip_prefix("2,") else {
        return NameInfo::default();
    };
    let mut system = Vec::new();
    let mut unknown = 0;
    for letter in letters.chars() {
        match letter {
            'D' => system.push(SystemFlag::Draft),
            'S' => system.push(SystemFlag::Seen),
            'R' => system.push(SystemFlag::Answered),
            'F' => system.push(SystemFlag::Flagged),
            'T' => system.push(SystemFlag::Deleted),
            _ => unknown += 1,
        }
    }
    NameInfo {
        flags: MessageFlags::from_flags(system),
        keywords: BTreeSet::new(),
        unknown,
    }
}

/// Сообщает, что каталог выглядит как Maildir.
fn is_maildir(path: &Path) -> bool {
    path.join("cur").is_dir() || path.join("new").is_dir()
}

/// Преобразует имя каталога Maildir++ в иерархическое имя папки.
fn folder_name(directory: &str) -> Option<String> {
    let trimmed = directory.strip_prefix('.')?;
    let segments = trimmed
        .split('.')
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>();
    match segments.is_empty() {
        true => None,
        false => Some(segments.join("/")),
    }
}

/// Читает все сообщения одного каталога Maildir.
fn read_maildir(
    folder: &str,
    directory: &Path,
    messages: &mut Vec<SourceMessage>,
    summary: &mut ScanSummary,
) -> io::Result<()> {
    for sub in ["cur", "new"] {
        let path = directory.join(sub);
        if !path.is_dir() {
            continue;
        }
        for entry in fs::read_dir(&path)? {
            let entry = entry?;
            let metadata = fs::symlink_metadata(entry.path())?;
            if !metadata.file_type().is_file() {
                summary.skipped_entries += 1;
                continue;
            }
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                summary.skipped_entries += 1;
                continue;
            };
            let info = parse_name(&name);
            summary.unknown_flag_letters += info.unknown;
            let modified = metadata
                .modified()
                .ok()
                .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                .map(|value| i64::try_from(value.as_secs()).unwrap_or(i64::MAX))
                .unwrap_or_default();
            messages.push(SourceMessage {
                folder: folder.to_owned(),
                path: entry.path(),
                flags: info.flags,
                keywords: info.keywords,
                internal_date: MailDate::from_unix_seconds(modified),
                size: metadata.len(),
                modified,
            });
        }
    }
    Ok(())
}

/// Сканирует дерево Maildir++ в устойчивом порядке папок и имён файлов.
pub fn scan(root: &Path) -> io::Result<(Vec<SourceMessage>, ScanSummary)> {
    if !fs::metadata(root)?.is_dir() {
        return Err(invalid("maildir root is not a directory"));
    }
    if !is_maildir(root) {
        return Err(invalid("maildir root has no cur or new directory"));
    }
    let mut summary = ScanSummary::default();
    let mut folders = vec![(String::new(), root.to_path_buf())];
    for entry in fs::read_dir(root)? {
        let entry = entry?;
        if !entry.file_type()?.is_dir() {
            continue;
        }
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            summary.skipped_entries += 1;
            continue;
        };
        if !name.starts_with('.') {
            continue;
        }
        let path = entry.path();
        if !is_maildir(&path) {
            continue;
        }
        if let Some(folder) = folder_name(name) {
            folders.push((folder, path));
        }
    }
    folders.sort();
    summary.folders = folders.len();
    let mut messages = Vec::new();
    for (folder, directory) in &folders {
        read_maildir(folder, directory, &mut messages, &mut summary)?;
    }
    messages.sort_by(|left, right| {
        left.folder
            .cmp(&right.folder)
            .then_with(|| left.path.cmp(&right.path))
    });
    summary.messages = messages.len();
    Ok((messages, summary))
}

/// Формат хранения dovecot, при котором файл на диске не является RFC822.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum StorageEncoding {
    /// mail_crypt: файл начинается с `CRYPTED` и служебного байта.
    Encrypted,
    /// zlib_save=lz4: файл начинается с заголовка `Dovecot-LZ4\r`.
    Lz4,
}

/// Распознаёт зашифрованный или сжатый файл mailcow по первым октетам.
pub fn storage_encoding(path: &Path) -> io::Result<Option<StorageEncoding>> {
    let mut file = fs::File::open(path)?;
    let mut head = [0_u8; 12];
    let count = file.read(&mut head)?;
    if count >= 8 && &head[..7] == b"CRYPTED" && !head[7].is_ascii_graphic() {
        return Ok(Some(StorageEncoding::Encrypted));
    }
    if count == head.len() && &head == b"Dovecot-LZ4\r" {
        return Ok(Some(StorageEncoding::Lz4));
    }
    Ok(None)
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}
