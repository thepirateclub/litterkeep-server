# Задача T13: сессии и cookie

Часть плана реализации веб-почты. Сначала прочитайте [README.md](README.md): в нём изложены глобальные ограничения, общий контракт, формы JSON и факты о сервере.

**Файлы:**
- Создать: `webmail/src/session.rs`, `webmail/src/session_tests.rs`
- Изменить: `webmail/src/lib.rs`

**Интерфейсы:**
- Использует: `imap::Client` из T4; `ring` (`SystemRandom`) уже есть в `webmail/Cargo.toml` с T1.
- Предоставляет: `session::{SessionId, Session, SessionStore}` как в общем контракте; `SessionId::generate() -> io::Result<SessionId>`, `SessionId::parse(&str) -> Option<SessionId>`, `SessionId::as_str(&self) -> &str`; `SessionStore::insert` возвращает `io::Result<SessionId>` и сообщает о сбое источника случайных чисел, а не зацикливается.

`Arc<Session>` разделяется с обработчиками, поэтому `touch` хранит скользящий срок жизни в записи хранилища, а не в `Session.expires_at`.

- [ ] **Шаг 1: Написать падающие тесты**

Создайте `webmail/src/session_tests.rs`:

```rust
use super::*;
fn valid_id() -> SessionId {
    SessionId::parse("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef").expect("session id")
}
fn expired_entry(deadline: Instant) -> Entry {
    let session = Session {
        account: "alice".to_owned(), password: b"secret".to_vec(), expires_at: deadline, imap: Mutex::new(None),
    };
    Entry { session: Arc::new(session), expires_at: deadline }
}

#[test]
fn session_insert_get_and_remove_round_trip() {
    let store = SessionStore::new(Duration::from_secs(60));
    let id = store.insert("alice@litterkeep.test".to_owned(), b"secret".to_vec()).expect("session id");
    assert_eq!(id.as_str().len(), 64);
    assert_eq!(SessionId::parse(id.as_str()), Some(id.clone()));
    let session = store.get(&id).expect("session");
    assert_eq!(session.account, "alice@litterkeep.test");
    assert_eq!(session.password, b"secret".to_vec());
    assert!(session.imap.lock().expect("lock").is_none());
    store.remove(&id);
    assert!(store.get(&id).is_none());
}
#[test]
fn expired_session_is_removed_and_touch_revives_it() {
    let store = SessionStore::new(Duration::from_secs(60));
    let id = valid_id();
    let past = Instant::now().checked_sub(Duration::from_millis(1)).expect("past");
    {
        let mut entries = store.lock();
        entries.insert(id.clone(), expired_entry(past));
    }
    assert!(store.get(&id).is_none());
    assert!(!store.lock().contains_key(&id));
    {
        let mut entries = store.lock();
        entries.insert(id.clone(), expired_entry(past));
    }
    store.touch(&id);
    assert!(store.get(&id).is_some());
}
#[test]
fn generated_session_ids_are_unique_hex() {
    let mut seen = std::collections::HashSet::new();
    for _ in 0..64 {
        let id = SessionId::generate().expect("id");
        assert_eq!(id.as_str().len(), 64);
        assert!(id.as_str().bytes().all(|byte| byte.is_ascii_hexdigit()));
        assert!(seen.insert(id));
    }
}
```

Добавьте `pub mod session;` в `webmail/src/lib.rs` и создайте `webmail/src/session.rs` только с комментарием модуля и объявлением тестового модуля.

- [ ] **Шаг 2: Запустить тесты и убедиться, что они падают**

Запуск: `cargo test --locked -p litterkeep-webmail --lib session`
Ожидается: FAIL, неразрешённые имена `SessionId`, `Session`, `SessionStore`, `Entry`.

- [ ] **Шаг 3: Написать реализацию**

Замените `webmail/src/session.rs`:

```rust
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
        SystemRandom::new().fill(&mut bytes).map_err(|_| io::Error::other("session id generation failed"))?;
        Ok(Self(encode_hex(&bytes)))
    }
    /// Разбирает идентификатор из cookie: ровно 64 hex-цифры.
    pub fn parse(text: &str) -> Option<Self> {
        let valid = text.len() == ID_BYTES * 2 && text.bytes().all(|byte| byte.is_ascii_hexdigit());
        if valid { Some(Self(text.to_owned())) } else { None }
    }
    /// Строка идентификатора для cookie.
    pub fn as_str(&self) -> &str { &self.0 }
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
    pub account: String, pub password: Vec<u8>, pub expires_at: Instant, pub imap: Mutex<Option<Client>>,
}
/// Запись хранилища: сессия и ее скользящий срок жизни.
struct Entry { session: Arc<Session>, expires_at: Instant }
/// Хранилище сессий в памяти процесса.
pub struct SessionStore { ttl: Duration, entries: Mutex<HashMap<SessionId, Entry>> }

impl SessionStore {
    /// Создает пустое хранилище с заданным сроком жизни сессии.
    pub fn new(ttl: Duration) -> Self { Self { ttl, entries: Mutex::new(HashMap::new()) } }
    /// Создает сессию и возвращает ее идентификатор; отказ источника случайности возвращается наружу.
    pub fn insert(&self, account: String, password: Vec<u8>) -> io::Result<SessionId> {
        let deadline = Instant::now() + self.ttl;
        let id = SessionId::generate()?;
        let session = Session { account, password, expires_at: deadline, imap: Mutex::new(None) };
        let mut entries = self.lock();
        entries.insert(id.clone(), Entry { session: Arc::new(session), expires_at: deadline });
        Ok(id)
    }
    /// Возвращает живую сессию; просроченную удаляет.
    pub fn get(&self, id: &SessionId) -> Option<Arc<Session>> {
        let now = Instant::now();
        let mut entries = self.lock();
        match entries.get(id) {
            Some(entry) if entry.expires_at > now => Some(Arc::clone(&entry.session)),
            Some(_) => { entries.remove(id); None }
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
    fn lock(&self) -> MutexGuard<'_, HashMap<SessionId, Entry>> { self.entries.lock().unwrap_or_else(PoisonError::into_inner) }
}

#[cfg(test)]
#[path = "session_tests.rs"]
mod session_tests;
```

- [ ] **Шаг 4: Запустить тесты и проверки**

Запуск: `cargo test --locked -p litterkeep-webmail --lib session` - Ожидается: PASS, 3 теста.
Запуск: `cargo test --locked -p litterkeep-webmail --lib` - Ожидается: PASS, все тесты webmail; итог равен итогу T12 плюс 3.
Запуск: `cargo fmt --all`, `cargo fmt --all -- --check`, `cargo clippy --locked -p litterkeep-webmail --all-targets -- -D warnings`.

- [ ] **Шаг 5: Коммит**

Запустите `git add webmail` и `git commit -m "feat: add webmail sessions"`.
