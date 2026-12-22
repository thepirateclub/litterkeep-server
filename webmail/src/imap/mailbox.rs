//! Команды LIST, EXAMINE и SELECT: список ящиков и выбор ящика для чтения или для записи.

use super::item::{Item, parse_items, text_of};
use super::{Client, ImapError, protocol, quote, response_lines};

#[cfg(test)]
#[path = "mailbox_tests.rs"]
mod mailbox_tests;

/// Ящик в списке LIST вместе со счётчиками STATUS.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Mailbox {
    pub name: String,
    pub attributes: Vec<String>,
    pub messages: Option<u32>,
    pub unseen: Option<u32>,
}

/// Итог выбора ящика только для чтения.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Selected {
    pub exists: u32,
    pub uidvalidity: u32,
    pub uidnext: u32,
}

impl Client {
    /// Запрашивает ящики с атрибутами special-use и счётчиками LIST-STATUS.
    pub fn list_mailboxes(&mut self) -> Result<Vec<Mailbox>, ImapError> {
        let response =
            self.execute("LIST \"\" \"*\" RETURN (SPECIAL-USE STATUS (MESSAGES UNSEEN))")?;
        let mut mailboxes: Vec<Mailbox> = Vec::new();
        for (line, mut literals) in response_lines(&response)? {
            if let Some(rest) = line.strip_prefix("* LIST ") {
                let items = parse_items(rest, &mut literals)?;
                mailboxes.push(list_entry(&items)?);
            } else if let Some(rest) = line.strip_prefix("* STATUS ") {
                let items = parse_items(rest, &mut literals)?;
                apply_status(&mut mailboxes, &items)?;
            }
        }
        Ok(mailboxes)
    }

    /// Выбирает ящик командой EXAMINE и читает его UID-состояние.
    pub fn select_readonly(&mut self, mailbox: &str) -> Result<Selected, ImapError> {
        self.select_with("EXAMINE", mailbox)
    }

    /// Выбирает ящик командой SELECT для чтения и записи.
    pub fn select(&mut self, mailbox: &str) -> Result<Selected, ImapError> {
        self.select_with("SELECT", mailbox)
    }

    fn select_with(&mut self, command: &str, mailbox: &str) -> Result<Selected, ImapError> {
        let response = self.execute(&format!("{command} {}", quote(mailbox)?))?;
        let mut exists = None;
        let mut uidvalidity = None;
        let mut uidnext = None;
        for (line, _literals) in response_lines(&response)? {
            let Some(rest) = line.strip_prefix("* ") else {
                continue;
            };
            if let Some(count) = rest.strip_suffix(" EXISTS") {
                exists = count.trim().parse::<u32>().ok();
            }
            if let Some(value) = bracketed(&line, "[UIDVALIDITY ") {
                uidvalidity = value.parse::<u32>().ok();
            }
            if let Some(value) = bracketed(&line, "[UIDNEXT ") {
                uidnext = value.parse::<u32>().ok();
            }
        }
        match (exists, uidvalidity, uidnext) {
            (Some(exists), Some(uidvalidity), Some(uidnext)) => Ok(Selected {
                exists,
                uidvalidity,
                uidnext,
            }),
            _ => Err(protocol("select response is incomplete")),
        }
    }
}

fn list_entry(items: &[Item]) -> Result<Mailbox, ImapError> {
    let Some(Item::List(entries)) = items.first() else {
        return Err(protocol("LIST has no attribute list"));
    };
    let Some(name_item) = items.get(2) else {
        return Err(protocol("LIST has no mailbox name"));
    };
    let name = text_of(name_item)?;
    let mut attributes = entries
        .iter()
        .map(text_of)
        .collect::<Result<Vec<String>, ImapError>>()?;
    // Сервер не выдаёт \Inbox на проводе (src/special_use.rs:28), добавляем сами.
    if name.eq_ignore_ascii_case("INBOX")
        && !attributes
            .iter()
            .any(|attribute| attribute.eq_ignore_ascii_case("\\Inbox"))
    {
        attributes.insert(0, "\\Inbox".to_owned());
    }
    Ok(Mailbox {
        name,
        attributes,
        messages: None,
        unseen: None,
    })
}

fn apply_status(mailboxes: &mut [Mailbox], items: &[Item]) -> Result<(), ImapError> {
    let Some(name_item) = items.first() else {
        return Err(protocol("STATUS has no mailbox name"));
    };
    let Some(Item::List(entries)) = items.get(1) else {
        return Err(protocol("STATUS has no counters"));
    };
    let name = text_of(name_item)?;
    let Some(mailbox) = mailboxes.iter_mut().find(|mailbox| mailbox.name == name) else {
        return Ok(());
    };
    let mut index = 0;
    while index + 1 < entries.len() {
        let value = text_of(&entries[index + 1])?.parse::<u32>().ok();
        match text_of(&entries[index])?.to_ascii_uppercase().as_str() {
            "MESSAGES" => mailbox.messages = value,
            "UNSEEN" => mailbox.unseen = value,
            _ => {}
        }
        index += 2;
    }
    Ok(())
}

fn bracketed<'a>(line: &'a str, marker: &str) -> Option<&'a str> {
    let start = line.find(marker)? + marker.len();
    let rest = line.get(start..)?;
    let end = rest.find(']')?;
    rest.get(..end)
}
