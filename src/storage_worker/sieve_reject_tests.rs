//! Сквозные проверки RFC 5429 reject/ereject через единственного Store owner.

use super::*;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

fn root(name: &str) -> std::path::PathBuf {
    std::env::temp_dir().join(format!(
        "litterkeep-worker-{name}-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos()
    ))
}

fn default_dsn(sender: &str) -> crate::smtp::DsnEnvelope {
    crate::smtp::DsnEnvelope {
        reverse_path: sender.to_owned(),
        mail: Default::default(),
        recipients: Vec::new(),
    }
}

fn activate(root: &std::path::Path, account: &str, source: &str) {
    let mut store = Store::open(root).expect("store");
    store
        .put_sieve_script(account, "policy", source.into())
        .expect("put");
    store
        .activate_sieve_script(account, Some("policy"))
        .expect("activate");
}

fn append_request(
    request_id: u64,
    sender: &str,
    recipients: &[(&str, &str)],
    dsn: crate::smtp::DsnEnvelope,
) -> Request {
    Request::AppendMany(Box::new(SmtpDeliveryRequest {
        request_id,
        mailboxes: recipients
            .iter()
            .map(|(account, _)| (*account).to_owned())
            .collect(),
        envelope_recipients: recipients
            .iter()
            .map(|(_, address)| (*address).to_owned())
            .collect(),
        envelope_sender: sender.to_owned(),
        dsn,
        bytes: b"Subject: reject\r\n\r\nbody".to_vec(),
        context: Default::default(),
    }))
}

fn receive(worker: &StorageWorker) -> Response {
    let deadline = Instant::now() + std::time::Duration::from_secs(60);
    loop {
        match worker.try_response() {
            Ok(response) => return response,
            Err(TryRecvError::Empty) if Instant::now() < deadline => {
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            Err(error) => panic!("storage completion was not produced: {error}"),
        }
    }
}

#[test]
fn single_recipient_ascii_reject_returns_550_with_enhanced_status() {
    let root = root("sieve-reject-550");
    let accounts = Accounts::open(&root).expect("accounts");
    accounts.create("bob", b"test-password").expect("bob");
    activate(
        &root,
        "bob",
        "require \"reject\"; reject \"policy refused\";",
    );
    let worker = StorageWorker::start(&root, 4).expect("worker");
    worker
        .submit(append_request(
            11,
            "alice@litterkeep.test",
            &[("bob", "bob@litterkeep.test")],
            default_dsn("alice@litterkeep.test"),
        ))
        .expect("submit");
    let response = receive(&worker);
    assert!(matches!(
        response,
        Response::DeliveryRefused { request_id: 11, code: 550, ref reason }
            if reason == "5.7.1 policy refused"
    ));
    worker.shutdown();
    let store = Store::open(&root).expect("reopen");
    assert!(store.messages("bob").expect("messages").is_empty());
    drop(store);
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn ereject_non_ascii_reason_returns_ascii_fallback_550() {
    let root = root("sieve-ereject-fallback");
    let accounts = Accounts::open(&root).expect("accounts");
    accounts.create("bob", b"test-password").expect("bob");
    activate(&root, "bob", "require \"ereject\"; ereject \"отказ\";");
    let worker = StorageWorker::start(&root, 4).expect("worker");
    worker
        .submit(append_request(
            12,
            "alice@litterkeep.test",
            &[("bob", "bob@litterkeep.test")],
            default_dsn("alice@litterkeep.test"),
        ))
        .expect("submit");
    let response = receive(&worker);
    assert!(matches!(
        response,
        Response::DeliveryRefused { request_id: 12, code: 550, ref reason }
            if reason == "5.7.1 message refused by recipient policy"
    ));
    worker.shutdown();
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn reject_non_ascii_reason_accepts_message_and_sends_failure_dsn() {
    let root = root("sieve-reject-non-ascii");
    let accounts = Accounts::open(&root).expect("accounts");
    accounts.create("alice", b"test-password").expect("alice");
    accounts.create("bob", b"test-password").expect("bob");
    activate(&root, "bob", "require \"reject\"; reject \"отказ\";");
    let worker = StorageWorker::start(&root, 4).expect("worker");
    worker
        .submit(append_request(
            13,
            "alice@litterkeep.test",
            &[("bob", "bob@litterkeep.test")],
            default_dsn("alice@litterkeep.test"),
        ))
        .expect("submit");
    assert!(matches!(
        receive(&worker),
        Response::Appended {
            request_id: 13,
            result: Ok(_)
        }
    ));
    worker.shutdown();
    let store = Store::open(&root).expect("reopen");
    assert!(store.messages("bob").expect("messages").is_empty());
    assert_rejection_dsn(
        &store,
        &[
            "Action: failed",
            "Status: 5.7.1",
            "отказ",
            "bob@litterkeep.test",
        ],
    );
    drop(store);
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn partial_reject_keeps_recipient_and_queues_failure_dsn_to_local_sender() {
    let root = root("sieve-partial-reject");
    let accounts = Accounts::open(&root).expect("accounts");
    accounts.create("alice", b"test-password").expect("alice");
    accounts.create("bob", b"test-password").expect("bob");
    accounts.create("carol", b"test-password").expect("carol");
    activate(
        &root,
        "bob",
        "require \"reject\"; reject \"blocked by policy\";",
    );
    activate(&root, "carol", "keep;");
    let worker = StorageWorker::start(&root, 4).expect("worker");
    worker
        .submit(append_request(
            14,
            "alice@litterkeep.test",
            &[
                ("bob", "bob@litterkeep.test"),
                ("carol", "carol@litterkeep.test"),
            ],
            default_dsn("alice@litterkeep.test"),
        ))
        .expect("submit");
    assert!(matches!(
        receive(&worker),
        Response::Appended {
            request_id: 14,
            result: Ok(_)
        }
    ));
    worker.shutdown();
    let mut store = Store::open(&root).expect("reopen");
    assert!(store.messages("bob").expect("bob").is_empty());
    assert_eq!(
        store
            .snapshot_folder("carol", "INBOX")
            .expect("carol")
            .snapshot
            .messages
            .len(),
        1
    );
    assert_rejection_dsn(
        &store,
        &[
            "Action: failed",
            "Status: 5.7.1",
            "blocked by policy",
            "bob@litterkeep.test",
        ],
    );
    drop(store);
    std::fs::remove_dir_all(root).expect("cleanup");
}

#[test]
fn notify_never_suppresses_sieve_rejection_dsn() {
    let root = root("sieve-reject-notify-never");
    let accounts = Accounts::open(&root).expect("accounts");
    accounts.create("alice", b"test-password").expect("alice");
    accounts.create("bob", b"test-password").expect("bob");
    accounts.create("carol", b"test-password").expect("carol");
    activate(
        &root,
        "bob",
        "require \"reject\"; reject \"blocked by policy\";",
    );
    activate(&root, "carol", "keep;");
    let dsn = crate::smtp::DsnEnvelope {
        reverse_path: "alice@litterkeep.test".into(),
        mail: Default::default(),
        recipients: vec![
            crate::smtp::RcptTo {
                address: "bob@litterkeep.test".into(),
                dsn: crate::smtp::RecipientDsn {
                    notify: Some(crate::smtp::NotifyPolicy::Never),
                    original_recipient: None,
                },
            },
            crate::smtp::RcptTo {
                address: "carol@litterkeep.test".into(),
                dsn: Default::default(),
            },
        ],
    };
    let worker = StorageWorker::start(&root, 4).expect("worker");
    worker
        .submit(append_request(
            15,
            "alice@litterkeep.test",
            &[
                ("bob", "bob@litterkeep.test"),
                ("carol", "carol@litterkeep.test"),
            ],
            dsn,
        ))
        .expect("submit");
    assert!(matches!(
        receive(&worker),
        Response::Appended {
            request_id: 15,
            result: Ok(_)
        }
    ));
    worker.shutdown();
    let mut store = Store::open(&root).expect("reopen");
    assert!(store.messages("alice").expect("alice").is_empty());
    assert_eq!(
        store
            .snapshot_folder("carol", "INBOX")
            .expect("carol")
            .snapshot
            .messages
            .len(),
        1
    );
    drop(store);
    std::fs::remove_dir_all(root).expect("cleanup");
}

fn assert_rejection_dsn(store: &Store, expected: &[&str]) {
    let messages = store.messages("alice").expect("alice messages");
    assert_eq!(messages.len(), 1, "expected one rejection DSN");
    let bytes = &messages[0].bytes;
    for needle in expected {
        assert!(
            bytes
                .windows(needle.len())
                .any(|window| window == needle.as_bytes()),
            "DSN is missing {needle:?}"
        );
    }
}
