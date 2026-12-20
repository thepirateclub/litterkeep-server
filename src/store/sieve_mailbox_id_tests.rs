//! RFC 9042 mailboxid: устойчивость MAILBOXID и доставка по нему.

use super::*;

fn folder_id(store: &mut Store, account: &str, name: &str) -> u64 {
    store
        .folders(account)
        .expect("folders")
        .into_iter()
        .find(|folder| folder.name == name)
        .expect("folder")
        .id
}

#[test]
fn mailboxid_survives_rename_and_is_not_reused() {
    let root = directory();
    let mut store = Store::open(&root).expect("open");
    let id = folder_id(&mut store, "bob", "Archive");
    let mailbox_id = crate::mailbox_id::for_folder("bob", id);
    assert_eq!(
        store
            .folder_name_by_mailbox_id("bob", &mailbox_id)
            .as_deref(),
        Some("Archive")
    );
    assert!(
        store
            .folder_name_by_mailbox_id("alice", &mailbox_id)
            .is_none()
    );
    store
        .rename_folder("bob", "Archive", "Reviews")
        .expect("rename");
    assert_eq!(
        store
            .folder_name_by_mailbox_id("bob", &mailbox_id)
            .as_deref(),
        Some("Reviews")
    );
    store.delete_folder("bob", "Reviews").expect("delete");
    assert!(
        store
            .folder_name_by_mailbox_id("bob", &mailbox_id)
            .is_none()
    );
    let recreated = store.create_folder("bob", "Reviews").expect("recreate");
    let new_id = crate::mailbox_id::for_folder("bob", recreated.id);
    assert_ne!(mailbox_id, new_id);
    assert_eq!(
        store.folder_name_by_mailbox_id("bob", &new_id).as_deref(),
        Some("Reviews")
    );
    close(root, store);
}

#[test]
fn sieve_fileinto_mailboxid_follows_rename_and_create_fallback() {
    let root = directory();
    let mut store = Store::open(&root).expect("open");
    let created = store.create_folder("bob", "Target").expect("target");
    let target_id = crate::mailbox_id::for_folder("bob", created.id);
    let script = format!(
        "require [\"fileinto\", \"mailbox\", \"mailboxid\"]; if mailboxidexists \"{target_id}\" {{ fileinto :mailboxid \"{target_id}\" :create \"Ignored\"; }} else {{ fileinto :create \"Fallback\"; }}"
    );
    activate(&mut store, "mailboxid", &script);
    store
        .rename_folder("bob", "Target", "Renamed")
        .expect("rename");
    deliver(&mut store, b"Subject: mailboxid one\r\n\r\nbody");
    assert_eq!(folder_count(&mut store, "Renamed"), 1);
    assert!(!store.folder_exists("bob", "Ignored"));
    assert!(!store.folder_exists("bob", "Fallback"));
    assert_eq!(folder_count(&mut store, "INBOX"), 0);
    store.delete_folder("bob", "Renamed").expect("delete");
    deliver(&mut store, b"Subject: mailboxid two\r\n\r\nbody");
    assert_eq!(folder_count(&mut store, "Fallback"), 1);
    assert_eq!(folder_count(&mut store, "INBOX"), 0);
    close(root, store);
}
