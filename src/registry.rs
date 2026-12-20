//! Долговечный реестр доменов, учётных записей и алиасов сервера.
//!
//! Реестр отделён от credentials: он описывает только маршрутизацию и политику
//! учётки, а секреты по-прежнему принадлежат `Accounts`. Пустой реестр доменов
//! означает встроенный тестовый профиль, поэтому старые данные и проверки не
//! меняют поведение.

#[path = "registry/record.rs"]
mod record;
#[cfg(test)]
#[path = "registry/tests.rs"]
mod tests;

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock, PoisonError, RwLock};

/// Домен, которому принадлежат учётные записи без явного домена.
pub const DEFAULT_PRIMARY_DOMAIN: &str = "litterkeep.test";
const BUILTIN_OWNED: [&str; 3] = ["test", "litterkeep.test", "xn--bcher-kva.test"];
const BUILTIN_PEER: [&str; 1] = ["peer.test"];
const MAX_ALIAS_DEPTH: usize = 8;

/// Роль домена в локальной маршрутизации.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DomainKind {
    Owned,
    Peer,
}

/// Один домен сервера.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Domain {
    pub name: String,
    pub kind: DomainKind,
    pub primary: bool,
    /// Адрес, принимающий письма для неизвестных local-part этого домена.
    pub catch_all: Option<String>,
}

/// Политика одной учётной записи.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Account {
    /// Канонический адрес `local@domain`.
    pub address: String,
    /// Ключ владельца в credentials и Store.
    pub key: String,
    pub must_change_password: bool,
    /// Ноль означает отсутствие персональной квоты.
    pub quota_bytes: u64,
    pub enabled: bool,
}

/// Локальный алиас, перенаправляющий адрес на другой локальный адрес.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Alias {
    pub address: String,
    pub target: String,
}

/// Полный снимок реестра одного каталога данных.
#[derive(Clone, Debug)]
pub struct Registry {
    root: Option<PathBuf>,
    /// Встроенный профиль доменов ещё не заменён явными записями.
    builtin_domains: bool,
    domains: BTreeMap<String, Domain>,
    accounts: BTreeMap<String, Account>,
    aliases: BTreeMap<String, Alias>,
}

impl Registry {
    /// Встроенный профиль без записей на диске.
    pub fn builtin() -> Self {
        let mut domains = BTreeMap::new();
        for name in BUILTIN_OWNED {
            domains.insert(
                name.to_owned(),
                Domain {
                    name: name.to_owned(),
                    kind: DomainKind::Owned,
                    primary: name == DEFAULT_PRIMARY_DOMAIN,
                    catch_all: None,
                },
            );
        }
        for name in BUILTIN_PEER {
            domains.insert(
                name.to_owned(),
                Domain {
                    name: name.to_owned(),
                    kind: DomainKind::Peer,
                    primary: false,
                    catch_all: None,
                },
            );
        }
        Self {
            root: None,
            builtin_domains: true,
            domains,
            accounts: BTreeMap::new(),
            aliases: BTreeMap::new(),
        }
    }

    /// Читает реестр каталога данных, сохраняя встроенный профиль при пустом диске.
    pub fn load(root: impl AsRef<Path>) -> io::Result<Self> {
        let root = root.as_ref().join("registry");
        let mut registry = Self {
            root: Some(root.clone()),
            builtin_domains: false,
            domains: BTreeMap::new(),
            accounts: BTreeMap::new(),
            aliases: BTreeMap::new(),
        };
        for (key, path) in record::entries(&root.join("domains"), record::Kind::Domain)? {
            let domain = record::domain(&record::read(&path)?, &key)?;
            registry.domains.insert(domain.name.clone(), domain);
        }
        for (key, path) in record::entries(&root.join("accounts"), record::Kind::Account)? {
            let account = record::account(&record::read(&path)?, &key)?;
            registry.accounts.insert(account.address.clone(), account);
        }
        for (key, path) in record::entries(&root.join("aliases"), record::Kind::Alias)? {
            let alias = record::alias(&record::read(&path)?, &key)?;
            registry.aliases.insert(alias.address.clone(), alias);
        }
        if registry.domains.is_empty() {
            let builtin = Self::builtin();
            registry.domains = builtin.domains;
            registry.builtin_domains = true;
        }
        Ok(registry)
    }

    /// Сообщает, что реестр всё ещё использует встроенный тестовый профиль.
    pub fn is_builtin_profile(&self) -> bool {
        self.builtin_domains
    }

    /// Снимает встроенный профиль доменов без записи на диск.
    ///
    /// Вызывающий слой обязан после этого добавить хотя бы один свой домен,
    /// иначе сервер останется без обслуживаемых доменов.
    pub fn clear_builtin_domains(&mut self) {
        if self.builtin_domains {
            self.domains.clear();
            self.builtin_domains = false;
        }
    }

    /// Возвращает каталог реестра для записи.
    fn root(&self) -> io::Result<&Path> {
        self.root.as_deref().ok_or_else(|| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "registry has no data directory",
            )
        })
    }

    /// Домен, обслуживающий короткие логины и legacy-учётные записи.
    pub fn primary_domain(&self) -> &str {
        self.domains
            .values()
            .find(|domain| domain.kind == DomainKind::Owned && domain.primary)
            .or_else(|| {
                self.domains
                    .values()
                    .find(|domain| domain.kind == DomainKind::Owned)
            })
            .map_or(DEFAULT_PRIMARY_DOMAIN, |domain| domain.name.as_str())
    }

    /// Сообщает, обслуживает ли сервер этот домен.
    pub fn owns(&self, domain: &str) -> bool {
        self.domains
            .get(&domain.to_ascii_lowercase())
            .is_some_and(|value| value.kind == DomainKind::Owned)
    }

    /// Сообщает, что домен известен как внешний одноранговый маршрут.
    pub fn is_peer(&self, domain: &str) -> bool {
        self.domains
            .get(&domain.to_ascii_lowercase())
            .is_some_and(|value| value.kind == DomainKind::Peer)
    }

    pub fn domains(&self) -> impl Iterator<Item = &Domain> {
        self.domains.values()
    }

    pub fn accounts(&self) -> impl Iterator<Item = &Account> {
        self.accounts.values()
    }

    pub fn aliases(&self) -> impl Iterator<Item = &Alias> {
        self.aliases.values()
    }

    pub fn account(&self, address: &str) -> Option<&Account> {
        self.accounts.get(address)
    }

    /// Находит политику учётки по ключу владельца.
    pub fn account_by_key(&self, key: &str) -> Option<&Account> {
        self.accounts.values().find(|account| account.key == key)
    }

    pub fn domain(&self, name: &str) -> Option<&Domain> {
        self.domains.get(&name.to_ascii_lowercase())
    }

    /// Разрешает получателя конверта в ключ владельца.
    ///
    /// Порядок: точная учётка, алиас, catch-all домена, затем legacy-ключ
    /// основного домена. Для неосновного домена без записи получатель
    /// отклоняется, чтобы два домена не делили один ящик.
    pub fn resolve_recipient(&self, local: &str, domain: &str) -> Option<String> {
        if !self.owns(domain) {
            return None;
        }
        self.resolve_parts(local, domain, true)
    }

    /// Разрешает логин протокола в ключ владельца без алиасов.
    pub fn resolve_login(&self, login: &str) -> Option<String> {
        match crate::smtp::canonical_parts(login) {
            Some((local, domain)) => {
                if !self.owns(&domain) {
                    return None;
                }
                self.resolve_parts(&local, &domain, false)
            }
            None if login.contains('@') => None,
            None => {
                let local = crate::accounts::canonical_query_name(login)?;
                let primary = self.primary_domain().to_owned();
                self.resolve_parts(&local, &primary, false)
            }
        }
    }

    /// Разрешает уже разобранные части адреса, не собирая строку для повторного разбора.
    fn resolve_parts(&self, local: &str, domain: &str, follow_aliases: bool) -> Option<String> {
        let mut local = local.to_owned();
        let mut domain = domain.to_owned();
        for _ in 0..=MAX_ALIAS_DEPTH {
            let address = format!("{local}@{domain}");
            if let Some(account) = self.accounts.get(&address) {
                return account.enabled.then(|| account.key.clone());
            }
            if let Some(alias) = self.aliases.get(&address) {
                // Адрес-алиас никогда не является логином: вход возможен только
                // по собственному адресу учётной записи.
                if !follow_aliases {
                    return None;
                }
                let (target_local, target_domain) = crate::smtp::canonical_parts(&alias.target)?;
                if !self.owns(&target_domain) {
                    return None;
                }
                local = target_local;
                domain = target_domain;
                continue;
            }
            if follow_aliases
                && let Some(catch_all) = self
                    .domain(&domain)
                    .and_then(|value| value.catch_all.clone())
            {
                let (catch_local, catch_domain) = crate::smtp::canonical_parts(&catch_all)?;
                if format!("{catch_local}@{catch_domain}") != address {
                    if !self.owns(&catch_domain) {
                        return None;
                    }
                    local = catch_local;
                    domain = catch_domain;
                    continue;
                }
            }
            if self.legacy_fallback_allowed(&domain) {
                return crate::accounts::canonical_query_name(&local);
            }
            return None;
        }
        None
    }

    /// Разрешает legacy-ключ без записи реестра.
    ///
    /// Пока в реестре нет ни одной учётной записи, сервер работает как раньше и
    /// любой свой домен отображается в короткий ключ. Как только появляются
    /// записи, короткий ключ остаётся только у основного домена, чтобы два
    /// домена не делили один ящик.
    fn legacy_fallback_allowed(&self, domain: &str) -> bool {
        self.accounts.is_empty() || domain == self.primary_domain()
    }

    /// Сохраняет домен и обновляет снимок.
    pub fn put_domain(&mut self, domain: Domain) -> io::Result<()> {
        record::check_domain(&domain)?;
        let root = self.root()?.join("domains");
        record::write(
            &root,
            record::Kind::Domain,
            &domain.name,
            &record::domain_fields(&domain),
        )?;
        // Первая явная запись заменяет встроенный тестовый профиль целиком,
        // чтобы снимок в памяти совпадал с перечитанным с диска.
        if self.builtin_domains {
            self.domains.clear();
            self.builtin_domains = false;
        }
        self.domains.insert(domain.name.clone(), domain);
        Ok(())
    }

    /// Удаляет домен вместе с его записью.
    pub fn remove_domain(&mut self, name: &str) -> io::Result<bool> {
        let key = name.to_ascii_lowercase();
        let root = self.root()?.join("domains");
        let removed = record::remove(&root, record::Kind::Domain, &key)?;
        Ok(match removed {
            true => {
                let existed = self.domains.remove(&key).is_some();
                if self.domains.is_empty() {
                    let builtin = Self::builtin();
                    self.domains = builtin.domains;
                    self.builtin_domains = true;
                }
                existed
            }
            false => false,
        })
    }

    /// Сохраняет политику учётной записи.
    pub fn put_account(&mut self, account: Account) -> io::Result<()> {
        record::check_account(&account)?;
        let root = self.root()?.join("accounts");
        record::write(
            &root,
            record::Kind::Account,
            &account.address,
            &record::account_fields(&account),
        )?;
        self.accounts.insert(account.address.clone(), account);
        Ok(())
    }

    /// Удаляет запись учётной записи, не трогая её ящик.
    pub fn remove_account(&mut self, address: &str) -> io::Result<bool> {
        let root = self.root()?.join("accounts");
        let removed = record::remove(&root, record::Kind::Account, address)?;
        Ok(match removed {
            true => self.accounts.remove(address).is_some(),
            false => false,
        })
    }

    /// Сохраняет алиас.
    pub fn put_alias(&mut self, alias: Alias) -> io::Result<()> {
        record::check_alias(&alias)?;
        let root = self.root()?.join("aliases");
        record::write(
            &root,
            record::Kind::Alias,
            &alias.address,
            &record::alias_fields(&alias),
        )?;
        self.aliases.insert(alias.address.clone(), alias);
        Ok(())
    }

    /// Удаляет алиас.
    pub fn remove_alias(&mut self, address: &str) -> io::Result<bool> {
        let root = self.root()?.join("aliases");
        let removed = record::remove(&root, record::Kind::Alias, address)?;
        Ok(match removed {
            true => self.aliases.remove(address).is_some(),
            false => false,
        })
    }
}

static CURRENT: OnceLock<RwLock<Arc<Registry>>> = OnceLock::new();

fn slot() -> &'static RwLock<Arc<Registry>> {
    CURRENT.get_or_init(|| RwLock::new(Arc::new(Registry::builtin())))
}

/// Возвращает текущий снимок реестра процесса.
pub fn current() -> Arc<Registry> {
    slot()
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// Устанавливает снимок реестра процесса до открытия listener-ов.
pub fn install(registry: Registry) {
    *slot().write().unwrap_or_else(PoisonError::into_inner) = Arc::new(registry);
}
