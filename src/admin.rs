//! Административные операции над доменами, учётными записями и алиасами.
//!
//! Слой связывает реестр политики с владельцем credentials и не трогает Store:
//! ящик удалённой учётной записи остаётся на диске до явной миграции.

use crate::accounts::Accounts;
use crate::registry::{Account, Alias, Domain, DomainKind, Registry};
use std::io;
use std::path::{Path, PathBuf};

/// Владелец административных операций одного каталога данных.
pub struct Admin {
    root: PathBuf,
    accounts: Accounts,
    registry: Registry,
}

/// Сводка реестра для команды `list`.
pub struct Listing {
    pub domains: Vec<Domain>,
    pub accounts: Vec<Account>,
    pub aliases: Vec<Alias>,
}

impl Admin {
    /// Открывает каталог данных и загружает реестр вместе с credentials.
    pub fn open(root: impl AsRef<Path>) -> io::Result<Self> {
        let root = root.as_ref().to_path_buf();
        let accounts = Accounts::open(&root)?;
        let registry = Registry::load(&root)?;
        Ok(Self {
            root,
            accounts,
            registry,
        })
    }

    /// Каталог данных, которым владеет администратор.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Возвращает снимок реестра.
    pub fn listing(&self) -> Listing {
        Listing {
            domains: self.registry.domains().cloned().collect(),
            accounts: self.registry.accounts().cloned().collect(),
            aliases: self.registry.aliases().cloned().collect(),
        }
    }

    /// Добавляет или обновляет домен.
    pub fn put_domain(
        &mut self,
        name: &str,
        kind: DomainKind,
        primary: bool,
        catch_all: Option<&str>,
    ) -> io::Result<Domain> {
        let name = canonical_domain(name)?;
        let catch_all = match catch_all {
            Some(address) => Some(canonical_address(address)?),
            None => None,
        };
        if let Some(address) = catch_all.as_ref() {
            let (_, domain) = parts(address)?;
            if domain != name {
                return Err(invalid("catch-all address belongs to another domain"));
            }
        }
        // Встроенный тестовый профиль снимается явно и целиком: смешивать его
        // с боевыми доменами нельзя.
        self.registry.clear_builtin_domains();
        let owned = self
            .registry
            .domains()
            .filter(|domain| domain.kind == DomainKind::Owned)
            .count();
        if kind == DomainKind::Peer && owned == 0 {
            return Err(invalid("at least one owned domain is required"));
        }
        let primary = match kind {
            DomainKind::Owned => primary || owned == 0,
            DomainKind::Peer => false,
        };
        if primary && kind == DomainKind::Owned {
            self.demote_other_primary(&name)?;
        }
        let domain = Domain {
            name,
            kind,
            primary,
            catch_all,
        };
        self.registry.put_domain(domain.clone())?;
        Ok(domain)
    }

    /// Удаляет домен, если в нём нет учётных записей и алиасов.
    pub fn remove_domain(&mut self, name: &str) -> io::Result<bool> {
        let name = canonical_domain(name)?;
        if self
            .registry
            .domains()
            .filter(|domain| domain.kind == DomainKind::Owned)
            .count()
            == 1
            && self
                .registry
                .domains()
                .any(|domain| domain.kind == DomainKind::Owned && domain.name == name)
        {
            return Err(invalid("the last owned domain cannot be removed"));
        }
        if self
            .registry
            .accounts()
            .any(|account| parts(&account.address).is_ok_and(|(_, domain)| domain == name))
        {
            return Err(invalid("domain still has accounts"));
        }
        if self
            .registry
            .aliases()
            .any(|alias| parts(&alias.address).is_ok_and(|(_, domain)| domain == name))
        {
            return Err(invalid("domain still has aliases"));
        }
        self.registry.remove_domain(&name)
    }

    /// Создаёт учётную запись с полным адресом и паролем.
    pub fn add_account(
        &mut self,
        address: &str,
        password: &[u8],
        quota_bytes: u64,
        must_change_password: bool,
    ) -> io::Result<Account> {
        let address = canonical_address(address)?;
        let (local, domain) = parts(&address)?;
        if !self.registry.owns(&domain) {
            return Err(invalid("account domain is not served by this server"));
        }
        if self.registry.account(&address).is_some() {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "account record already exists",
            ));
        }
        if self.accounts.key_exists(&address) {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "account credentials already exist",
            ));
        }
        if domain == self.registry.primary_domain()
            && let Some(legacy) = crate::accounts::canonical_query_name(&local)
            && self.accounts.key_exists(&legacy)
        {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "legacy account with the same local part requires migration first",
            ));
        }
        self.accounts.create_at_key(&address, password)?;
        let account = Account {
            address: address.clone(),
            key: address.clone(),
            must_change_password,
            quota_bytes,
            enabled: true,
        };
        if let Err(error) = self.registry.put_account(account.clone()) {
            let rollback = self.accounts.remove_key(&address);
            return match rollback {
                Ok(()) => Err(error),
                Err(rollback_error) => Err(io::Error::new(
                    error.kind(),
                    format!("{error}; credential rollback failed: {rollback_error}"),
                )),
            };
        }
        Ok(account)
    }

    /// Удаляет учётную запись и её credentials, оставляя ящик на диске.
    pub fn remove_account(&mut self, address: &str) -> io::Result<()> {
        let address = canonical_address(address)?;
        let Some(account) = self.registry.account(&address).cloned() else {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "account record does not exist",
            ));
        };
        self.accounts.remove_key(&account.key)?;
        self.registry.remove_account(&address)?;
        Ok(())
    }

    /// Меняет пароль и при необходимости снимает требование смены.
    pub fn set_password(
        &mut self,
        address: &str,
        password: &[u8],
        clear_must_change: bool,
    ) -> io::Result<()> {
        let address = canonical_address(address)?;
        let Some(mut account) = self.registry.account(&address).cloned() else {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "account record does not exist",
            ));
        };
        self.accounts.replace_password(&account.key, password)?;
        if clear_must_change && account.must_change_password {
            account.must_change_password = false;
            self.registry.put_account(account)?;
        }
        Ok(())
    }

    /// Включает или выключает учётную запись без удаления данных.
    pub fn set_enabled(&mut self, address: &str, enabled: bool) -> io::Result<()> {
        let address = canonical_address(address)?;
        let Some(mut account) = self.registry.account(&address).cloned() else {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "account record does not exist",
            ));
        };
        account.enabled = enabled;
        self.registry.put_account(account)
    }

    /// Меняет персональную квоту учётной записи.
    pub fn set_quota(&mut self, address: &str, quota_bytes: u64) -> io::Result<()> {
        let address = canonical_address(address)?;
        let Some(mut account) = self.registry.account(&address).cloned() else {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "account record does not exist",
            ));
        };
        account.quota_bytes = quota_bytes;
        self.registry.put_account(account)
    }

    /// Добавляет локальный алиас на существующий локальный адрес.
    pub fn add_alias(&mut self, address: &str, target: &str) -> io::Result<Alias> {
        let address = canonical_address(address)?;
        let target = canonical_address(target)?;
        let (_, address_domain) = parts(&address)?;
        let (_, target_domain) = parts(&target)?;
        if !self.registry.owns(&address_domain) || !self.registry.owns(&target_domain) {
            return Err(invalid("alias domains are not served by this server"));
        }
        if address == target {
            return Err(invalid("alias cannot point to itself"));
        }
        if self.registry.account(&address).is_some() {
            return Err(invalid("alias address is already an account"));
        }
        if self
            .registry
            .aliases()
            .any(|alias| alias.address == address)
        {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "alias already exists",
            ));
        }
        let alias = Alias { address, target };
        self.registry.put_alias(alias.clone())?;
        Ok(alias)
    }

    /// Удаляет алиас.
    pub fn remove_alias(&mut self, address: &str) -> io::Result<bool> {
        let address = canonical_address(address)?;
        self.registry.remove_alias(&address)
    }

    fn demote_other_primary(&mut self, keep: &str) -> io::Result<()> {
        let others: Vec<Domain> = self
            .registry
            .domains()
            .filter(|domain| domain.primary && domain.name != keep)
            .cloned()
            .collect();
        for mut domain in others {
            domain.primary = false;
            self.registry.put_domain(domain)?;
        }
        Ok(())
    }
}

/// Приводит адрес к канонической форме и проверяет его.
fn canonical_address(value: &str) -> io::Result<String> {
    let (local, domain) = parts(value)?;
    Ok(format!("{local}@{domain}"))
}

/// Разбирает адрес на канонические части.
fn parts(value: &str) -> io::Result<(String, String)> {
    crate::smtp::canonical_parts(value).ok_or_else(|| invalid("address is not a valid mailbox"))
}

/// Приводит имя домена к каноническому A-label.
fn canonical_domain(name: &str) -> io::Result<String> {
    if name.contains('@') || name.is_empty() {
        return Err(invalid("domain name must not contain '@'"));
    }
    let probe = format!("probe@{name}");
    let (_, domain) = parts(&probe)?;
    Ok(domain)
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

#[cfg(test)]
#[path = "admin_tests.rs"]
mod tests;
