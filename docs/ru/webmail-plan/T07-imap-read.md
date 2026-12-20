# Задача T7: Команды чтения IMAP

Часть плана реализации веб-почты. Сначала прочитайте [README.md](README.md): в нём изложены глобальные ограничения, общий контракт, формы JSON и факты о сервере.

**Файлы:**
- Создать: `webmail/src/imap/message.rs`, `webmail/src/imap/read_tests.rs`
- Изменить: `webmail/src/imap/mod.rs` (добавить `pub mod message;`)

**Интерфейсы:**
- Использует: `imap::{Client, ImapError, Response, protocol, response_lines}` и `imap::item::{Item, parse_items, text_of}` из T4-T6; `imap::fetch::{MessageSummary, parse_summary, body_bytes}` из T5.
- Предоставляет: `message::SearchPage { uids: Vec<u32>, total: u32 }` и `impl Client { search_uids, fetch_summaries, fetch_message, fetch_part }` как в общем контракте.

Окно страницы: `search_uids(criteria, skip, count)` отправляет `UID SEARCH RETURN (PARTIAL -<skip+count>:-<skip+1> COUNT) criteria`, поэтому `skip = 0` это `count` самых новых результатов; сервер отвечает `* ESEARCH (TAG "W2") UID PARTIAL (-50:-1 <uid-set>) COUNT <n>` и повторяет диапазон (`tests/blackbox/imap_partial.py:69-73`). При `count == 0` возвращается пустая страница без команды. Набор UID возрастает; API сортирует его по убыванию для списка от новых к старым. Список UID разворачивается из последовательного набора PARTIAL и ограничивается `count` значениями, поэтому некорректный громадный диапазон не может выделить неограниченную память. `fetch_part` принимает только числовые разделённые точками пути секций (цифры и `.`), поэтому строка секции из API не может внедрить команду IMAP. `body_bytes` возвращает первый литерал ответа.

- [ ] **Шаг 1: Написать падающие тесты**

Создайте `webmail/src/imap/read_tests.rs`:

```rust
use super::*;
use crate::imap::ImapError;
use crate::imap::peer_support::client_with;

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).expect("utf8")
}

#[test]
fn search_uids_sends_partial_request_and_parses_uids() {
    let script = concat!(
        "* ESEARCH (TAG \"W2\") UID PARTIAL (-50:-1 10,11,12) COUNT 3\r\n",
        "W2 OK SEARCH completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let page = client.search_uids("ALL", 0, 50).expect("search");
    assert_eq!(page.uids, vec![10, 11, 12]);
    assert_eq!(page.total, 3);
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!(
            "W1 CAPABILITY\r\n",
            "W2 UID SEARCH RETURN (PARTIAL -50:-1 COUNT) ALL\r\n",
        )
    );
}

#[test]
fn search_uids_expands_ranges_from_second_page() {
    let script = concat!(
        "* ESEARCH (TAG \"W2\") UID PARTIAL (-100:-51 60:62,70) COUNT 40\r\n",
        "W2 OK SEARCH completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let page = client.search_uids("UNSEEN", 50, 50).expect("search");
    assert_eq!(page.uids, vec![60, 61, 62, 70]);
    assert_eq!(page.total, 40);
    drop(client);
    let received = text(handle.join().expect("thread"));
    assert!(
        received.contains("W2 UID SEARCH RETURN (PARTIAL -100:-51 COUNT) UNSEEN\r\n"),
        "{received}"
    );
}

#[test]
fn search_uids_handles_nil_and_zero_count() {
    let script = concat!(
        "* ESEARCH (TAG \"W2\") UID PARTIAL (-50:-1 NIL) COUNT 0\r\n",
        "W2 OK SEARCH completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let page = client.search_uids("ALL", 0, 50).expect("page");
    assert!(page.uids.is_empty());
    assert_eq!(page.total, 0);
    let empty = client.search_uids("ALL", 0, 0).expect("empty");
    assert!(empty.uids.is_empty());
    assert_eq!(empty.total, 0);
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!(
            "W1 CAPABILITY\r\n",
            "W2 UID SEARCH RETURN (PARTIAL -50:-1 COUNT) ALL\r\n",
        )
    );
}

#[test]
fn search_uids_reports_rejection_and_missing_esearch() {
    let script = concat!(
        "W2 NO SEARCH failed\r\n",
        "W3 OK SEARCH completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let error = client.search_uids("ALL", 0, 50).expect_err("rejected");
    assert!(matches!(error, ImapError::Rejected { .. }));
    let error = client.search_uids("ALL", 0, 50).expect_err("missing");
    assert!(matches!(error, ImapError::Protocol(_)));
    drop(client);
    handle.join().expect("thread");
}

#[test]
fn fetch_summaries_parses_envelope_flags_and_attachment() {
    let script = concat!(
        "* 1 FETCH (UID 7 FLAGS (\\Seen) ENVELOPE (\"Mon, 1 Jan 2026 10:00:00 +0000\" \"Report\"",
        " ((\"Alice\" NIL \"alice\" \"litterkeep.test\")) ((\"Alice\" NIL \"alice\" \"litterkeep.test\"))",
        " ((\"Alice\" NIL \"alice\" \"litterkeep.test\")) ((\"Bob\" NIL \"bob\" \"litterkeep.test\"))",
        " NIL NIL NIL \"<report@litterkeep.test>\")",
        " BODYSTRUCTURE ((\"TEXT\" \"PLAIN\" (\"CHARSET\" \"UTF-8\") NIL NIL \"7BIT\" 5 1)",
        " (\"APPLICATION\" \"PDF\" (\"NAME\" \"a.pdf\") NIL NIL \"BASE64\" 100) \"MIXED\"))\r\n",
        "* 2 FETCH (UID 9 FLAGS () ENVELOPE (NIL \"Hi\" ((\"Bob\" NIL \"bob\" \"litterkeep.test\"))",
        " ((\"Bob\" NIL \"bob\" \"litterkeep.test\")) ((\"Bob\" NIL \"bob\" \"litterkeep.test\"))",
        " ((\"Alice\" NIL \"alice\" \"litterkeep.test\")) NIL NIL NIL NIL)",
        " BODYSTRUCTURE (\"TEXT\" \"PLAIN\" (\"CHARSET\" \"UTF-8\") NIL NIL \"7BIT\" 2 1))\r\n",
        "W2 OK FETCH completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let summaries = client.fetch_summaries(&[7, 9]).expect("fetch");
    assert_eq!(summaries.len(), 2);
    let first = &summaries[0];
    assert_eq!(first.uid, 7);
    assert_eq!(first.flags, vec!["\\Seen".to_owned()]);
    assert_eq!(first.envelope.subject, "Report");
    assert_eq!(first.envelope.from[0].mailbox, "alice");
    assert_eq!(first.envelope.to[0].mailbox, "bob");
    assert_eq!(first.envelope.message_id, "<report@litterkeep.test>");
    assert!(first.has_attachment);
    let second = &summaries[1];
    assert_eq!(second.uid, 9);
    assert!(second.flags.is_empty());
    assert_eq!(second.envelope.date, "");
    assert!(!second.has_attachment);
    drop(client);
    let received = text(handle.join().expect("thread"));
    assert!(
        received.contains("W2 UID FETCH 7,9 (UID FLAGS ENVELOPE BODYSTRUCTURE)\r\n"),
        "{received}"
    );
}

#[test]
fn fetch_message_returns_body_literal() {
    let script = concat!(
        "* 1 FETCH (UID 7 BODY[] {12}\r\n",
        "Subject: x\r\n",
        ")\r\n",
        "W2 OK FETCH completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let body = client.fetch_message(7).expect("message");
    assert_eq!(body, b"Subject: x\r\n");
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!(
            "W1 CAPABILITY\r\n",
            "W2 UID FETCH 7 (BODY.PEEK[])\r\n",
        )
    );
}

#[test]
fn fetch_part_returns_literal_and_validates_section() {
    let script = concat!(
        "* 1 FETCH (UID 7 BODY[2] {5}\r\n",
        "hello)\r\n",
        "W2 OK FETCH completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let part = client.fetch_part(7, "2").expect("part");
    assert_eq!(part, b"hello");
    let error = client.fetch_part(7, "2] BOGUS").expect_err("section");
    assert!(matches!(error, ImapError::Protocol(_)));
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!(
            "W1 CAPABILITY\r\n",
            "W2 UID FETCH 7 (BODY.PEEK[2])\r\n",
        )
    );
}

#[test]
fn fetch_message_requires_body_literal() {
    let script = "W2 OK FETCH completed\r\n";
    let (mut client, handle) = client_with(script);
    let error = client.fetch_message(9).expect_err("no body");
    assert!(matches!(error, ImapError::Protocol(_)));
    drop(client);
    handle.join().expect("thread");
}
```

Добавьте `pub mod message;` в `webmail/src/imap/mod.rs` после `pub mod mailbox;` и создайте `webmail/src/imap/message.rs` только с подключением тестов:

```rust
//! Команды чтения и изменения писем выбранного ящика.

#[cfg(test)]
#[path = "read_tests.rs"]
mod read_tests;
```

- [ ] **Шаг 2: Запустить тесты и убедиться, что они падают**

Запуск: `cargo test --locked -p litterkeep-webmail --lib imap::message`
Ожидается: ошибка компиляции, отсутствующие методы `search_uids`, `fetch_summaries`, `fetch_message`, `fetch_part` у `Client`.

- [ ] **Шаг 3: Написать реализацию**

Замените `webmail/src/imap/message.rs`:

```rust
//! Команды чтения и изменения писем выбранного ящика.

use super::fetch::{MessageSummary, body_bytes, parse_summary};
use super::item::{Item, parse_items, text_of};
use super::{Client, ImapError, protocol, response_lines};

#[cfg(test)]
#[path = "read_tests.rs"]
mod read_tests;

/// Страница результатов поиска: UID окна и общее число совпадений.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct SearchPage {
    pub uids: Vec<u32>,
    pub total: u32,
}

impl Client {
    /// Ищет письма и возвращает окно от новых писем через ESEARCH PARTIAL.
    ///
    /// Сервер разбирает SEARCH как RETURN (...), затем CHARSET и критерии
    /// (src/imap/search.rs:61), поэтому RETURN идёт до критериев. Отрицательный
    /// диапазон PARTIAL считает позиции от самого нового результата
    /// (src/imap/partial_range.rs:47-57).
    pub fn search_uids(
        &mut self,
        criteria: &str,
        skip: u32,
        count: u32,
    ) -> Result<SearchPage, ImapError> {
        if count == 0 {
            return Ok(SearchPage {
                uids: Vec::new(),
                total: 0,
            });
        }
        let far = skip.saturating_add(count);
        let near = skip.saturating_add(1);
        let response = self.execute(&format!(
            "UID SEARCH RETURN (PARTIAL -{far}:-{near} COUNT) {criteria}"
        ))?;
        for (line, mut literals) in response_lines(&response)? {
            let Some(rest) = line.strip_prefix("* ESEARCH ") else {
                continue;
            };
            let items = parse_items(rest, &mut literals)?;
            return esearch_page(&items, count);
        }
        Err(protocol("ESEARCH response is missing"))
    }

    /// Читает сводки писем одним UID FETCH по списку UID.
    pub fn fetch_summaries(&mut self, uids: &[u32]) -> Result<Vec<MessageSummary>, ImapError> {
        if uids.is_empty() {
            return Ok(Vec::new());
        }
        let set = uids
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let response =
            self.execute(&format!("UID FETCH {set} (UID FLAGS ENVELOPE BODYSTRUCTURE)"))?;
        let mut summaries = Vec::new();
        for (line, mut literals) in response_lines(&response)? {
            let Some(rest) = line.strip_prefix("* ") else {
                continue;
            };
            let Some((number, data)) = rest.split_once(" FETCH ") else {
                continue;
            };
            if number.is_empty() || !number.bytes().all(|byte| byte.is_ascii_digit()) {
                continue;
            }
            let items = parse_items(data, &mut literals)?;
            let inner = match items.as_slice() {
                [Item::List(inner)] => inner,
                _ => return Err(protocol("FETCH data is not a list")),
            };
            summaries.push(parse_summary(inner)?);
        }
        Ok(summaries)
    }

    /// Читает письмо целиком без установки флага Seen.
    pub fn fetch_message(&mut self, uid: u32) -> Result<Vec<u8>, ImapError> {
        let response = self.execute(&format!("UID FETCH {uid} (BODY.PEEK[])"))?;
        body_bytes(&response.untagged)
            .ok_or_else(|| protocol(format!("message {uid} has no body")))
    }

    /// Читает MIME-часть письма по номеру секции без установки флага Seen.
    pub fn fetch_part(&mut self, uid: u32, section: &str) -> Result<Vec<u8>, ImapError> {
        validate_section(section)?;
        let response = self.execute(&format!("UID FETCH {uid} (BODY.PEEK[{section}])"))?;
        body_bytes(&response.untagged)
            .ok_or_else(|| protocol(format!("part {section} has no body")))
    }
}

fn esearch_page(items: &[Item], limit: u32) -> Result<SearchPage, ImapError> {
    let mut uids: Option<Vec<u32>> = None;
    let mut total: Option<u32> = None;
    for (position, item) in items.iter().enumerate() {
        let Item::Atom(name) = item else {
            continue;
        };
        if name.eq_ignore_ascii_case("PARTIAL") {
            let Some(Item::List(partial)) = items.get(position + 1) else {
                return Err(protocol("ESEARCH PARTIAL has no list"));
            };
            let Some(value) = partial.get(1) else {
                return Err(protocol("ESEARCH PARTIAL has no value"));
            };
            let value = text_of(value)?;
            uids = Some(match value.eq_ignore_ascii_case("NIL") {
                true => Vec::new(),
                false => parse_uid_set(&value, limit)?,
            });
        } else if name.eq_ignore_ascii_case("COUNT") {
            let Some(Item::Atom(value)) = items.get(position + 1) else {
                return Err(protocol("ESEARCH COUNT has no value"));
            };
            total = Some(
                value
                    .parse()
                    .map_err(|_| protocol(format!("invalid COUNT: {value}")))?,
            );
        }
    }
    match (uids, total) {
        (Some(uids), Some(total)) => Ok(SearchPage { uids, total }),
        (Some(_), None) => Err(protocol("ESEARCH has no COUNT")),
        (None, _) => Err(protocol("ESEARCH has no PARTIAL")),
    }
}

fn parse_uid_set(value: &str, limit: u32) -> Result<Vec<u32>, ImapError> {
    let mut uids = Vec::new();
    for part in value.split(',').filter(|part| !part.is_empty()) {
        let (start, end) = match part.split_once(':') {
            Some((start, end)) => (parse_uid(start)?, parse_uid(end)?),
            None => {
                let single = parse_uid(part)?;
                (single, single)
            }
        };
        if start > end {
            return Err(protocol(format!("invalid UID range: {part}")));
        }
        for uid in start..=end {
            if uids.len() >= limit as usize {
                return Err(protocol("ESEARCH result exceeds requested page"));
            }
            uids.push(uid);
        }
    }
    Ok(uids)
}

fn parse_uid(value: &str) -> Result<u32, ImapError> {
    value
        .parse()
        .map_err(|_| protocol(format!("invalid UID: {value}")))
}

fn validate_section(section: &str) -> Result<(), ImapError> {
    let valid = !section.is_empty()
        && section
            .chars()
            .all(|character| character.is_ascii_digit() || character == '.');
    match valid {
        true => Ok(()),
        false => Err(protocol(format!("invalid MIME section: {section}"))),
    }
}
```

- [ ] **Шаг 4: Запустить тесты и проверки**

Запуск: `cargo test --locked -p litterkeep-webmail --lib` - Ожидается: PASS, 40 тестов (8 новых).
Запуск: `cargo fmt --all`, `cargo fmt --all -- --check`, `cargo clippy --locked -p litterkeep-webmail --all-targets -- -D warnings`.

- [ ] **Шаг 5: Коммит**

```powershell
git add webmail
git commit -m "feat: add webmail imap read commands"
```
