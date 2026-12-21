//! Сессии: идентификатор в cookie, учетные данные и соединение IMAP.

use crate::imap::Client;
use ring::rand::{SecureRandom, SystemRandom};
use std::collections::HashMap;
use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

const ID_BYTES: usize = 32;

/// Идентификатор сессии: 32 случайных байта в hex.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct SessionId(String);

impl SessionId {
    /// Создает идентификатор из системного источника случайности.
    pub fn generate() -> io::Result<Self> {
        let mut bytes = [0_u8; ID_BYTES];
        SystemRandom::new()
            .fill(&mut bytes)
            .map_err(|_| io::Error::other("session id generation failed"))?;
        Ok(Self(encode_hex(&bytes)))
    }
    /// Разбирает идентификатор из cookie: ровно 64 hex-цифры.
    pub fn parse(text: &str) -> Option<Self> {
        let valid = text.len() == ID_BYTES * 2 && text.bytes().all(|byte| byte.is_ascii_hexdigit());
        if valid {
            Some(Self(text.to_owned()))
        } else {
            None
        }
    }
    /// Строка идентификатора для cookie.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

fn encode_hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut text = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        text.push(char::from(DIGITS[usize::from(byte >> 4)]));
        text.push(char::from(DIGITS[usize::from(byte & 0x0f)]));
    }
    text
}

/// Сессия: учетные данные, срок и переиспользуемое соединение IMAP.
pub struct Session {
    pub account: String,
    pub password: Vec<u8>,
    pub expires_at: Instant,
    pub imap: Mutex<Option<Client>>,
    /// Очередь команд сессии: параллельные запросы используют одно соединение по очереди.
    pub imap_turn: tokio::sync::Mutex<()>,
}
/// Запись хранилища: сессия и ее скользящий срок жизни.
struct Entry {
    session: Arc<Session>,
    expires_at: Instant,
}
/// Хранилище сессий в памяти процесса.
pub struct SessionStore {
    ttl: Duration,
    entries: Mutex<HashMap<SessionId, Entry>>,
}

impl SessionStore {
    /// Создает пустое хранилище с заданным сроком жизни сессии.
    pub fn new(ttl: Duration) -> Self {
        Self {
            ttl,
            entries: Mutex::new(HashMap::new()),
        }
    }
    /// Создает сессию и возвращает ее идентификатор; отказ источника случайности возвращается наружу.
    ///
    /// Просроченные сессии удаляются здесь же: их соединения IMAP закрываются при удалении записи.
    pub fn insert(&self, account: String, password: Vec<u8>) -> io::Result<SessionId> {
        let now = Instant::now();
        let deadline = now + self.ttl;
        let id = SessionId::generate()?;
        let session = Session {
            account,
            password,
            expires_at: deadline,
            imap: Mutex::new(None),
            imap_turn: tokio::sync::Mutex::new(()),
        };
        let mut entries = self.lock();
        sweep_locked(&mut entries, now);
        entries.insert(
            id.clone(),
            Entry {
                session: Arc::new(session),
                expires_at: deadline,
            },
        );
        Ok(id)
    }
    /// Удаляет просроченные сессии; их соединения IMAP закрываются при удалении записи.
    pub fn sweep(&self) {
        let now = Instant::now();
        let mut entries = self.lock();
        sweep_locked(&mut entries, now);
    }
    /// Возвращает живую сессию; просроченную удаляет.
    pub fn get(&self, id: &SessionId) -> Option<Arc<Session>> {
        let now = Instant::now();
        let mut entries = self.lock();
        match entries.get(id) {
            Some(entry) if entry.expires_at > now => Some(Arc::clone(&entry.session)),
            Some(_) => {
                entries.remove(id);
                None
            }
            None => None,
        }
    }
    /// Удаляет сессию.
    pub fn remove(&self, id: &SessionId) {
        let mut entries = self.lock();
        entries.remove(id);
    }
    /// Продлевает срок жизни сессии от текущего момента.
    pub fn touch(&self, id: &SessionId) {
        let deadline = Instant::now() + self.ttl;
        let mut entries = self.lock();
        if let Some(entry) = entries.get_mut(id) {
            entry.expires_at = deadline;
        }
    }
    fn lock(&self) -> MutexGuard<'_, HashMap<SessionId, Entry>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn sweep_locked(entries: &mut HashMap<SessionId, Entry>, now: Instant) {
    entries.retain(|_, entry| entry.expires_at > now);
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod session_tests;
