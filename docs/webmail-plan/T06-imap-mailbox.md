# Task T6: IMAP mailbox commands

Part of the webmail implementation plan. Read [README.md](README.md) first: it holds the global constraints, the shared contract, the JSON shapes and the server facts.

**Files:**
- Create: `webmail/src/imap/mailbox.rs`, `webmail/src/imap/mailbox_tests.rs`
- Modify: `webmail/src/imap/mod.rs` (add `pub mod mailbox;`, `response_lines` and the `VecDeque` import)

**Interfaces:**
- Consumes: `imap::{Client, ImapError, Response, Untagged, protocol, quote}` and `imap::item::{Item, parse_items, text_of}` from T4-T5.
- Produces: `mailbox::{Mailbox, Selected}` and `impl Client { list_mailboxes, select_readonly, select }` as in the shared contract. `select_readonly` sends `EXAMINE`; `select` sends the read-write `SELECT` that T18 needs before `store_flags`, `expunge` and `move_message`. Both share the private `select_with(command, mailbox)`. `response_lines(&Response) -> Result<Vec<(String, VecDeque<Vec<u8>>)>, ImapError>` is the module-internal bridge between `Response.untagged` and `parse_items`, reused by T7.

- [ ] **Step 1: Write the failing tests**

Create `webmail/src/imap/mailbox_tests.rs`:

```rust
use super::*;
use crate::imap::ImapError;
use crate::imap::Status;
use crate::imap::peer_support::client_with;

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).expect("utf8")
}

#[test]
fn list_mailboxes_parses_list_and_status() {
    let script = concat!(
        "* LIST () \"/\" \"INBOX\"\r\n",
        "* STATUS \"INBOX\" (MESSAGES 12 UNSEEN 3)\r\n",
        "* LIST (\\Sent) \"/\" \"Sent\"\r\n",
        "* STATUS \"Sent\" (MESSAGES 4 UNSEEN 0)\r\n",
        "W2 OK LIST completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let mailboxes = client.list_mailboxes().expect("list");
    assert_eq!(
        mailboxes,
        vec![
            Mailbox {
                name: "INBOX".to_owned(),
                attributes: vec!["\\Inbox".to_owned()],
                messages: Some(12),
                unseen: Some(3),
            },
            Mailbox {
                name: "Sent".to_owned(),
                attributes: vec!["\\Sent".to_owned()],
                messages: Some(4),
                unseen: Some(0),
            },
        ]
    );
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!(
            "W1 CAPABILITY\r\n",
            "W2 LIST \"\" \"*\" RETURN (SPECIAL-USE STATUS (MESSAGES UNSEEN))\r\n",
        )
    );
}

#[test]
fn list_mailboxes_handles_missing_status_and_literal_name() {
    let script = concat!(
        "* LIST (\\Drafts) \"/\" \"Drafts\"\r\n",
        "* LIST (\\Trash) \"/\" {5}\r\n",
        "Trash\r\n",
        "* STATUS \"Trash\" (MESSAGES 0 UNSEEN 0)\r\n",
        "W2 OK LIST completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let mailboxes = client.list_mailboxes().expect("list");
    assert_eq!(mailboxes.len(), 2);
    assert_eq!(mailboxes[0].name, "Drafts");
    assert_eq!(mailboxes[0].messages, None);
    assert_eq!(mailboxes[0].unseen, None);
    assert_eq!(mailboxes[1].name, "Trash");
    assert_eq!(mailboxes[1].attributes, vec!["\\Trash".to_owned()]);
    assert_eq!(mailboxes[1].messages, Some(0));
    assert_eq!(mailboxes[1].unseen, Some(0));
    drop(client);
    handle.join().expect("thread");
}

#[test]
fn list_mailboxes_reports_rejected_command() {
    let script = "W2 NO LIST failed\r\n";
    let (mut client, handle) = client_with(script);
    let error = client.list_mailboxes().expect_err("rejected");
    assert!(matches!(
        error,
        ImapError::Rejected { status: Status::No, .. }
    ));
    drop(client);
    handle.join().expect("thread");
}

#[test]
fn select_readonly_parses_state_and_quotes_name() {
    let script = concat!(
        "* LIST () \"/\" \"INBOX\"\r\n",
        "* FLAGS (\\Seen)\r\n",
        "* 12 EXISTS\r\n",
        "* 0 RECENT\r\n",
        "* OK [UIDVALIDITY 7] UIDs valid\r\n",
        "* OK [UIDNEXT 42] Predicted next UID\r\n",
        "W2 OK [READ-ONLY] EXAMINE completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let selected = client.select_readonly("My \"Box\"").expect("select");
    assert_eq!(
        selected,
        Selected {
            exists: 12,
            uidvalidity: 7,
            uidnext: 42,
        }
    );
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!(
            "W1 CAPABILITY\r\n",
            r#"W2 EXAMINE "My \"Box\"""#,
            "\r\n",
        )
    );
}

#[test]
fn select_readonly_requires_complete_state() {
    let script = concat!(
        "* 3 EXISTS\r\n",
        "W2 OK [READ-ONLY] EXAMINE completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let error = client.select_readonly("INBOX").expect_err("incomplete");
    assert!(matches!(error, ImapError::Protocol(_)));
    drop(client);
    handle.join().expect("thread");
}

#[test]
fn select_opens_the_mailbox_for_writing() {
    let script = concat!(
        "* FLAGS (\\Seen \\Deleted)\r\n",
        "* 5 EXISTS\r\n",
        "* 0 RECENT\r\n",
        "* OK [UIDVALIDITY 9] UIDs valid\r\n",
        "* OK [UIDNEXT 6] Predicted next UID\r\n",
        "W2 OK [READ-WRITE] SELECT completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let selected = client.select("INBOX").expect("select");
    assert_eq!(
        selected,
        Selected {
            exists: 5,
            uidvalidity: 9,
            uidnext: 6,
        }
    );
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!("W1 CAPABILITY\r\n", "W2 SELECT \"INBOX\"\r\n")
    );
}
```

Add `pub mod mailbox;` to `webmail/src/imap/mod.rs` after `pub mod item;`, and create `webmail/src/imap/mailbox.rs` with the test wiring only:

```rust
//! Команды LIST, EXAMINE и SELECT: список ящиков и выбор ящика для чтения или для записи.

#[cfg(test)]
#[path = "mailbox_tests.rs"]
mod mailbox_tests;
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test --locked -p litterkeep-webmail --lib imap::mailbox`
Expected: FAIL to compile, unresolved names `Mailbox`, `Selected` and missing methods `list_mailboxes`, `select_readonly`, `select` on `Client`.

- [ ] **Step 3: Write the implementation**

Replace `webmail/src/imap/mailbox.rs`:

```rust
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
```

Modify `webmail/src/imap/mod.rs`: replace `use std::collections::BTreeSet;` with `use std::collections::{BTreeSet, VecDeque};` and add after `collect_untagged`:

```rust
/// Строка untagged-ответа и очередь её литералов.
type ResponseLine = (String, VecDeque<Vec<u8>>);

/// Пары «строка и её литералы» из untagged-списка ответа.
fn response_lines(response: &Response) -> Result<Vec<ResponseLine>, ImapError> {
    let mut lines = Vec::new();
    let mut index = 0;
    while let Some(Untagged::Line(line)) = response.untagged.get(index) {
        let expected = line.matches('\0').count();
        index += 1;
        let mut literals = VecDeque::with_capacity(expected);
        while literals.len() < expected {
            let Some(Untagged::Literal(bytes)) = response.untagged.get(index) else {
                return Err(protocol("IMAP literal count mismatch"));
            };
            literals.push_back(bytes.clone());
            index += 1;
        }
        lines.push((line.clone(), literals));
    }
    if response.untagged.get(index).is_some() {
        return Err(protocol("IMAP literal without a line"));
    }
    Ok(lines)
}
```

- [ ] **Step 4: Run the tests and the gate**

Run: `cargo test --locked -p litterkeep-webmail --lib` - Expected: PASS, 34 tests (6 new).
Run: `cargo fmt --all`, `cargo fmt --all -- --check`, `cargo clippy --locked -p litterkeep-webmail --all-targets -- -D warnings`.

- [ ] **Step 5: Commit**

```powershell
git add webmail
git commit -m "feat: add webmail imap mailbox commands"
```
