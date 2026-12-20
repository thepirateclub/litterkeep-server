//! RFC 5173 body test через Store delivery с raw телом письма.

use super::*;

#[test]
fn body_rule_reads_delivered_message_raw_and_files_matching_mailbox() {
    let root = directory();
    let mut store = Store::open(&root).expect("open");
    activate(
        &mut store,
        "body-invoices",
        "require [\"body\", \"fileinto\"]; if body :text :contains \"invoice-token\" { fileinto \"Invoices\"; } else { keep; }",
    );
    deliver(
        &mut store,
        b"Subject: ordinary\r\n\r\nprefix invoice-token suffix",
    );
    deliver(
        &mut store,
        b"Subject: invoice-token\r\n\r\nno token in body",
    );
    deliver(&mut store, b"Subject: plain\r\n\r\nnothing here");
    assert_eq!(folder_count(&mut store, "Invoices"), 1);
    assert_eq!(folder_count(&mut store, "INBOX"), 2);
    close(root, store);
}
