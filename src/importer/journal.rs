//! Возобновляемый журнал импорта.
//!
//! Запись появляется только после успешной публикации сообщения, поэтому
//! повторный запуск продолжает работу, а не дублирует уже доставленное.

use super::maildir::SourceMessage;
use std::collections::HashSet;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

const MAX_ID: usize = 120;

/// Журнал одного импорта: ключ источника и transaction Store.
#[derive(Debug)]
pub struct Journal {
    path: Option<PathBuf>,
    seen: HashSet<String>,
    file: Option<File>,
}

impl Journal {
    /// Открывает журнал в каталоге данных, читая уже зафиксированные ключи.
    pub fn open(data_dir: &Path, id: &str) -> io::Result<Self> {
        if id.is_empty() || id.len() > MAX_ID {
            return Err(invalid("journal id length is out of range"));
        }
        let directory = data_dir.join("imports");
        fs::create_dir_all(&directory)?;
        let path = directory.join(format!("{}.journal", file_name(id)));
        let mut seen = HashSet::new();
        if let Ok(text) = fs::read_to_string(&path) {
            for line in text.lines() {
                if let Some((key, _)) = line.rsplit_once('\t') {
                    seen.insert(key.to_owned());
                }
            }
        }
        let file = OpenOptions::new().create(true).append(true).open(&path)?;
        Ok(Self {
            path: Some(path),
            seen,
            file: Some(file),
        })
    }

    /// Журнал без записи для режима dry-run.
    pub fn disabled() -> Self {
        Self {
            path: None,
            seen: HashSet::new(),
            file: None,
        }
    }

    /// Сообщает, что сообщение уже опубликовано этим журналом.
    pub fn contains(&self, key: &str) -> bool {
        self.seen.contains(key)
    }

    /// Фиксирует ключ источника после успешной публикации.
    pub fn record(&mut self, key: &str, transaction: u64) -> io::Result<()> {
        let Some(file) = self.file.as_mut() else {
            return Ok(());
        };
        writeln!(file, "{key}\t{transaction}")?;
        file.sync_all()?;
        self.seen.insert(key.to_owned());
        Ok(())
    }

    /// Путь журнала для отчёта.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Ключ источника: относительный путь, размер и время модификации.
    pub fn key(root: &Path, message: &SourceMessage) -> String {
        let relative = message.path.strip_prefix(root).unwrap_or(&message.path);
        let encoded = relative
            .to_string_lossy()
            .bytes()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>();
        format!("{encoded}:{}:{}", message.size, message.modified)
    }
}

/// Кодирует id в безопасное имя файла: адреса содержат `@` и точки.
fn file_name(id: &str) -> String {
    let mut encoded = String::new();
    for byte in id.bytes() {
        match byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'_' | b'-') {
            true => encoded.push(byte as char),
            false => encoded.push_str(&format!("%{byte:02x}")),
        }
    }
    encoded
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}
