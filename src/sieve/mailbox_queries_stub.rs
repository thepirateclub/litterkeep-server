//! Управляемый in-memory порт MailboxQueries для Sieve tests.

use super::mailbox_queries::MailboxQueries;
use std::collections::BTreeMap;

/// Каталог папок и аннотаций, задаваемый тестом явно.
#[derive(Default)]
pub(super) struct StubMailboxQueries {
    folders: Vec<String>,
    metadata: BTreeMap<(String, String), Vec<u8>>,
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
}

impl MailboxQueries for StubMailboxQueries {
    fn mailbox_exists(&mut self, name: &str) -> bool {
        self.folders.iter().any(|folder| folder == name)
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
}
