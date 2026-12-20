//! Управляемый in-memory порт MailboxQueries для Sieve tests.

use super::mailbox_queries::MailboxQueries;
use std::collections::BTreeMap;

/// Каталог папок и аннотаций, задаваемый тестом явно.
#[derive(Default)]
pub(super) struct StubMailboxQueries {
    folders: Vec<String>,
    metadata: BTreeMap<(String, String), Vec<u8>>,
    special_use: BTreeMap<String, String>,
    mailbox_ids: BTreeMap<String, String>,
}

impl StubMailboxQueries {
    pub(super) fn with_folder(mut self, name: &str) -> Self {
        self.folders.push(name.to_owned());
        self
    }

    /// Добавляет аннотацию, не создавая папку автоматически.
    pub(super) fn with_annotation(mut self, mailbox: &str, entry: &str, value: &[u8]) -> Self {
        self.metadata
            .insert((mailbox.to_owned(), entry.to_owned()), value.to_vec());
        self
    }

    /// Добавляет существующий ящик с special-use атрибутом.
    pub(super) fn with_special_use(mut self, mailbox: &str, attribute: &str) -> Self {
        if !self.folders.iter().any(|folder| folder == mailbox) {
            self.folders.push(mailbox.to_owned());
        }
        self.special_use
            .insert(mailbox.to_owned(), attribute.to_owned());
        self
    }

    /// Добавляет существующий ящик с серверным RFC 8474 MAILBOXID.
    pub(super) fn with_mailbox_id(mut self, mailbox_id: &str, mailbox: &str) -> Self {
        if !self.folders.iter().any(|folder| folder == mailbox) {
            self.folders.push(mailbox.to_owned());
        }
        self.mailbox_ids
            .insert(mailbox_id.to_owned(), mailbox.to_owned());
        self
    }
}

impl MailboxQueries for StubMailboxQueries {
    fn mailbox_exists(&mut self, name: &str) -> bool {
        self.folders.iter().any(|folder| folder == name)
    }

    fn mailbox_by_id(&mut self, object_id: &str) -> Option<String> {
        self.mailbox_ids.get(object_id).cloned()
    }

    fn mailbox_metadata(&mut self, mailbox: &str, entries: &[String]) -> Vec<(String, Vec<u8>)> {
        if !self.mailbox_exists(mailbox) {
            return Vec::new();
        }
        entries
            .iter()
            .filter_map(|entry| {
                self.metadata
                    .get(&(mailbox.to_owned(), entry.clone()))
                    .map(|value| (entry.clone(), value.clone()))
            })
            .collect()
    }

    fn mailbox_attributes(&mut self, mailbox: &str) -> Vec<String> {
        if !self.mailbox_exists(mailbox) {
            return Vec::new();
        }
        self.special_use
            .get(mailbox)
            .map(|attribute| vec![attribute.clone()])
            .unwrap_or_default()
    }

    fn special_use_mailboxes(&mut self, attribute: &str) -> Vec<String> {
        self.folders
            .iter()
            .filter(|folder| {
                self.special_use
                    .get(folder.as_str())
                    .is_some_and(|value| value.eq_ignore_ascii_case(attribute))
            })
            .cloned()
            .collect()
    }
}
