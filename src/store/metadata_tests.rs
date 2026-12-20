//! RFC 5464: durable metadata entries переживают reopen и удаляются NIL.

use super::Store;
use std::fs;
use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

fn directory() -> PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    std::env::temp_dir().join(format!("litterkeep-metadata-{nonce}"))
}

#[test]
fn entries_survive_reopen_and_delete_without_touching_other_mailboxes() {
    let root = directory();
    let mut store = Store::open(&root).expect("store");
    store
        .set_mailbox_metadata(
            "bob",
            "INBOX",
            &[
                ("/private/comment".to_owned(), Some(b"hello".to_vec())),
                ("/shared/label".to_owned(), Some(b"x".to_vec())),
            ],
        )
        .expect("set");
    assert_eq!(
        store
            .mailbox_metadata(
                "bob",
                "INBOX",
                &[
                    "/private/comment".to_owned(),
                    "/shared/label".to_owned(),
                    "/private/missing".to_owned(),
                ],
            )
            .expect("get"),
        vec![
            ("/private/comment".to_owned(), b"hello".to_vec()),
            ("/shared/label".to_owned(), b"x".to_vec()),
        ]
    );
    store
        .set_mailbox_metadata("bob", "INBOX", &[("/private/comment".to_owned(), None)])
        .expect("delete");
    drop(store);

    let mut store = Store::open(&root).expect("reopen");
    assert_eq!(
        store
            .mailbox_metadata(
                "bob",
                "INBOX",
                &["/private/comment".to_owned(), "/shared/label".to_owned()],
            )
            .expect("get"),
        vec![("/shared/label".to_owned(), b"x".to_vec())]
    );
    assert!(
        store
            .mailbox_metadata("bob", "Archive", &["/shared/label".to_owned()])
            .expect("other mailbox")
            .is_empty()
    );
    drop(store);
    let _ = fs::remove_dir_all(root);
}

#[test]
fn invalid_entries_and_oversized_values_are_rejected_without_poisoning() {
    let root = directory();
    let mut store = Store::open(&root).expect("store");
    for entry in ["/public/x", "/private/x*", "/private/", "/private/a//b"] {
        assert!(
            store
                .set_mailbox_metadata("bob", "INBOX", &[(entry.to_owned(), Some(b"v".to_vec()))],)
                .is_err(),
            "accepted invalid entry {entry}"
        );
    }
    assert!(
        store
            .set_mailbox_metadata(
                "bob",
                "INBOX",
                &[("/private/x".to_owned(), Some(vec![b'x'; 4097]))],
            )
            .is_err()
    );
    assert!(
        store
            .mailbox_metadata("bob", "INBOX", &["/public/x".to_owned()])
            .is_err()
    );
    store
        .set_mailbox_metadata(
            "bob",
            "INBOX",
            &[("/private/ok".to_owned(), Some(b"v".to_vec()))],
        )
        .expect("writer stays usable");
    drop(store);
    let _ = fs::remove_dir_all(root);
}
