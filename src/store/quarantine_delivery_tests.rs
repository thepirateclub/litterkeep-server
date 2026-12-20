//! Проверки карантинной доставки без исполнения Sieve.

use crate::store::Store;
use std::time::{SystemTime, UNIX_EPOCH};

fn directory(name: &str) -> std::path::PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    std::env::temp_dir().join(format!(
        "litterkeep-quarantine-{name}-{}-{stamp}",
        std::process::id()
    ))
}

fn message() -> Vec<u8> {
    b"Subject: quarantined\r\n\r\nbody".to_vec()
}

#[test]
fn quarantined_message_lands_in_junk_only() {
    let root = directory("junk");
    let mut store = Store::open(&root).expect("store");
    let transaction = store
        .deliver_quarantine_many(
            &["bob".to_owned()],
            "alice@example.test",
            &["bob@litterkeep.test".to_owned()],
            &message(),
            None,
        )
        .expect("deliver");
    assert!(transaction > 0);
    assert!(store.messages("bob").expect("inbox").is_empty());
    let junk = store.snapshot_folder("bob", "Junk").expect("junk");
    assert_eq!(junk.snapshot.messages.len(), 1);
    drop(store);
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn quarantine_does_not_execute_the_active_sieve_script() {
    let root = directory("sieve");
    let mut store = Store::open(&root).expect("store");
    store
        .put_sieve_script(
            "bob",
            "invoices",
            "require [\"fileinto\"]; fileinto \"Invoices\";".to_owned(),
        )
        .expect("script");
    store
        .activate_sieve_script("bob", Some("invoices"))
        .expect("activate");
    store
        .deliver_quarantine_many(
            &["bob".to_owned()],
            "alice@example.test",
            &["bob@litterkeep.test".to_owned()],
            &message(),
            None,
        )
        .expect("deliver");
    assert!(store.messages("bob").expect("inbox").is_empty());
    let invoices = store.snapshot_folder("bob", "Invoices").expect("invoices");
    assert!(invoices.snapshot.messages.is_empty());
    let junk = store.snapshot_folder("bob", "Junk").expect("junk");
    assert_eq!(junk.snapshot.messages.len(), 1);
    assert!(store.pending_outbound().expect("queue").is_empty());
    drop(store);
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn duplicated_recipients_publish_one_junk_copy() {
    let root = directory("duplicate");
    let mut store = Store::open(&root).expect("store");
    store
        .deliver_quarantine_many(
            &["bob".to_owned(), "bob".to_owned()],
            "alice@example.test",
            &[
                "bob@litterkeep.test".to_owned(),
                "bob@litterkeep.test".to_owned(),
            ],
            &message(),
            None,
        )
        .expect("deliver");
    let junk = store.snapshot_folder("bob", "Junk").expect("junk");
    assert_eq!(junk.snapshot.messages.len(), 1);
    drop(store);
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn mismatched_envelope_is_rejected_before_publication() {
    let root = directory("mismatch");
    let mut store = Store::open(&root).expect("store");
    let result = store.deliver_quarantine_many(
        &["bob".to_owned()],
        "alice@example.test",
        &["alice@litterkeep.test".to_owned()],
        &message(),
        None,
    );
    assert!(result.is_err());
    let junk = store.snapshot_folder("bob", "Junk").expect("junk");
    assert!(junk.snapshot.messages.is_empty());
    drop(store);
    std::fs::remove_dir_all(root).expect("cleanup");
}
