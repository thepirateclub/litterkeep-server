//! Проверки формата строки журнала и ротации поколений.

use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(1);

fn directory(case: &str) -> PathBuf {
    let path = std::env::temp_dir().join(format!(
        "litterkeep-log-{case}-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed)
    ));
    let _ = fs::remove_dir_all(&path);
    fs::create_dir_all(&path).expect("directory");
    path
}

fn config(path: &Path, max_bytes: u64, keep: usize, level: Level) -> LogConfig {
    LogConfig {
        file: Some(path.to_path_buf()),
        level,
        max_bytes,
        keep,
    }
}

#[test]
fn line_is_one_json_object_with_escaped_values() {
    let line = format_line(
        Level::Warn,
        "reactor",
        "quote \" and newline \n",
        &[("peer", "127.0.0.1:25")],
    );
    assert!(line.starts_with('{'));
    assert!(line.ends_with('}'));
    assert!(line.contains("\"level\":\"warn\""));
    assert!(line.contains("\"component\":\"reactor\""));
    assert!(line.contains("quote \\\" and newline \\n"));
    assert!(line.contains("\"peer\":\"127.0.0.1:25\""));
    assert!(!line.contains('\n'));
}

#[test]
fn levels_are_parsed_by_documented_names_only() {
    assert_eq!(Level::parse("error"), Some(Level::Error));
    assert_eq!(Level::parse("debug"), Some(Level::Debug));
    assert_eq!(Level::parse("trace"), None);
    assert!(Level::Error < Level::Info);
}

#[test]
fn threshold_drops_quieter_events() {
    let root = directory("threshold");
    let path = root.join("server.log");
    let mut logger = Logger::open(config(&path, 4096, 3, Level::Info)).expect("logger");
    logger.write(Level::Debug, "reactor", "hidden", &[]);
    logger.write(Level::Error, "reactor", "visible", &[]);
    let text = fs::read_to_string(&path).expect("log");
    assert!(text.contains("visible"));
    assert!(!text.contains("hidden"));
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn rotation_keeps_bounded_generations() {
    let root = directory("rotation");
    let path = root.join("server.log");
    let mut logger = Logger::open(config(&path, 64, 2, Level::Info)).expect("logger");
    for index in 0..8 {
        logger.write(Level::Info, "reactor", &format!("event {index}"), &[]);
    }
    let first = fs::read_to_string(&path).expect("current");
    let older = fs::read_to_string(rotated(&path, 1)).expect("first generation");
    assert!(!first.is_empty());
    assert!(!older.is_empty());
    assert!(!rotated(&path, 3).exists());
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn existing_file_is_appended_without_losing_history() {
    let root = directory("append");
    let path = root.join("server.log");
    fs::write(&path, "previous\n").expect("seed");
    let mut logger = Logger::open(config(&path, 4096, 2, Level::Info)).expect("logger");
    logger.write(Level::Info, "reactor", "fresh", &[]);
    let text = fs::read_to_string(&path).expect("log");
    assert!(text.starts_with("previous\n"));
    assert!(text.contains("fresh"));
    fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn event_without_installation_never_panics() {
    event(
        Level::Error,
        "test",
        "uninstalled logger",
        &[("key", "value")],
    );
}
