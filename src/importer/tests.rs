//! Тесты импортёра: разбор источника, запись в Store и возобновление.

use super::journal::Journal;
use super::mailcow;
use super::maildir;
use super::{ImportOptions, ImportReport, import_maildir, import_sieve_directory, plan_maildir};
use crate::mail_flags::{MessageFlags, SystemFlag};
use crate::store::Store;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

static COUNTER: AtomicU64 = AtomicU64::new(1);

/// Уникальный временный каталог одного теста.
fn temporary(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    let unique = COUNTER.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!("litterkeep-{name}-{nanos}-{unique}"))
}

/// Создаёт каталог Maildir с заданными файлами.
fn maildir_tree(root: &Path, files: &[(&str, &str)]) {
    for sub in ["cur", "new", "tmp"] {
        fs::create_dir_all(root.join(sub)).expect("maildir directory");
    }
    for (relative, content) in files {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("parent directory");
        fs::write(path, content).expect("message file");
    }
}

#[test]
fn info_letters_map_to_system_flags_and_unknown_are_counted() {
    let info = maildir::parse_name("1700000000.M1P1.host:2,SFR");
    assert!(info.flags.contains(SystemFlag::Seen));
    assert!(info.flags.contains(SystemFlag::Flagged));
    assert!(info.flags.contains(SystemFlag::Answered));
    assert!(!info.flags.contains(SystemFlag::Draft));
    assert_eq!(info.unknown, 0);

    let unknown = maildir::parse_name("1700000000.M2P1.host:2,SP");
    assert!(unknown.flags.contains(SystemFlag::Seen));
    assert_eq!(unknown.unknown, 1);

    let plain = maildir::parse_name("1700000000.M3P1.host");
    assert_eq!(plain.unknown, 0);
    assert_eq!(plain.flags, MessageFlags::default());
}

#[test]
fn scan_reads_inbox_and_subfolders_but_ignores_tmp() {
    let root = temporary("scan");
    maildir_tree(
        &root,
        &[
            ("new/first", "one"),
            ("cur/second:2,S", "two"),
            ("tmp/third", "three"),
            (".Sent/cur/sent:2,FS", "four"),
            (".INBOX.Child/cur/child", "five"),
        ],
    );
    let (messages, summary) = maildir::scan(&root).expect("scan");
    assert_eq!(summary.messages, 4);
    assert_eq!(summary.folders, 3);
    assert_eq!(summary.unknown_flag_letters, 0);
    let folders = messages
        .iter()
        .map(|message| message.folder.as_str())
        .collect::<Vec<_>>();
    assert_eq!(folders, ["", "", "INBOX/Child", "Sent"]);
    let _ = fs::remove_dir_all(root);
}

// Двоеточие info-части Maildir недопустимо в имени файла на NTFS, поэтому
// проверка флагов источника выполняется только на Unix-файловых системах.
#[cfg(unix)]
#[test]
fn import_publishes_messages_and_resume_skips_them() {
    let source = temporary("import-source");
    maildir_tree(
        &source,
        &[
            ("new/first", "Subject: one\n\nbody"),
            ("cur/second:2,S", "Subject: two\n\nbody"),
            (".Sent/cur/sent:2,FS", "Subject: three\n\nbody"),
        ],
    );
    let data = temporary("import-data");
    let options = ImportOptions::new(false);
    let mut journal = Journal::open(&data, "bob@example.test").expect("journal");
    let mut store = Store::open(&data).expect("store");
    let report = import_maildir(&mut store, "bob", &source, &mut journal, options).expect("import");
    assert_eq!(report.messages, 3);
    assert_eq!(report.skipped, 0);
    // Sent уже существует как стандартная папка, поэтому новая не создаётся.
    assert_eq!(report.folders_created, 0);

    let inbox = store.snapshot_folder("bob", "INBOX").expect("inbox");
    assert_eq!(inbox.snapshot.messages.len(), 2);
    let seen = inbox
        .snapshot
        .messages
        .iter()
        .filter(|message| message.flags.contains(SystemFlag::Seen))
        .count();
    assert_eq!(seen, 1);
    let sent = store.snapshot_folder("bob", "Sent").expect("sent");
    assert_eq!(sent.snapshot.messages.len(), 1);
    assert!(
        sent.snapshot.messages[0]
            .flags
            .contains(SystemFlag::Flagged)
    );
    drop(store);

    let mut reopened = Store::open(&data).expect("reopen");
    let mut journal = Journal::open(&data, "bob@example.test").expect("journal reopen");
    let again = import_maildir(&mut reopened, "bob", &source, &mut journal, options)
        .expect("second import");
    assert_eq!(again.messages, 0);
    assert_eq!(again.skipped, 3);
    let inbox = reopened
        .snapshot_folder("bob", "INBOX")
        .expect("inbox again");
    assert_eq!(inbox.snapshot.messages.len(), 2);
    drop(reopened);
    let _ = fs::remove_dir_all(source);
    let _ = fs::remove_dir_all(data);
}

/// Тот же сценарий без info-части: работает на любой файловой системе.
#[test]
fn import_without_info_names_resumes_without_duplicates() {
    let source = temporary("portable-source");
    maildir_tree(
        &source,
        &[
            ("new/first", "Subject: one"),
            ("cur/second", "Subject: two"),
            (".Sent/cur/sent", "Subject: three"),
        ],
    );
    let data = temporary("portable-data");
    let options = ImportOptions::new(false);
    let mut journal = Journal::open(&data, "bob@example.test").expect("journal");
    let mut store = Store::open(&data).expect("store");
    let report = import_maildir(&mut store, "bob", &source, &mut journal, options).expect("import");
    assert_eq!(report.messages, 3);
    assert_eq!(report.skipped, 0);
    assert_eq!(report.folders_created, 0);
    // INTERNALDATE берётся из времени модификации файла источника.
    let expected = fs::metadata(source.join("new").join("first"))
        .expect("source metadata")
        .modified()
        .expect("mtime")
        .duration_since(UNIX_EPOCH)
        .expect("epoch")
        .as_secs();
    let inbox_dates = store
        .snapshot_folder("bob", "INBOX")
        .expect("inbox dates")
        .snapshot
        .messages
        .iter()
        .map(|message| message.internal_date.unix_seconds() as u64)
        .collect::<Vec<_>>();
    assert!(inbox_dates.contains(&expected), "{inbox_dates:?}");
    assert_eq!(
        store
            .snapshot_folder("bob", "INBOX")
            .expect("inbox")
            .snapshot
            .messages
            .len(),
        2
    );
    assert_eq!(
        store
            .snapshot_folder("bob", "Sent")
            .expect("sent")
            .snapshot
            .messages
            .len(),
        1
    );
    drop(store);

    let mut reopened = Store::open(&data).expect("reopen");
    let mut journal = Journal::open(&data, "bob@example.test").expect("journal reopen");
    let again = import_maildir(&mut reopened, "bob", &source, &mut journal, options)
        .expect("second import");
    assert_eq!(again.messages, 0);
    assert_eq!(again.skipped, 3);
    assert_eq!(
        reopened
            .snapshot_folder("bob", "INBOX")
            .expect("inbox again")
            .snapshot
            .messages
            .len(),
        2
    );
    drop(reopened);
    let _ = fs::remove_dir_all(source);
    let _ = fs::remove_dir_all(data);
}

/// Письмо больше предела запуска считается в oversize и не публикуется.
#[test]
fn oversize_message_is_skipped_by_the_run_limit() {
    let source = temporary("oversize-source");
    maildir_tree(
        &source,
        &[("new/small", "tiny"), ("new/large", "0123456789")],
    );
    let data = temporary("oversize-data");
    let options = ImportOptions {
        dry_run: false,
        max_message_size: Some(5),
    };
    let mut journal = Journal::open(&data, "bob").expect("journal");
    let mut store = Store::open(&data).expect("store");
    let report = import_maildir(&mut store, "bob", &source, &mut journal, options).expect("import");
    assert_eq!(report.messages, 1);
    assert_eq!(report.oversize, 1);
    assert_eq!(
        store
            .snapshot_folder("bob", "INBOX")
            .expect("inbox")
            .snapshot
            .messages
            .len(),
        1
    );
    drop(store);
    let _ = fs::remove_dir_all(source);
    let _ = fs::remove_dir_all(data);
}

#[test]
fn archives_folder_is_renamed_to_the_standard_archive() {
    let source = temporary("archives-source");
    maildir_tree(&source, &[(".Archives/cur/one", "body")]);
    let data = temporary("archives-data");
    let options = ImportOptions::new(false);
    let mut journal = Journal::open(&data, "bob").expect("journal");
    let mut store = Store::open(&data).expect("store");
    let report = import_maildir(&mut store, "bob", &source, &mut journal, options).expect("import");
    assert_eq!(report.folders_renamed, 1);
    assert_eq!(report.folders_created, 0);
    let archive = store.snapshot_folder("bob", "Archive").expect("archive");
    assert_eq!(archive.snapshot.messages.len(), 1);
    drop(store);
    let _ = fs::remove_dir_all(source);
    let _ = fs::remove_dir_all(data);
}

#[test]
fn import_restores_crlf_line_endings_for_maildir_messages() {
    let source = temporary("crlf-source");
    maildir_tree(
        &source,
        &[
            ("new/one", "From: a@b\nSubject: lf\n\nbody\n"),
            ("new/two", "From: c@d\r\nSubject: crlf\r\n\r\nbody\r\n"),
        ],
    );
    let data = temporary("crlf-data");
    let mut journal = Journal::open(&data, "bob").expect("journal");
    let mut store = Store::open(&data).expect("store");
    let report = import_maildir(
        &mut store,
        "bob",
        &source,
        &mut journal,
        ImportOptions::new(false),
    )
    .expect("import");
    assert_eq!(report.messages, 2);
    let inbox = store.snapshot_folder("bob", "INBOX").expect("inbox");
    assert_eq!(inbox.snapshot.messages.len(), 2);
    assert_eq!(
        inbox.snapshot.messages[0].bytes.as_slice(),
        b"From: a@b\r\nSubject: lf\r\n\r\nbody\r\n"
    );
    assert_eq!(
        inbox.snapshot.messages[1].bytes.as_slice(),
        b"From: c@d\r\nSubject: crlf\r\n\r\nbody\r\n"
    );
    drop(store);
    let _ = fs::remove_dir_all(source);
    let _ = fs::remove_dir_all(data);
}

#[test]
fn encrypted_and_lz4_maildir_files_are_counted_and_not_imported() {
    let source = temporary("encoded-source");
    maildir_tree(
        &source,
        &[
            ("new/plain", "Subject: plain\r\n\r\nbody\r\n"),
            ("new/encrypted", "CRYPTED\u{3}\u{7}\u{2}rest"),
            ("new/compressed", "Dovecot-LZ4\rrest"),
        ],
    );
    let report = plan_maildir(&source, ImportOptions::new(true)).expect("plan");
    assert_eq!(report.messages, 1);
    assert_eq!(report.encrypted, 1);
    assert_eq!(report.compressed, 1);
    let data = temporary("encoded-data");
    let mut journal = Journal::open(&data, "bob").expect("journal");
    let mut store = Store::open(&data).expect("store");
    let report = import_maildir(
        &mut store,
        "bob",
        &source,
        &mut journal,
        ImportOptions::new(false),
    )
    .expect("import");
    assert_eq!(report.messages, 1);
    assert_eq!(report.encrypted, 1);
    assert_eq!(report.compressed, 1);
    let inbox = store.snapshot_folder("bob", "INBOX").expect("inbox");
    assert_eq!(inbox.snapshot.messages.len(), 1);
    drop(store);
    let _ = fs::remove_dir_all(source);
    let _ = fs::remove_dir_all(data);
}

#[test]
fn plan_reports_source_without_touching_the_data_directory() {
    let source = temporary("plan-source");
    maildir_tree(&source, &[("new/one", "body"), ("cur/two:2,S", "body")]);
    let data = temporary("plan-data");
    let report = plan_maildir(&source, ImportOptions::new(true)).expect("plan");
    assert_eq!(report.messages, 2);
    assert_eq!(report.folders, 1);
    assert!(!data.exists());
    let _ = fs::remove_dir_all(source);
}

#[test]
fn sieve_directory_imports_valid_scripts_and_counts_rejected() {
    let directory = temporary("sieve");
    fs::create_dir_all(&directory).expect("sieve directory");
    fs::write(
        directory.join("filter.sieve"),
        "if header :is \"Subject\" \"x\" { keep; }\r\n",
    )
    .expect("valid script");
    fs::write(directory.join("broken.sieve"), "if header { keep;").expect("broken script");
    let data = temporary("sieve-data");
    let mut store = Store::open(&data).expect("store");
    let mut report = ImportReport::default();
    import_sieve_directory(
        &mut store,
        "bob",
        &directory,
        None,
        ImportOptions::new(false),
        &mut report,
    )
    .expect("sieve import");
    assert_eq!(report.sieve_scripts, 1);
    assert_eq!(report.sieve_rejected, 1);
    assert_eq!(store.sieve_scripts("bob").len(), 1);
    drop(store);
    let _ = fs::remove_dir_all(directory);
    let _ = fs::remove_dir_all(data);
}

#[test]
fn sieve_directory_activates_the_named_mailcow_script() {
    let directory = temporary("sieve-active");
    fs::create_dir_all(&directory).expect("sieve directory");
    fs::write(
        directory.join("mailcow.sieve"),
        "if header :is \"Subject\" \"x\" { keep; }\r\n",
    )
    .expect("active script");
    fs::write(
        directory.join("other.sieve"),
        "if header :is \"Subject\" \"y\" { keep; }\r\n",
    )
    .expect("other script");
    let data = temporary("sieve-active-data");
    let mut store = Store::open(&data).expect("store");
    let mut report = ImportReport::default();
    import_sieve_directory(
        &mut store,
        "bob",
        &directory,
        Some("mailcow"),
        ImportOptions::new(false),
        &mut report,
    )
    .expect("sieve import");
    assert_eq!(report.sieve_scripts, 2);
    assert_eq!(report.sieve_rejected, 0);
    let active = store.active_sieve_script("bob").expect("active lookup");
    assert_eq!(
        active.map(|(_, source)| source),
        Some("if header :is \"Subject\" \"x\" { keep; }\r\n".to_owned())
    );
    drop(store);
    let _ = fs::remove_dir_all(directory);
    let _ = fs::remove_dir_all(data);
}

#[test]
fn mailcow_layout_and_alias_export_are_parsed() {
    let vmail = temporary("vmail");
    let bob = vmail.join("example.test").join("bob");
    maildir_tree(&bob.join("Maildir"), &[("new/one", "body")]);
    fs::create_dir_all(bob.join("sieve")).expect("sieve directory");
    fs::create_dir_all(vmail.join("example.test").join("alice")).expect("empty account");
    fs::create_dir_all(vmail.join("sieve")).expect("vmail sieve root");
    fs::write(
        vmail.join("sieve").join("bob@example.test.sieve"),
        "keep;\r\n",
    )
    .expect("regular active path");
    fs::write(
        vmail.join("sieve").join("global_sieve_before.sieve"),
        "keep;\r\n",
    )
    .expect("global sieve file");
    let layout = mailcow::discover(&vmail).expect("discover");
    assert_eq!(layout.domains, ["example.test"]);
    assert_eq!(layout.accounts.len(), 1);
    assert_eq!(layout.accounts[0].address, "bob@example.test");
    assert!(layout.accounts[0].sieve.is_some());
    assert!(
        layout.accounts[0].active_sieve.is_none(),
        "regular file is not a Pigeonhole active symlink"
    );
    assert_eq!(
        mailcow::script_name_from_target(Path::new(
            "/var/vmail/example.test/bob/sieve/mailcow.sieve"
        )),
        Some("mailcow".to_owned())
    );
    assert_eq!(
        mailcow::script_name_from_target(Path::new("/var/vmail/sieve/notes.txt")),
        None
    );

    let export = vmail.join("alias.tsv");
    let line = "sales@example.test\tbob@example.test,carol@example.test";
    fs::write(&export, format!("{line}\n\n\n")).expect("alias export");
    let aliases = mailcow::read_aliases(&export).expect("aliases");
    assert_eq!(
        aliases,
        [
            (
                "sales@example.test".to_owned(),
                "bob@example.test".to_owned()
            ),
            (
                "sales@example.test".to_owned(),
                "carol@example.test".to_owned()
            ),
        ]
    );

    let broken = vmail.join("broken.tsv");
    let bad = "sales@example.test bob@example.test\n";
    fs::write(&broken, bad).expect("broken export");
    assert!(mailcow::read_aliases(&broken).is_err());
    let _ = fs::remove_dir_all(vmail);
}

#[cfg(unix)]
#[test]
fn mailcow_active_sieve_symlink_names_the_active_script() {
    let vmail = temporary("vmail-active-link");
    let bob = vmail.join("example.test").join("bob");
    maildir_tree(&bob, &[("new/one", "body")]);
    fs::create_dir_all(bob.join("sieve")).expect("script directory");
    let script = bob.join("sieve").join("mailcow.sieve");
    fs::write(&script, "keep;\r\n").expect("script");
    fs::create_dir_all(vmail.join("sieve")).expect("active link directory");
    std::os::unix::fs::symlink(&script, vmail.join("sieve").join("bob@example.test.sieve"))
        .expect("active symlink");
    let layout = mailcow::discover(&vmail).expect("discover");
    assert_eq!(layout.accounts.len(), 1);
    assert_eq!(layout.accounts[0].active_sieve.as_deref(), Some("mailcow"));
    let _ = fs::remove_dir_all(vmail);
}

#[test]
fn journal_rejects_empty_id_and_encodes_addresses() {
    let data = temporary("journal");
    assert!(Journal::open(&data, "").is_err());
    let journal = Journal::open(&data, "bob@example.test").expect("journal");
    let path = journal.path().expect("path").to_path_buf();
    let name = path
        .file_name()
        .expect("file name")
        .to_string_lossy()
        .into_owned();
    assert!(!name.contains("@"));
    drop(journal);
    let _ = fs::remove_dir_all(data);
}

#[test]
fn scan_rejects_directory_without_maildir_shape() {
    let root = temporary("not-maildir");
    fs::create_dir_all(&root).expect("directory");
    let error: io::Error = maildir::scan(&root).expect_err("not a maildir");
    assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
    let _ = fs::remove_dir_all(root);
}
