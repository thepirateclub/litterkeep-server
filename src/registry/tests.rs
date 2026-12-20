//! Проверки реестра доменов, учётных записей и алиасов.

use super::{Account, Alias, Domain, DomainKind, Registry};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

fn temporary_root(name: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("clock")
        .as_nanos();
    std::env::temp_dir().join(format!("litterkeep-registry-{name}-{nanos}"))
}

fn owned(name: &str, primary: bool) -> Domain {
    Domain {
        name: name.to_owned(),
        kind: DomainKind::Owned,
        primary,
        catch_all: None,
    }
}

fn account(address: &str, key: &str) -> Account {
    Account {
        address: address.to_owned(),
        key: key.to_owned(),
        must_change_password: false,
        quota_bytes: 0,
        enabled: true,
    }
}

fn cleanup(root: &Path) {
    let _ = fs::remove_dir_all(root);
}

/// Встроенный профиль сохраняет короткие и полные логины старых данных.
#[test]
fn builtin_profile_resolves_legacy_logins() {
    let registry = Registry::builtin();
    assert_eq!(registry.resolve_login("alice"), Some("alice".into()));
    assert_eq!(
        registry.resolve_login("alice@litterkeep.test"),
        Some("alice".into())
    );
    assert_eq!(
        registry.resolve_recipient("alice", "litterkeep.test"),
        Some("alice".into())
    );
    assert_eq!(registry.resolve_login("alice@example.test"), None);
    assert_eq!(registry.resolve_recipient("alice", "example.test"), None);
    assert!(registry.owns("test"));
    assert!(registry.is_peer("peer.test"));
    assert_eq!(registry.primary_domain(), "litterkeep.test");
}

/// Пустой каталог данных читается как встроенный профиль.
#[test]
fn empty_directory_loads_builtin_profile() {
    let root = temporary_root("empty");
    let registry = Registry::load(&root).expect("load empty registry");
    assert_eq!(registry.resolve_login("alice"), Some("alice".into()));
    assert_eq!(
        registry.resolve_login("alice@litterkeep.test"),
        Some("alice".into())
    );
    assert!(registry.accounts().next().is_none());
    cleanup(&root);
}

/// Первый явный домен заменяет встроенный профиль и в памяти, и на диске.
#[test]
fn first_custom_domain_replaces_builtin_profile() {
    let root = temporary_root("custom-domain");
    let mut registry = Registry::load(&root).expect("load");
    registry
        .put_domain(owned("example.com", true))
        .expect("put domain");
    assert!(!registry.owns("litterkeep.test"));
    assert_eq!(registry.resolve_recipient("alice", "litterkeep.test"), None);
    assert_eq!(registry.primary_domain(), "example.com");
    let reloaded = Registry::load(&root).expect("reload");
    assert!(!reloaded.owns("litterkeep.test"));
    assert!(reloaded.owns("example.com"));
    assert!(!reloaded.is_peer("peer.test"));
    cleanup(&root);
}

/// Одинаковый local-part в двух доменах даёт разных владельцев.
#[test]
fn same_local_part_in_two_domains_keeps_distinct_owners() {
    let root = temporary_root("two-domains");
    let mut registry = Registry::load(&root).expect("load");
    registry
        .put_domain(owned("example.com", true))
        .expect("first domain");
    registry
        .put_domain(owned("second.test", false))
        .expect("second domain");
    registry
        .put_account(account("alice@example.com", "alice@example.com"))
        .expect("first account");
    registry
        .put_account(account("alice@second.test", "alice@second.test"))
        .expect("second account");
    assert_eq!(
        registry.resolve_recipient("alice", "example.com"),
        Some("alice@example.com".into())
    );
    assert_eq!(
        registry.resolve_recipient("alice", "second.test"),
        Some("alice@second.test".into())
    );
    assert_eq!(
        registry.resolve_login("alice@example.com"),
        Some("alice@example.com".into())
    );
    let reloaded = Registry::load(&root).expect("reload");
    assert_eq!(
        reloaded.resolve_recipient("alice", "second.test"),
        Some("alice@second.test".into())
    );
    cleanup(&root);
}

/// Неосновной домен без записи отклоняется, а не делит ящик с основным.
#[test]
fn secondary_domain_without_record_is_rejected() {
    let root = temporary_root("secondary");
    let mut registry = Registry::load(&root).expect("load");
    registry
        .put_domain(owned("example.com", true))
        .expect("primary");
    registry
        .put_domain(owned("second.test", false))
        .expect("secondary");
    registry
        .put_account(account("alice@example.com", "alice@example.com"))
        .expect("account");
    assert_eq!(registry.resolve_recipient("alice", "second.test"), None);
    cleanup(&root);
}

/// Пока в реестре нет учётных записей, любой свой домен даёт короткий ключ.
#[test]
fn pure_legacy_profile_maps_every_owned_domain_to_short_key() {
    let root = temporary_root("legacy-profile");
    let registry = Registry::load(&root).expect("load");
    assert_eq!(
        registry.resolve_recipient("bob", "test"),
        Some("bob".into())
    );
    assert_eq!(
        registry.resolve_recipient("bob", "xn--bcher-kva.test"),
        Some("bob".into())
    );
    cleanup(&root);
}

/// Появление записей оставляет короткий ключ только основному домену.
#[test]
fn records_limit_legacy_fallback_to_primary_domain() {
    let root = temporary_root("legacy-limit");
    let mut registry = Registry::load(&root).expect("load");
    registry
        .put_domain(owned("example.com", true))
        .expect("primary");
    registry
        .put_domain(owned("second.test", false))
        .expect("secondary");
    registry
        .put_account(account("alice@second.test", "alice@second.test"))
        .expect("account");
    assert_eq!(
        registry.resolve_recipient("bob", "example.com"),
        Some("bob".into())
    );
    assert_eq!(registry.resolve_recipient("bob", "second.test"), None);
    cleanup(&root);
}

/// Алиас перенаправляет доставку, а цикл алиасов не зацикливает сервер.
#[test]
fn alias_resolves_and_loop_is_bounded() {
    let root = temporary_root("alias");
    let mut registry = Registry::load(&root).expect("load");
    registry
        .put_domain(owned("example.com", true))
        .expect("domain");
    registry
        .put_account(account("alice@example.com", "alice@example.com"))
        .expect("account");
    registry
        .put_alias(Alias {
            address: "sales@example.com".into(),
            target: "alice@example.com".into(),
        })
        .expect("alias");
    assert_eq!(
        registry.resolve_recipient("sales", "example.com"),
        Some("alice@example.com".into())
    );
    assert_eq!(registry.resolve_login("sales@example.com"), None);
    registry
        .put_alias(Alias {
            address: "loop-a@example.com".into(),
            target: "loop-b@example.com".into(),
        })
        .expect("first loop alias");
    registry
        .put_alias(Alias {
            address: "loop-b@example.com".into(),
            target: "loop-a@example.com".into(),
        })
        .expect("second loop alias");
    assert_eq!(registry.resolve_recipient("loop-a", "example.com"), None);
    cleanup(&root);
}

/// Catch-all домена принимает неизвестный local-part.
#[test]
fn catch_all_receives_unknown_local_part() {
    let root = temporary_root("catch-all");
    let mut registry = Registry::load(&root).expect("load");
    registry
        .put_domain(Domain {
            name: "example.com".into(),
            kind: DomainKind::Owned,
            primary: true,
            catch_all: Some("archive@example.com".into()),
        })
        .expect("domain");
    registry
        .put_account(account("archive@example.com", "archive@example.com"))
        .expect("account");
    assert_eq!(
        registry.resolve_recipient("unknown", "example.com"),
        Some("archive@example.com".into())
    );
    // Логин не получает catch-all: неизвестный local-part основного домена
    // разрешается только в legacy-ключ, существование которого проверяет Accounts.
    assert_eq!(
        registry.resolve_login("unknown@example.com"),
        Some("unknown".into())
    );
    cleanup(&root);
}

/// Отключённая учётная запись не получает почту и не принимает вход.
#[test]
fn disabled_account_is_not_resolved() {
    let root = temporary_root("disabled");
    let mut registry = Registry::load(&root).expect("load");
    registry
        .put_domain(owned("example.com", true))
        .expect("domain");
    let mut record = account("alice@example.com", "alice@example.com");
    record.enabled = false;
    registry.put_account(record).expect("account");
    assert_eq!(registry.resolve_recipient("alice", "example.com"), None);
    assert_eq!(registry.resolve_login("alice@example.com"), None);
    cleanup(&root);
}

/// Политика учётной записи переживает перезапуск.
#[test]
fn account_policy_survives_reload() {
    let root = temporary_root("policy");
    let mut registry = Registry::load(&root).expect("load");
    registry
        .put_domain(owned("example.com", true))
        .expect("domain");
    let mut record = account("alice@example.com", "owner-alice");
    record.must_change_password = true;
    record.quota_bytes = 1_048_576;
    registry.put_account(record).expect("account");
    let reloaded = Registry::load(&root).expect("reload");
    let stored = reloaded
        .account("alice@example.com")
        .expect("account record");
    assert!(stored.must_change_password);
    assert_eq!(stored.quota_bytes, 1_048_576);
    assert_eq!(stored.key, "owner-alice");
    assert_eq!(
        reloaded.resolve_recipient("alice", "example.com"),
        Some("owner-alice".into())
    );
    cleanup(&root);
}

/// Неканонический адрес не публикуется.
#[test]
fn non_canonical_address_is_rejected() {
    let root = temporary_root("canonical");
    let mut registry = Registry::load(&root).expect("load");
    registry
        .put_domain(owned("example.com", true))
        .expect("domain");
    assert!(
        registry
            .put_account(account("Alice@Example.COM", "Alice@Example.COM"))
            .is_err()
    );
    cleanup(&root);
}

/// Повреждённая запись отвергается контрольной суммой.
#[test]
fn corrupted_record_is_rejected() {
    let root = temporary_root("corrupt");
    let mut registry = Registry::load(&root).expect("load");
    registry
        .put_domain(owned("example.com", true))
        .expect("domain");
    registry
        .put_account(account("alice@example.com", "alice@example.com"))
        .expect("account");
    let directory = root.join("registry").join("accounts");
    let mut corrupted = false;
    for entry in fs::read_dir(&directory).expect("read records") {
        let path = entry.expect("entry").path();
        if path.extension().and_then(|value| value.to_str()) != Some("account") {
            continue;
        }
        let mut text = fs::read_to_string(&path).expect("record text");
        text = text.replace("enabled=1", "enabled=0");
        fs::write(&path, text).expect("write corrupted record");
        corrupted = true;
    }
    assert!(corrupted, "account record must exist");
    assert!(Registry::load(&root).is_err());
    cleanup(&root);
}

/// Неизвестное поле отвергается даже при верной контрольной сумме.
#[test]
fn unknown_field_is_rejected() {
    let root = temporary_root("unknown-field");
    let directory = root.join("registry").join("accounts");
    fs::create_dir_all(&directory).expect("create directory");
    let body = concat!(
        "litterkeep-registry v1 account\n",
        "address=alice@example.com\n",
        "key=alice@example.com\n",
        "must_change_password=0\n",
        "quota_bytes=0\n",
        "enabled=1\n",
        "unexpected=1\n"
    );
    let text = format!("{body}checksum={:016x}\n", checksum(body.as_bytes()));
    let name = super::record::hex_name("alice@example.com", "account");
    fs::write(directory.join(name), text).expect("write record");
    assert!(Registry::load(&root).is_err());
    cleanup(&root);
}

/// Удаление домена возвращает встроенный профиль, как и пустой диск.
#[test]
fn removing_last_domain_restores_builtin_profile() {
    let root = temporary_root("remove-domain");
    let mut registry = Registry::load(&root).expect("load");
    registry
        .put_domain(owned("example.com", true))
        .expect("domain");
    assert!(registry.remove_domain("example.com").expect("remove"));
    assert!(registry.owns("litterkeep.test"));
    assert!(
        Registry::load(&root)
            .expect("reload")
            .owns("litterkeep.test")
    );
    cleanup(&root);
}

/// FNV-1a 64 совпадает с контрольной суммой записи.
fn checksum(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325_u64;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}
