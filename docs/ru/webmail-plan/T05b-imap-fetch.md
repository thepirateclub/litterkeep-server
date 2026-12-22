# Задача T5: Разборщик элементов IMAP и интерпретатор FETCH (часть 2 из 2)

Часть плана реализации веб-почты. Этот файл продолжает [T05a-imap-parser-tests.md](T05a-imap-parser-tests.md) с шага 3.

- [ ] **Шаг 3: Написать реализацию**

Замените `webmail/src/imap/item.rs`:

```rust
//! Разбор элементов IMAP-ответа: атомы, строки, литералы и вложенные списки.

use super::{ImapError, protocol};
use std::collections::VecDeque;

/// Элемент данных IMAP-ответа.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Item {
    /// Атом без кавычек: числа, флаги, имена полей.
    Atom(String),
    /// Quoted string с уже снятым экранированием.
    Text(String),
    /// Литерал, подставленный на место NUL в строке.
    Bytes(Vec<u8>),
    /// Вложенный список в скобках.
    List(Vec<Item>),
    /// Ключевое слово NIL.
    Nil,
}

/// Разбирает последовательность элементов строки и очередь её литералов.
pub fn parse_items(line: &str, literals: &mut VecDeque<Vec<u8>>) -> Result<Vec<Item>, ImapError> {
    Parser {
        chars: line.chars().peekable(),
        literals,
    }
    .sequence(false)
}

/// Извлекает строковое значение из атома, quoted string или литерала.
pub(super) fn text_of(item: &Item) -> Result<String, ImapError> {
    match item {
        Item::Atom(value) | Item::Text(value) => Ok(value.clone()),
        Item::Bytes(bytes) => {
            String::from_utf8(bytes.clone()).map_err(|_| protocol("IMAP string is not UTF-8"))
        }
        Item::Nil => Ok(String::new()),
        Item::List(_) => Err(protocol("IMAP string expected")),
    }
}

struct Parser<'a> {
    chars: std::iter::Peekable<std::str::Chars<'a>>,
    literals: &'a mut VecDeque<Vec<u8>>,
}

impl Parser<'_> {
    fn sequence(&mut self, inside_list: bool) -> Result<Vec<Item>, ImapError> {
        let mut items = Vec::new();
        loop {
            self.skip_spaces();
            match self.chars.peek().copied() {
                None if inside_list => return Err(protocol("unterminated IMAP list")),
                None => return Ok(items),
                Some(')') if inside_list => {
                    self.chars.next();
                    return Ok(items);
                }
                Some(')') => return Err(protocol("unexpected closing parenthesis")),
                Some('(') => {
                    self.chars.next();
                    items.push(Item::List(self.sequence(true)?));
                }
                Some('"') => {
                    self.chars.next();
                    items.push(Item::Text(self.quoted()?));
                }
                Some('\0') => {
                    self.chars.next();
                    let bytes = self
                        .literals
                        .pop_front()
                        .ok_or_else(|| protocol("IMAP literal is missing"))?;
                    items.push(Item::Bytes(bytes));
                }
                Some('\r' | '\n') => {
                    return Err(protocol("control character in IMAP item"));
                }
                Some(_) => {
                    let value = self.atom();
                    if value.is_empty() {
                        return Err(protocol("empty IMAP atom"));
                    }
                    items.push(match value.eq_ignore_ascii_case("NIL") {
                        true => Item::Nil,
                        false => Item::Atom(value),
                    });
                }
            }
        }
    }

    fn skip_spaces(&mut self) {
        while matches!(self.chars.peek().copied(), Some(' ' | '\t')) {
            self.chars.next();
        }
    }

    fn atom(&mut self) -> String {
        let mut value = String::new();
        while let Some(character) = self.chars.peek().copied() {
            match character {
                ' ' | '\t' | '(' | ')' | '"' | '\0' | '\r' | '\n' => break,
                _ => {
                    value.push(character);
                    self.chars.next();
                }
            }
        }
        value
    }

    fn quoted(&mut self) -> Result<String, ImapError> {
        let mut value = String::new();
        let mut escaped = false;
        for character in self.chars.by_ref() {
            match (escaped, character) {
                (true, '"' | '\\') => {
                    value.push(character);
                    escaped = false;
                }
                (true, _) => return Err(protocol("invalid escape in IMAP quoted string")),
                (false, '\\') => escaped = true,
                (false, '"') => return Ok(value),
                (false, '\r' | '\n' | '\0') => {
                    return Err(protocol("control character in IMAP quoted string"));
                }
                (false, ordinary) => value.push(ordinary),
            }
        }
        Err(protocol("unterminated IMAP quoted string"))
    }
}
```

Замените `webmail/src/imap/fetch.rs`:

```rust
//! Сводка FETCH: конверт, флаги и признак вложения из BODYSTRUCTURE.

use super::item::{Item, text_of};
use super::{ImapError, Untagged, protocol};

/// Адрес из IMAP ENVELOPE.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Address {
    pub name: String,
    pub mailbox: String,
    pub host: String,
}

/// Десять полей IMAP ENVELOPE, сведённые к нужным интерфейсу.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Envelope {
    pub date: String,
    pub subject: String,
    pub from: Vec<Address>,
    pub to: Vec<Address>,
    pub cc: Vec<Address>,
    pub bcc: Vec<Address>,
    pub in_reply_to: String,
    pub message_id: String,
}

/// Сводка письма для списка ящика.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MessageSummary {
    pub uid: u32,
    pub flags: Vec<String>,
    pub envelope: Envelope,
    pub has_attachment: bool,
}

/// Разбирает пары атрибутов и значений одной FETCH-строки.
pub fn parse_summary(items: &[Item]) -> Result<MessageSummary, ImapError> {
    let mut uid = None;
    let mut flags = Vec::new();
    let mut envelope = Envelope::default();
    let mut has_attachment = false;
    let mut index = 0;
    while index + 1 < items.len() {
        match field_name(&items[index]).as_str() {
            "UID" => uid = Some(parse_u32(&items[index + 1])?),
            "FLAGS" => flags = string_list(&items[index + 1])?,
            "ENVELOPE" => envelope = parse_envelope(&items[index + 1])?,
            "BODYSTRUCTURE" => has_attachment = attachment(&items[index + 1])?,
            _ => {}
        }
        index += 2;
    }
    let uid = uid.ok_or_else(|| protocol("FETCH has no UID"))?;
    Ok(MessageSummary {
        uid,
        flags,
        envelope,
        has_attachment,
    })
}

/// Возвращает байты первого литерала ответа: тело письма или части.
pub fn body_bytes(untagged: &[Untagged]) -> Option<Vec<u8>> {
    untagged.iter().find_map(|item| match item {
        Untagged::Literal(bytes) => Some(bytes.clone()),
        Untagged::Line(_) => None,
    })
}

fn field_name(item: &Item) -> String {
    match item {
        Item::Atom(value) | Item::Text(value) => value.to_ascii_uppercase(),
        Item::Bytes(_) | Item::List(_) | Item::Nil => String::new(),
    }
}

fn parse_u32(item: &Item) -> Result<u32, ImapError> {
    let value = text_of(item)?;
    value
        .parse()
        .map_err(|_| protocol(format!("IMAP number expected: {value}")))
}

fn string_list(item: &Item) -> Result<Vec<String>, ImapError> {
    let Item::List(entries) = item else {
        return Err(protocol("IMAP list expected"));
    };
    entries.iter().map(text_of).collect()
}

fn parse_addresses(item: &Item) -> Result<Vec<Address>, ImapError> {
    let entries = match item {
        Item::Nil => return Ok(Vec::new()),
        Item::List(entries) => entries,
        Item::Atom(_) | Item::Text(_) | Item::Bytes(_) => {
            return Err(protocol("ENVELOPE address list expected"));
        }
    };
    let mut addresses = Vec::new();
    for entry in entries {
        let Item::List(fields) = entry else {
            return Err(protocol("ENVELOPE address has no 4 fields"));
        };
        if fields.len() != 4 {
            return Err(protocol("ENVELOPE address has no 4 fields"));
        }
        let name = text_of(&fields[0])?;
        let mailbox = text_of(&fields[2])?;
        let host = text_of(&fields[3])?;
        // RFC 3501 7.4.2: граница группы имеет NIL вместо host и адресом не является.
        if mailbox.is_empty() || host.is_empty() {
            continue;
        }
        addresses.push(Address {
            name,
            mailbox,
            host,
        });
    }
    Ok(addresses)
}

fn parse_envelope(item: &Item) -> Result<Envelope, ImapError> {
    let Item::List(fields) = item else {
        return Err(protocol("ENVELOPE is not a list"));
    };
    if fields.len() != 10 {
        return Err(protocol("ENVELOPE has no 10 fields"));
    }
    Ok(Envelope {
        date: text_of(&fields[0])?,
        subject: text_of(&fields[1])?,
        from: parse_addresses(&fields[2])?,
        to: parse_addresses(&fields[5])?,
        cc: parse_addresses(&fields[6])?,
        bcc: parse_addresses(&fields[7])?,
        in_reply_to: text_of(&fields[8])?,
        message_id: text_of(&fields[9])?,
    })
}

/// Проверяет листья BODYSTRUCTURE и рекурсивно обходит multipart.
fn attachment(item: &Item) -> Result<bool, ImapError> {
    let fields = match item {
        Item::Nil => return Ok(false),
        Item::List(fields) => fields,
        Item::Atom(_) | Item::Text(_) | Item::Bytes(_) => {
            return Err(protocol("BODYSTRUCTURE is not a list"));
        }
    };
    let Some(first) = fields.first() else {
        return Ok(false);
    };
    if let Item::List(_) = first {
        for child in fields {
            if !matches!(child, Item::List(_)) {
                break;
            }
            if attachment(child)? {
                return Ok(true);
            }
        }
        return Ok(false);
    }
    leaf_attachment(fields)
}

fn leaf_attachment(fields: &[Item]) -> Result<bool, ImapError> {
    let Some(kind_item) = fields.first() else {
        return Err(protocol("BODYSTRUCTURE leaf is empty"));
    };
    let kind = text_of(kind_item)?.to_ascii_uppercase();
    // Лист не text/* и не multipart/*, включая message/rfc822, считается вложением.
    if kind != "TEXT" && kind != "MULTIPART" {
        return Ok(true);
    }
    let index = match kind.as_str() {
        "TEXT" => 9,
        _ => 8,
    };
    let attached = match fields.get(index) {
        Some(Item::List(disposition)) => match disposition.first() {
            Some(Item::Atom(token) | Item::Text(token)) => token.eq_ignore_ascii_case("attachment"),
            Some(Item::Bytes(token)) => token.eq_ignore_ascii_case(b"attachment"),
            Some(Item::List(_) | Item::Nil) | None => false,
        },
        _ => false,
    };
    Ok(attached)
}

#[cfg(test)]
#[path = "parse_tests.rs"]
mod parse_tests;
```

- [ ] **Шаг 4: Запустить тесты и проверки**

Запуск: `cargo test --locked -p litterkeep-webmail --lib` - Ожидается: PASS, 28 тестов (10 новых).
Запуск: `cargo fmt --all`, `cargo fmt --all -- --check`, `cargo clippy --locked -p litterkeep-webmail --all-targets -- -D warnings`.

- [ ] **Шаг 5: Коммит**

```powershell
git add webmail
git commit -m "feat: add webmail imap response parser"
```
