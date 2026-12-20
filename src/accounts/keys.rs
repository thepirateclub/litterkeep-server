//! Операции над ключами владельца: создание, замена пароля и удаление записей.
//!
//! Ключ уже каноничен и не проходит SASLprep-проверку имени, поэтому этот слой
//! отвечает только за атомарную публикацию credentials и их sidecar-ов.

use super::scram_store;
use super::{Accounts, Credential};
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_MIGRATION_ID: AtomicU64 = AtomicU64::new(1);

impl Accounts {
    /// Создаёт credentials по готовому ключу владельца без SASLprep-проверки имени.
    pub fn create_at_key(&self, key: &str, password: &[u8]) -> io::Result<()> {
        validate_key(key)?;
        if self.key_record_exists(key)? {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "account credentials already exist for this key",
            ));
        }
        let credential = Credential::create(password)?;
        let path = crate::store::file_key::prepare(
            &self.root,
            key,
            crate::store::file_key::FileKind::SaslPrepCredentials,
        )?;
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)?;
        file.write_all(credential.as_phc().as_bytes())?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        drop(file);
        let directory = path.parent().unwrap_or(&self.root);
        crate::store::file_key::sync_key_directory(&self.root, directory)?;
        match scram_store::create(&self.root, key, password)
            .and_then(|()| scram_store::create_sha256(&self.root, key, password))
        {
            Ok(()) => Ok(()),
            Err(error) => {
                let credential_cleanup = fs::remove_file(path);
                let scram_cleanup = scram_store::remove(&self.root, key);
                match (credential_cleanup, scram_cleanup) {
                    (Ok(()), Ok(())) => Err(error),
                    (credential_result, scram_result) => Err(io::Error::new(
                        error.kind(),
                        format!(
                            "{error}; account rollback credential={credential_result:?}, SCRAM={scram_result:?}"
                        ),
                    )),
                }
            }
        }
    }

    /// Заменяет пароль: сначала снимаются SCRAM sidecar, затем публикуется новый PHC.
    pub fn replace_password(&self, key: &str, password: &[u8]) -> io::Result<()> {
        validate_key(key)?;
        if !self.key_exists(key) {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "account credentials do not exist for this key",
            ));
        }
        let credential = Credential::create(password)?;
        scram_store::remove(&self.root, key)?;
        let path = crate::store::file_key::prepare(
            &self.root,
            key,
            crate::store::file_key::FileKind::SaslPrepCredentials,
        )?;
        let temporary = migration_temporary_path(&path)?;
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        let preparation = (|| {
            file.write_all(credential.as_phc().as_bytes())?;
            file.write_all(b"\n")?;
            file.sync_all()
        })();
        drop(file);
        if let Err(error) = preparation {
            let _ = fs::remove_file(&temporary);
            return Err(error);
        }
        let publication = fs::rename(&temporary, &path);
        if let Err(error) = publication {
            let _ = fs::remove_file(&temporary);
            return Err(error);
        }
        let directory = path.parent().unwrap_or(&self.root);
        crate::store::file_key::sync_key_directory(&self.root, directory)?;
        scram_store::create(&self.root, key, password)?;
        scram_store::create_sha256(&self.root, key, password)
    }

    /// Удаляет все записи credentials ключа владельца.
    pub fn remove_key(&self, key: &str) -> io::Result<()> {
        validate_key(key)?;
        let kinds = [
            crate::store::file_key::FileKind::Credentials,
            crate::store::file_key::FileKind::SaslPrepCredentials,
        ];
        for kind in kinds {
            match fs::remove_file(crate::store::file_key::path(&self.root, key, kind)) {
                Ok(()) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(error),
            }
        }
        scram_store::remove(&self.root, key)?;
        crate::store::file_key::sync_key_directory(&self.root, &self.root)
    }

    /// Сообщает, что по ключу есть хотя бы одна запись credentials любого формата.
    fn key_record_exists(&self, key: &str) -> io::Result<bool> {
        let kinds = [
            crate::store::file_key::FileKind::Credentials,
            crate::store::file_key::FileKind::SaslPrepCredentials,
            crate::store::file_key::FileKind::ScramCredentials,
            crate::store::file_key::FileKind::ScramSha256Credentials,
        ];
        Ok(kinds
            .iter()
            .any(|kind| crate::store::file_key::path(&self.root, key, *kind).is_file()))
    }
}

/// Проверяет ключ владельца до его использования в путях файлов.
pub(super) fn validate_key(key: &str) -> io::Result<()> {
    let safe = !key.is_empty()
        && key.len() <= 320
        && key
            .chars()
            .all(|character| !character.is_control() && !matches!(character, '/' | '\\'));
    match safe {
        true => Ok(()),
        false => Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid account owner key",
        )),
    }
}

/// Формирует уникальный временный путь в том же каталоге для атомарной публикации.
pub(super) fn migration_temporary_path(path: &Path) -> io::Result<PathBuf> {
    let parent = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "missing credential parent"))?;
    let timestamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let identifier = NEXT_MIGRATION_ID.fetch_add(1, Ordering::Relaxed);
    Ok(parent.join(format!(
        ".phc2-migration-{}-{timestamp}-{identifier}.tmp",
        std::process::id()
    )))
}
