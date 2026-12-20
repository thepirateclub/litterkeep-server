//! Проверки административного слоя поверх реестра и credentials.

use super::Admin;
use crate::accounts::{Accounts, AuthOutcome};
use crate::registry::{DomainKind, Registry};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn temporary_root(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    std::env::temp_dir().join(format!("litterkeep-admin-{name}-{nanos}"))
}

fn cleanup(root: &Path) {
    let _ = fs::remove_dir_all(root);
}

fn admin_with_domain(name: &str) -> (PathBuf, Admin) {
    let root = temporary_root(name);
    let mut admin = Admin::open(&root).expect("open admin");
    admin
        .put_domain("example.com", DomainKind::Owned, true, None)
        .expect("primary domain");
    (root, admin)
}

/// Первый боевой домен заменяет встроенный профиль и в памяти, и после перезапуска.
#[test]
fn first_custom_domain_replaces_builtin_profile_everywhere() {
    let (root, admin) = admin_with_domain("replace-builtin");
    let names: Vec<String> = admin
        .listing()
        .domains
        .iter()
        .map(|domain| domain.name.clone())
        .collect();
    assert_eq!(names, vec!["example.com".to_owned()]);
    let reloaded = Admin::open(&root).expect("reload");
    let reloaded_names: Vec<String> = reloaded
        .listing()
        .domains
        .iter()
        .map(|domain| domain.name.clone())
        .collect();
    assert_eq!(reloaded_names, vec!["example.com".to_owned()]);
    assert!(
        !Registry::load(&root)
            .expect("registry")
            .owns("litterkeep.test")
    );
    cleanup(&root);
}

/// Одноранговый домен не может остаться единственным доменом сервера.
#[test]
fn peer_domain_without_owned_domain_is_rejected() {
    let root = temporary_root("peer-only");
    let mut admin = Admin::open(&root).expect("open admin");
    assert!(
        admin
            .put_domain("peer.example", DomainKind::Peer, false, None)
            .is_err()
    );
    assert!(
        Registry::load(&root)
            .expect("registry")
            .owns("litterkeep.test")
    );
    cleanup(&root);
}

/// Имя домена с символом @ не принимается.
#[test]
fn domain_name_with_at_sign_is_rejected() {
    let root = temporary_root("domain-at");
    let mut admin = Admin::open(&root).expect("open admin");
    assert!(
        admin
            .put_domain("user@example.com", DomainKind::Owned, true, None)
            .is_err()
    );
    cleanup(&root);
}

/// Последний обслуживаемый домен удалить нельзя.
#[test]
fn last_owned_domain_cannot_be_removed() {
    let (root, mut admin) = admin_with_domain("last-domain");
    assert!(admin.remove_domain("example.com").is_err());
    cleanup(&root);
}

/// Учётная запись требует смены пароля до доступа к почте.
#[test]
fn account_requires_password_change_until_cleared() {
    let (root, mut admin) = admin_with_domain("must-change");
    admin
        .add_account("alice@example.com", b"temporary-password", 0, true)
        .expect("create account");
    let accounts = Accounts::open(&root).expect("accounts");
    assert_eq!(
        accounts
            .authenticate_outcome("alice@example.com", b"temporary-password")
            .expect("outcome"),
        AuthOutcome::MustChangePassword
    );
    assert!(
        !accounts
            .authenticate("alice@example.com", b"temporary-password")
            .expect("authenticate")
    );
    admin
        .set_password("alice@example.com", b"new-password", true)
        .expect("change password");
    let accounts = Accounts::open(&root).expect("reopen accounts");
    assert_eq!(
        accounts
            .authenticate_outcome("alice@example.com", b"new-password")
            .expect("outcome"),
        AuthOutcome::Accepted
    );
    assert!(
        !accounts
            .authenticate("alice@example.com", b"temporary-password")
            .expect("old password")
    );
    cleanup(&root);
}

/// Удаление учётной записи снимает credentials и запись реестра.
#[test]
fn removing_account_drops_record_and_credentials() {
    let (root, mut admin) = admin_with_domain("remove-account");
    admin
        .add_account("alice@example.com", b"password-value", 0, false)
        .expect("create account");
    admin
        .remove_account("alice@example.com")
        .expect("remove account");
    let accounts = Accounts::open(&root).expect("accounts");
    assert!(!accounts.exists("alice@example.com"));
    assert!(
        Registry::load(&root)
            .expect("registry")
            .account("alice@example.com")
            .is_none()
    );
    cleanup(&root);
}

/// Учётная запись не создаётся поверх legacy-ключа основного домена.
#[test]
fn legacy_account_blocks_new_address_until_migration() {
    let (root, mut admin) = admin_with_domain("legacy-conflict");
    Accounts::open(&root)
        .expect("accounts")
        .create("alice", b"legacy-password")
        .expect("legacy account");
    let error = admin
        .add_account("alice@example.com", b"other-password", 0, false)
        .expect_err("legacy conflict");
    assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
    cleanup(&root);
}

/// Алиас доставляет на целевую учётную запись, но не является логином.
#[test]
fn alias_delivers_to_target_account() {
    let (root, mut admin) = admin_with_domain("alias");
    admin
        .add_account("alice@example.com", b"password-value", 0, false)
        .expect("account");
    admin
        .add_alias("sales@example.com", "alice@example.com")
        .expect("alias");
    let registry = Registry::load(&root).expect("registry");
    assert_eq!(
        registry.resolve_recipient("sales", "example.com"),
        Some("alice@example.com".into())
    );
    assert_eq!(registry.resolve_login("sales@example.com"), None);
    assert!(admin.remove_alias("sales@example.com").expect("remove"));
    cleanup(&root);
}

/// Квота и состояние учётной записи меняются без пересоздания.
#[test]
fn quota_and_enabled_state_are_updated() {
    let (root, mut admin) = admin_with_domain("quota");
    admin
        .add_account("alice@example.com", b"password-value", 0, false)
        .expect("account");
    admin
        .set_quota("alice@example.com", 1_048_576)
        .expect("quota");
    admin
        .set_enabled("alice@example.com", false)
        .expect("disable");
    let registry = Registry::load(&root).expect("registry");
    let account = registry.account("alice@example.com").expect("record");
    assert_eq!(account.quota_bytes, 1_048_576);
    assert!(!account.enabled);
    assert_eq!(registry.resolve_recipient("alice", "example.com"), None);
    cleanup(&root);
}

/// Учётная запись чужого домена не создаётся.
#[test]
fn account_for_foreign_domain_is_rejected() {
    let (root, mut admin) = admin_with_domain("foreign-domain");
    assert!(
        admin
            .add_account("alice@other.test", b"password-value", 0, false)
            .is_err()
    );
    cleanup(&root);
}
