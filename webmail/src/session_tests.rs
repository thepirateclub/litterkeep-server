use super::*;
fn valid_id() -> SessionId {
    SessionId::parse("0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef")
        .expect("session id")
}
fn expired_entry(deadline: Instant) -> Entry {
    let session = Session {
        account: "alice".to_owned(),
        password: b"secret".to_vec(),
        expires_at: deadline,
        imap: Mutex::new(None),
        imap_turn: tokio::sync::Mutex::new(()),
    };
    Entry {
        session: Arc::new(session),
        expires_at: deadline,
    }
}

#[test]
fn session_insert_get_and_remove_round_trip() {
    let store = SessionStore::new(Duration::from_secs(60));
    let id = store
        .insert("alice@litterkeep.test".to_owned(), b"secret".to_vec())
        .expect("session id");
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
    let past = Instant::now()
        .checked_sub(Duration::from_millis(1))
        .expect("past");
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
fn expired_sessions_are_swept_when_a_new_session_is_inserted() {
    let store = SessionStore::new(Duration::from_secs(60));
    let expired_id = valid_id();
    let past = Instant::now()
        .checked_sub(Duration::from_millis(1))
        .expect("past");
    let weak = {
        let mut entries = store.lock();
        entries.insert(expired_id.clone(), expired_entry(past));
        Arc::downgrade(&entries.get(&expired_id).expect("entry").session)
    };
    let fresh = store
        .insert("bob@litterkeep.test".to_owned(), b"secret".to_vec())
        .expect("session id");
    assert!(!store.lock().contains_key(&expired_id));
    assert!(weak.upgrade().is_none());
    assert!(store.get(&fresh).is_some());
}
#[test]
fn sweep_removes_expired_sessions_and_keeps_live_ones() {
    let store = SessionStore::new(Duration::from_secs(60));
    let live = store
        .insert("alice@litterkeep.test".to_owned(), b"secret".to_vec())
        .expect("session id");
    let expired_id = valid_id();
    let past = Instant::now()
        .checked_sub(Duration::from_millis(1))
        .expect("past");
    {
        let mut entries = store.lock();
        entries.insert(expired_id.clone(), expired_entry(past));
    }
    store.sweep();
    assert!(!store.lock().contains_key(&expired_id));
    assert!(store.get(&live).is_some());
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
