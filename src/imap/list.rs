//! Типизированный разбор LIST, LIST-EXTENDED и устаревшей команды LSUB.

use super::Command;
use super::folder::{ListPattern, ListReturnOptions, ListSelection};
use super::tokenizer::{StringMode, Token};

/// Имя начальной selection-опции после проверки сетевого atom.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum SelectionOption {
    Subscribed,
    SpecialUse,
    RecursiveMatch,
    Remote,
}

/// Узкий типизированный набор LIST RETURN, чтобы неизвестный atom не дошёл до reactor.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum ReturnOption {
    SpecialUse,
    Subscribed,
    Children,
    Status,
}

/// Разбирает LIST и не переносит необработанные имена опций в reactor.
pub fn parse(mut tokens: impl Iterator<Item = Token>) -> Command {
    parse_with_mode(&mut tokens, StringMode::Legacy)
}

/// Разбирает LIST selection и имена в явно выбранном wire string mode.
pub(super) fn parse_with_mode(
    tokens: &mut impl Iterator<Item = Token>,
    mode: StringMode,
) -> Command {
    match tokens.next() {
        Some(Token::ListStart) => parse_extended(tokens, mode),
        Some(first) => {
            let restored = std::iter::once(first).chain(tokens);
            parse_basic(restored, mode)
        }
        None => Command::Unsupported,
    }
}

fn parse_extended(tokens: &mut impl Iterator<Item = Token>, mode: StringMode) -> Command {
    let Some(selection) = parse_selection(tokens) else {
        return Command::Unsupported;
    };
    let Some((pattern, returns)) = parse_pattern(tokens, mode) else {
        return Command::Unsupported;
    };
    match (selection.subscribed, selection.special_use) {
        (false, false) => Command::List { pattern, returns },
        (true, false) | (false, true) | (true, true) => Command::ListSelection {
            pattern,
            selection,
            returns,
        },
    }
}

/// Собирает selection options как множество: порядок и повторы не меняют смысл.
fn parse_selection(tokens: &mut impl Iterator<Item = Token>) -> Option<ListSelection> {
    let mut selection = ListSelection::default();
    let mut remote = false;
    loop {
        match tokens.next() {
            Some(Token::ListEnd) => break,
            Some(Token::Text(name)) => match selection_option(&name)? {
                SelectionOption::Subscribed => selection.subscribed = true,
                SelectionOption::SpecialUse => selection.special_use = true,
                SelectionOption::RecursiveMatch => selection.recursive_match = true,
                SelectionOption::Remote => remote = true,
            },
            _ => return None,
        }
    }
    match (
        selection.recursive_match,
        selection.subscribed,
        selection.special_use,
    ) {
        (true, false, false) => None,
        (_, _, _) => {
            // В сервере пока нет модели удалённых mailbox, поэтому REMOTE не
            // добавляет отдельные имена и не меняет локальную выборку.
            let _remote_is_ignored_without_remote_mailboxes = remote;
            Some(selection)
        }
    }
}

/// Сравнивает имя atom только на сетевой границе и возвращает типизированный enum.
fn selection_option(name: &str) -> Option<SelectionOption> {
    match name.to_ascii_uppercase().as_str() {
        "SUBSCRIBED" => Some(SelectionOption::Subscribed),
        "SPECIAL-USE" => Some(SelectionOption::SpecialUse),
        "RECURSIVEMATCH" => Some(SelectionOption::RecursiveMatch),
        "REMOTE" => Some(SelectionOption::Remote),
        _ => None,
    }
}

fn parse_basic(mut tokens: impl Iterator<Item = Token>, mode: StringMode) -> Command {
    match parse_pattern_tail(&mut tokens, true, true, mode) {
        Some((pattern, returns)) => Command::List { pattern, returns },
        None => Command::Unsupported,
    }
}

/// Разбирает reference, pattern и поддерживаемые RETURN options.
fn parse_pattern(
    tokens: &mut impl Iterator<Item = Token>,
    mode: StringMode,
) -> Option<(ListPattern, ListReturnOptions)> {
    parse_pattern_tail(tokens, false, true, mode)
}

fn parse_pattern_tail(
    tokens: &mut impl Iterator<Item = Token>,
    allow_root: bool,
    allow_multi: bool,
    mode: StringMode,
) -> Option<(ListPattern, ListReturnOptions)> {
    let reference = next_astring(tokens)?;
    let pattern = match tokens.next()? {
        Token::ListStart if allow_multi => multi_pattern(tokens, &reference, mode)?,
        token => {
            let value = super::token_values::list_mailbox_value(token)?;
            single_pattern(&reference, &value, allow_root, mode)?
        }
    };
    match tokens.next() {
        None => Some((pattern, ListReturnOptions::default())),
        Some(Token::Text(return_name)) if return_name.eq_ignore_ascii_case("RETURN") => {
            parse_return(tokens, pattern)
        }
        _ => None,
    }
}

/// RFC 9051 §6.3.9: syntactically valid, но не принятый сервером legacy
/// pattern молча игнорируется; невалидный UTF-8 в Utf8Accept остаётся BAD.
fn resolve_list_pattern(reference: &str, pattern: &str, mode: StringMode) -> Option<ListPattern> {
    super::list_reference::resolve_with_mode(reference, pattern, mode).or(match mode {
        StringMode::Legacy => Some(ListPattern::Union(Vec::new())),
        StringMode::Utf8Accept => None,
    })
}

/// Разрешает один pattern относительно reference по прежним базовым правилам.
fn single_pattern(
    reference: &str,
    pattern: &str,
    allow_root: bool,
    mode: StringMode,
) -> Option<ListPattern> {
    let resolved = resolve_list_pattern(reference, pattern, mode)?;
    match (allow_root, pattern.is_empty(), reference.is_empty()) {
        (false, true, true) => Some(ListPattern::Exact(String::new())),
        _ => Some(resolved),
    }
}

/// Разбирает RFC 5258 mailbox-list; пустые шаблоны extended syntax игнорируются.
fn multi_pattern(
    tokens: &mut impl Iterator<Item = Token>,
    reference: &str,
    mode: StringMode,
) -> Option<ListPattern> {
    let mut items = 0_usize;
    let mut patterns = Vec::new();
    loop {
        match tokens.next()? {
            Token::ListEnd => break,
            token => {
                items = items.saturating_add(1);
                let value = super::token_values::list_mailbox_value(token)?;
                if value.is_empty() {
                    continue;
                }
                patterns.push(resolve_list_pattern(reference, &value, mode)?);
            }
        }
    }
    match items {
        0 => None,
        _ => Some(ListPattern::Union(patterns)),
    }
}

fn parse_return(
    tokens: &mut impl Iterator<Item = Token>,
    pattern: ListPattern,
) -> Option<(ListPattern, ListReturnOptions)> {
    if !matches!(tokens.next(), Some(Token::ListStart)) {
        return None;
    }
    let mut options = ListReturnOptions::default();
    loop {
        match tokens.next() {
            Some(Token::ListEnd) => break,
            Some(Token::Text(name)) => match return_option(&name)? {
                ReturnOption::SpecialUse => options.special_use = true,
                ReturnOption::Subscribed => options.subscribed = true,
                ReturnOption::Children => options.children = true,
                ReturnOption::Status => {
                    options.status = super::status::parse_return_attributes(tokens)?;
                }
            },
            _ => return None,
        }
    }
    match tokens.next() {
        None => Some((pattern, options)),
        _ => None,
    }
}

/// Сравнение текста протокола ограничено parser boundary и возвращает enum.
fn return_option(name: &str) -> Option<ReturnOption> {
    match name.to_ascii_uppercase().as_str() {
        "SPECIAL-USE" => Some(ReturnOption::SpecialUse),
        "SUBSCRIBED" => Some(ReturnOption::Subscribed),
        "CHILDREN" => Some(ReturnOption::Children),
        "STATUS" => Some(ReturnOption::Status),
        _ => None,
    }
}

/// Сохраняет двухстрочную грамматику и прежнюю семантику LSUB.
pub fn parse_lsub(mut tokens: impl Iterator<Item = Token>) -> Command {
    parse_lsub_with_mode(&mut tokens, StringMode::Legacy)
}

/// Разбирает LSUB reference/pattern в выбранном string mode.
pub(super) fn parse_lsub_with_mode(
    tokens: &mut impl Iterator<Item = Token>,
    mode: StringMode,
) -> Command {
    match parse_pattern_tail(tokens, false, false, mode) {
        Some((pattern, _)) => Command::Lsub { pattern },
        None => Command::Unsupported,
    }
}

fn next_astring(tokens: &mut impl Iterator<Item = Token>) -> Option<String> {
    tokens.next().and_then(super::token_values::astring_value)
}
