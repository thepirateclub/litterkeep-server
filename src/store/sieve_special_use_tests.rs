//! RFC 8579 special-use: specialuse_exists и fileinto :specialuse через Store.

use super::*;

#[test]
fn fileinto_special_use_resolves_the_catalog_mailbox() {
    let root = directory();
    let mut store = Store::open(&root).expect("open");
    activate(
        &mut store,
        "special-use",
        "require [\"fileinto\", \"special-use\"]; fileinto :specialuse \"\\\\Archive\" \"Fallback\";",
    );
    deliver(&mut store, b"Subject: archive\r\n\r\nbody");
    assert_eq!(folder_count(&mut store, "Archive"), 1);
    assert_eq!(folder_count(&mut store, "INBOX"), 0);
    close(root, store);
}

#[test]
fn fileinto_special_use_prefers_the_named_default_mailbox() {
    let root = directory();
    let mut store = Store::open(&root).expect("open");
    store
        .create_special_folder("bob", "Archive2", crate::store::SpecialUse::Archive)
        .expect("create special folder");
    activate(
        &mut store,
        "special-use-default",
        "require [\"fileinto\", \"special-use\"]; fileinto :specialuse \"\\\\Archive\" \"Archive2\";",
    );
    deliver(&mut store, b"Subject: archive2\r\n\r\nbody");
    assert_eq!(folder_count(&mut store, "Archive2"), 1);
    assert_eq!(folder_count(&mut store, "Archive"), 0);
    close(root, store);
}

#[test]
fn specialuse_exists_reads_the_store_catalog() {
    let root = directory();
    let mut store = Store::open(&root).expect("open");
    activate(
        &mut store,
        "specialuse-exists",
        "require [\"fileinto\", \"special-use\"]; if specialuse_exists \"Archive\" \"\\\\archive\" { fileinto \"Invoices\"; } else { discard; }",
    );
    deliver(&mut store, b"Subject: typed\r\n\r\nbody");
    assert_eq!(folder_count(&mut store, "Invoices"), 1);

    activate(
        &mut store,
        "specialuse-any",
        "require [\"special-use\"]; if specialuse_exists [\"\\\\Sent\", \"\\\\Junk\"] { discard; } else { keep; }",
    );
    deliver(&mut store, b"Subject: any\r\n\r\nbody");
    assert_eq!(folder_count(&mut store, "INBOX"), 0);

    activate(
        &mut store,
        "specialuse-missing",
        "require [\"special-use\"]; if specialuse_exists \"NoSuch\" \"\\\\Archive\" { discard; } else { keep; }",
    );
    deliver(&mut store, b"Subject: missing\r\n\r\nbody");
    assert_eq!(folder_count(&mut store, "INBOX"), 1);
    close(root, store);
}

#[test]
fn fileinto_special_use_falls_back_to_default_and_creates_it() {
    let root = directory();
    let mut store = Store::open(&root).expect("open");
    activate(
        &mut store,
        "special-use-fallback",
        "require [\"fileinto\", \"mailbox\", \"special-use\"]; fileinto :specialuse \"\\\\Important\" :create \"Fallback\";",
    );
    deliver(&mut store, b"Subject: fallback\r\n\r\nbody");
    assert_eq!(folder_count(&mut store, "Fallback"), 1);
    close(root, store);
}
