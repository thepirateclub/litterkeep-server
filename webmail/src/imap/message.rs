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
        let response = self.execute(&format!(
            "UID FETCH {set} (UID FLAGS ENVELOPE BODYSTRUCTURE)"
        ))?;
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
        body_bytes(&response.untagged).ok_or_else(|| protocol(format!("message {uid} has no body")))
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
