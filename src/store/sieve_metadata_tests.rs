//! RFC 5490 mboxmetadata: metadata tests читают durable Store annotations.

use super::*;

#[test]
fn metadata_test_delivers_by_durable_mailbox_annotation() {
    let root = directory();
    let mut store = Store::open(&root).expect("open");
    store
        .set_mailbox_metadata(
            "bob",
            "INBOX",
            &[("/private/kind".to_owned(), Some(b"Invoice".to_vec()))],
        )
        .expect("set metadata");
    activate(
        &mut store,
        "metadata",
        "require [\"fileinto\", \"mboxmetadata\"]; if metadata :is \"INBOX\" \"/private/kind\" \"invoice\" { fileinto \"Invoices\"; } else { discard; }",
    );
    deliver(&mut store, b"Subject: annotated\r\n\r\nbody");
    assert_eq!(folder_count(&mut store, "Invoices"), 1);
    assert_eq!(folder_count(&mut store, "INBOX"), 0);
    close(root, store);
}

#[test]
fn metadataexists_reads_all_annotations_through_the_store() {
    let root = directory();
    let mut store = Store::open(&root).expect("open");
    store
        .set_mailbox_metadata(
            "bob",
            "INBOX",
            &[("/private/kind".to_owned(), Some(b"invoice".to_vec()))],
        )
        .expect("set partial metadata");
    activate(
        &mut store,
        "metadataexists",
        "require [\"mboxmetadata\"]; if metadataexists \"INBOX\" [\"/private/kind\", \"/shared/label\"] { discard; } else { keep; }",
    );
    deliver(&mut store, b"Subject: partial\r\n\r\nbody");
    assert_eq!(folder_count(&mut store, "INBOX"), 1);

    store
        .set_mailbox_metadata(
            "bob",
            "INBOX",
            &[("/shared/label".to_owned(), Some(b"x".to_vec()))],
        )
        .expect("set second metadata");
    deliver(&mut store, b"Subject: complete\r\n\r\nbody");
    assert_eq!(folder_count(&mut store, "INBOX"), 1);
    close(root, store);
}

#[test]
fn metadata_of_a_missing_mailbox_does_not_match() {
    let root = directory();
    let mut store = Store::open(&root).expect("open");
    store
        .set_mailbox_metadata(
            "bob",
            "Orphan",
            &[("/private/kind".to_owned(), Some(b"invoice".to_vec()))],
        )
        .expect("set orphan metadata");
    activate(
        &mut store,
        "orphan-metadata",
        "require [\"mboxmetadata\"]; if metadata \"Orphan\" \"/private/kind\" \"invoice\" { discard; } else { keep; }",
    );
    deliver(&mut store, b"Subject: no folder\r\n\r\nbody");
    assert_eq!(folder_count(&mut store, "INBOX"), 1);
    close(root, store);
}
