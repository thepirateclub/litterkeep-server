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
