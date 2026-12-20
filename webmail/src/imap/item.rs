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
