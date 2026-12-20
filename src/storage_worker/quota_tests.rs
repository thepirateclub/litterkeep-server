//! RFC 9208: отчёт квоты владельца читает реестр и фактическое использование.

use super::quota::{account_quota, report};
use super::{Accounts, Store};
use crate::admin::Admin;
use crate::registry::DomainKind;
use std::time::{SystemTime, UNIX_EPOCH};

fn directory() -> std::path::PathBuf {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    std::env::temp_dir().join(format!("litterkeep-quota-report-{nonce}"))
}

#[test]
fn report_reports_explicit_quota_and_current_usage() {
    let root = directory();
    let mut admin = Admin::open(&root).expect("admin");
    admin
        .put_domain("example.com", DomainKind::Owned, true, None)
        .expect("domain");
    admin
        .add_account("alice@example.com", b"password-value", 4096, false)
        .expect("account");

    let accounts = Accounts::open(&root).expect("accounts");
    let mut store = Store::open(&root).expect("store");
    let key = accounts.resolve("alice@example.com").expect("owner key");

    let empty = report(&mut store, &accounts, &key)
        .expect("report")
        .expect("configured quota");
    assert_eq!(empty.usage_bytes, 0);
    assert_eq!(empty.limit_bytes, 4096);

    store.append(&key, b"12345").expect("append");
    let used = report(&mut store, &accounts, &key)
        .expect("report")
        .expect("configured quota");
    assert_eq!(used.usage_bytes, 5);
    assert_eq!(used.limit_bytes, 4096);

    drop(store);
    let _ = std::fs::remove_dir_all(root);
}

#[test]
fn report_without_any_quota_matches_the_effective_limit() {
    let root = directory();
    let accounts = Accounts::open(&root).expect("accounts");
    let mut store = Store::open(&root).expect("store");

    let missing = report(&mut store, &accounts, "missing").expect("report");
    assert_eq!(missing.is_some(), account_quota(&accounts, "missing") != 0);

    drop(store);
    let _ = std::fs::remove_dir_all(root);
}
