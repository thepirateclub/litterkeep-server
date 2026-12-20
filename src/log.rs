//! Структурный журнал процесса: одно JSON-событие на строку и ротация по размеру.
//
// Журнал никогда не прерывает работу сервера: ошибка записи гасится, потому что
// потеря строки журнала не должна превращаться в отказ почтового обслуживания.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// Минимальный уровень детализации.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub enum Level {
    Error,
    Warn,
    Info,
    Debug,
}

impl Level {
    /// Принимает только документированные имена уровней.
    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "error" => Some(Self::Error),
            "warn" => Some(Self::Warn),
            "info" => Some(Self::Info),
            "debug" => Some(Self::Debug),
            _ => None,
        }
    }

    /// Имя уровня в JSON-поле `level`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Error => "error",
            Self::Warn => "warn",
            Self::Info => "info",
            Self::Debug => "debug",
        }
    }
}

/// Политика журнала: файл либо stderr, порог ротации и число поколений.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LogConfig {
    pub file: Option<PathBuf>,
    pub level: Level,
    pub max_bytes: u64,
    pub keep: usize,
}

impl Default for LogConfig {
    fn default() -> Self {
        Self {
            file: None,
            level: Level::Info,
            max_bytes: 16 * 1024 * 1024,
            keep: 5,
        }
    }
}

/// Владелец файла журнала и текущего размера для решения о ротации.
pub(crate) struct Logger {
    config: LogConfig,
    file: Option<File>,
    size: u64,
}

static LOGGER: OnceLock<Mutex<Logger>> = OnceLock::new();

/// Устанавливает журнал процесса; повторная установка не заменяет первый выбор.
pub fn install(config: LogConfig) -> io::Result<()> {
    let logger = Logger::open(config)?;
    let _ = LOGGER.set(Mutex::new(logger));
    Ok(())
}

/// Пишет событие, если уровень не ниже порога журнала.
pub fn event(level: Level, component: &str, message: &str, fields: &[(&str, &str)]) {
    match LOGGER.get() {
        Some(logger) => {
            if let Ok(mut guard) = logger.lock() {
                guard.write(level, component, message, fields);
            }
        }
        None => {
            if level <= Level::Info {
                let line = format_line(level, component, message, fields);
                let _ = writeln!(io::stderr(), "{line}");
            }
        }
    }
}

/// Событие уровня error.
pub fn error(component: &str, message: &str) {
    event(Level::Error, component, message, &[]);
}

/// Событие уровня warn.
pub fn warn(component: &str, message: &str) {
    event(Level::Warn, component, message, &[]);
}

/// Событие уровня info.
pub fn info(component: &str, message: &str) {
    event(Level::Info, component, message, &[]);
}

/// Событие уровня debug.
pub fn debug(component: &str, message: &str) {
    event(Level::Debug, component, message, &[]);
}

impl Logger {
    /// Открывает файл журнала в режиме добавления и запоминает его размер.
    pub(crate) fn open(config: LogConfig) -> io::Result<Self> {
        let mut config = config;
        // Ноль поколений оставил бы ротацию без верхней границы.
        config.keep = config.keep.max(1);
        let (file, size) = match config.file.as_ref() {
            Some(path) => {
                if let Some(parent) = path.parent()
                    && !parent.as_os_str().is_empty()
                {
                    fs::create_dir_all(parent)?;
                }
                let file = OpenOptions::new().create(true).append(true).open(path)?;
                let size = file.metadata()?.len();
                (Some(file), size)
            }
            None => (None, 0),
        };
        Ok(Self { config, file, size })
    }

    /// Записывает одну строку, ротируя файл при достижении порога.
    pub(crate) fn write(
        &mut self,
        level: Level,
        component: &str,
        message: &str,
        fields: &[(&str, &str)],
    ) {
        if level > self.config.level {
            return;
        }
        let line = format_line(level, component, message, fields);
        let _ = self.record(&line);
    }

    fn record(&mut self, line: &str) -> io::Result<()> {
        let Some(path) = self.config.file.clone() else {
            return writeln!(io::stderr(), "{line}");
        };
        let incoming = line.len() as u64 + 1;
        if self.size + incoming > self.config.max_bytes {
            self.rotate(&path)?;
        }
        let Some(file) = self.file.as_mut() else {
            return Err(io::Error::other("log file is closed"));
        };
        writeln!(file, "{line}")?;
        file.flush()?;
        self.size += incoming;
        Ok(())
    }

    /// Сдвигает поколения `.1 .. .keep` и начинает новый файл.
    fn rotate(&mut self, path: &Path) -> io::Result<()> {
        self.file = None;
        let oldest = rotated(path, self.config.keep);
        if oldest.exists() {
            fs::remove_file(&oldest)?;
        }
        for index in (1..self.config.keep).rev() {
            let from = rotated(path, index);
            if from.exists() {
                fs::rename(&from, rotated(path, index + 1))?;
            }
        }
        if path.exists() {
            fs::rename(path, rotated(path, 1))?;
        }
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        self.file = Some(file);
        self.size = 0;
        Ok(())
    }
}

/// Имя поколения ротации рядом с основным файлом.
fn rotated(path: &Path, index: usize) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(format!(".{index}"));
    PathBuf::from(name)
}

/// Собирает одну JSON-строку события без внешних зависимостей.
pub(crate) fn format_line(
    level: Level,
    component: &str,
    message: &str,
    fields: &[(&str, &str)],
) -> String {
    let mut line = String::with_capacity(96 + message.len());
    line.push('{');
    push_field(&mut line, "ts", &timestamp(), true);
    push_field(&mut line, "level", level.name(), false);
    push_field(&mut line, "component", component, false);
    push_field(&mut line, "message", message, false);
    for (key, value) in fields {
        push_field(&mut line, key, value, false);
    }
    line.push('}');
    line
}

fn push_field(line: &mut String, key: &str, value: &str, first: bool) {
    if !first {
        line.push(',');
    }
    line.push('"');
    escape(line, key);
    line.push_str("\":\"");
    escape(line, value);
    line.push('"');
}

/// Экранирует строку по правилам JSON без потери управляющих символов.
fn escape(out: &mut String, value: &str) {
    for symbol in value.chars() {
        match symbol {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            symbol if (symbol as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", symbol as u32));
            }
            symbol => out.push(symbol),
        }
    }
}

/// Текущее время в ISO 8601 UTC с точностью до секунды.
fn timestamp() -> String {
    let seconds = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|value| value.as_secs())
        .unwrap_or_default();
    crate::smtp_trace::iso8601_utc(seconds)
}

#[cfg(test)]
#[path = "log_tests.rs"]
mod tests;
