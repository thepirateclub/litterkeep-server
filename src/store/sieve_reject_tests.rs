//! RFC 5429 reject/ereject: граница Store и исход доставки по recipients.

use super::*;
use crate::store::{RecipientRejection, SieveDeliveryOutcome};

fn activate_account(store: &mut Store, account: &str, name: &str, source: &str) {
    store
        .put_sieve_script(account, name, source.into())
        .expect("put");
    store
        .activate_sieve_script(account, Some(name))
        .expect("activate");
}

fn deliver_outcome(
    store: &mut Store,
    accounts: &[&str],
    recipients: &[&str],
    message: &[u8],
) -> SieveDeliveryOutcome {
    let accounts: Vec<String> = accounts.iter().map(|value| (*value).to_owned()).collect();
    let recipients: Vec<String> = recipients.iter().map(|value| (*value).to_owned()).collect();
    store
        .deliver_sieve_many_outcome(
            &accounts,
            "alice@litterkeep.test",
            &recipients,
            message,
            None,
        )
        .expect("outcome")
}

fn account_folder_count(store: &mut Store, account: &str, folder: &str) -> usize {
    store
        .snapshot_folder(account, folder)
        .expect("snapshot")
        .snapshot
        .messages
        .len()
}

#[test]
fn ascii_reject_refuses_all_recipients_without_local_writes() {
    let root = directory();
    let mut store = Store::open(&root).expect("open");
    activate_account(
        &mut store,
        "bob",
        "reject",
        "require \"reject\"; reject \"policy refused\";",
    );
    let outcome = deliver_outcome(
        &mut store,
        &["bob"],
        &["bob@litterkeep.test"],
        b"Subject: reject\r\n\r\nbody",
    );
    assert_eq!(
        outcome,
        SieveDeliveryOutcome::Refused {
            rejections: vec![RecipientRejection {
                recipient_index: 0,
                reason: "policy refused".to_owned(),
                extended: false,
            }],
        }
    );
    assert_eq!(account_folder_count(&mut store, "bob", "INBOX"), 0);
    assert!(
        store
            .sieve_diagnostics("bob")
            .expect("diagnostics")
            .is_empty()
    );
    assert!(store.pending_outbound().expect("outbound").is_empty());
    close(root, store);
}

#[test]
fn ereject_non_ascii_reason_stays_extended_for_protocol_fallback() {
    let root = directory();
    let mut store = Store::open(&root).expect("open");
    activate_account(
        &mut store,
        "bob",
        "ereject",
        "require \"ereject\"; ereject \"отказ\";",
    );
    let outcome = deliver_outcome(
        &mut store,
        &["bob"],
        &["bob@litterkeep.test"],
        b"Subject: ereject\r\n\r\nbody",
    );
    assert_eq!(
        outcome,
        SieveDeliveryOutcome::Refused {
            rejections: vec![RecipientRejection {
                recipient_index: 0,
                reason: "отказ".to_owned(),
                extended: true,
            }],
        }
    );
    assert_eq!(account_folder_count(&mut store, "bob", "INBOX"), 0);
    close(root, store);
}

#[test]
fn reject_non_ascii_reason_returns_accepted_with_rejected_recipient() {
    let root = directory();
    let mut store = Store::open(&root).expect("open");
    activate_account(
        &mut store,
        "bob",
        "reject",
        "require \"reject\"; reject \"отказ\";",
    );
    let outcome = deliver_outcome(
        &mut store,
        &["bob"],
        &["bob@litterkeep.test"],
        b"Subject: fallback\r\n\r\nbody",
    );
    assert_eq!(
        outcome,
        SieveDeliveryOutcome::Accepted {
            transaction_id: 0,
            rejected: vec![RecipientRejection {
                recipient_index: 0,
                reason: "отказ".to_owned(),
                extended: false,
            }],
        }
    );
    assert_eq!(account_folder_count(&mut store, "bob", "INBOX"), 0);
    close(root, store);
}

#[test]
fn partial_reject_keeps_message_for_other_recipient_and_reports_rejected_index() {
    let root = directory();
    let mut store = Store::open(&root).expect("open");
    activate_account(
        &mut store,
        "bob",
        "reject",
        "require \"reject\"; reject \"blocked here\";",
    );
    activate_account(&mut store, "carol", "accept", "keep;");
    let outcome = deliver_outcome(
        &mut store,
        &["bob", "carol"],
        &["bob@litterkeep.test", "carol@litterkeep.test"],
        b"Subject: partial\r\n\r\nbody",
    );
    match outcome {
        SieveDeliveryOutcome::Accepted {
            transaction_id,
            rejected,
        } => {
            assert!(transaction_id > 0);
            assert_eq!(
                rejected,
                vec![RecipientRejection {
                    recipient_index: 0,
                    reason: "blocked here".to_owned(),
                    extended: false,
                }]
            );
        }
        other => panic!("unexpected outcome: {other:?}"),
    }
    assert_eq!(account_folder_count(&mut store, "bob", "INBOX"), 0);
    assert_eq!(account_folder_count(&mut store, "carol", "INBOX"), 1);
    close(root, store);
}
