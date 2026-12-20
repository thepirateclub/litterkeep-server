//! RFC 5173 body test: bounded MIME-проекции без изменения match captures.

use super::super::ExecutionError;
use super::MessageContext;
use super::variable_arguments;
use crate::mime::charset::Charset;
use crate::mime::parameters::MediaType;
use crate::mime::tree::{self, Entity};
use crate::sieve::ast::{BodyTransform, StringMatch};
use crate::sieve::matching::{self, MatchOutcome};
use crate::sieve::variables::VariableStore;
use std::borrow::Cow;
use std::cell::{Cell, OnceCell};

/// Нижняя граница бюджета сканирования для небольших писем.
const MIN_BODY_SCAN_BYTES: usize = 16 * 1024 * 1024;
/// Верхняя граница бюджета сканирования одного исполнения.
const MAX_BODY_SCAN_BYTES: usize = 256 * 1024 * 1024;
/// Во сколько раз размер письма оплачивает суммарное сканирование parts.
const BODY_SCAN_FACTOR: usize = 8;
/// Суммарный предел шагов glob по всем body tests одного исполнения.
const MAX_BODY_GLOB_STEPS: usize = 16_000_000;

/// Ленивый кэш разбора письма и расходуемые бюджеты одного исполнения.
pub(crate) struct BodyContext {
    raw_body: OnceCell<Option<usize>>,
    tree: OnceCell<Result<Entity, &'static str>>,
    scan_remaining: Cell<usize>,
    glob_remaining: Cell<usize>,
}

impl BodyContext {
    /// Создаёт кэш с лимитами, пропорциональными размеру письма.
    pub(crate) fn new(message_size: usize) -> Self {
        Self {
            raw_body: OnceCell::new(),
            tree: OnceCell::new(),
            scan_remaining: Cell::new(body_scan_limit(message_size)),
            glob_remaining: Cell::new(MAX_BODY_GLOB_STEPS),
        }
    }

    fn consume_scan(&self, work: usize) -> Result<(), ExecutionError> {
        let remaining = self.scan_remaining.get();
        match remaining.checked_sub(work) {
            Some(value) => {
                self.scan_remaining.set(value);
                Ok(())
            }
            None => Err(ExecutionError::MatcherLimit),
        }
    }

    fn raw_body_offset(&self, raw: &[u8]) -> Option<usize> {
        *self.raw_body.get_or_init(|| find_empty_line_end(raw))
    }

    fn parsed(&self, raw: &[u8]) -> Result<&Entity, &'static str> {
        self.tree
            .get_or_init(|| tree::parse(raw))
            .as_ref()
            .map_err(|error| *error)
    }
}

fn body_scan_limit(message_size: usize) -> usize {
    message_size
        .saturating_mul(BODY_SCAN_FACTOR)
        .clamp(MIN_BODY_SCAN_BYTES, MAX_BODY_SCAN_BYTES)
}

/// Находит конец первой пустой строки после header без строгого parser-а.
///
/// Для :raw тело обязано оставаться доступным даже при синтаксически
/// повреждённых header-ах (RFC 5173 §5.1). Отсутствие пустой строки означает
/// header-only сообщение, для которого все body tests ложны.
fn find_empty_line_end(raw: &[u8]) -> Option<usize> {
    let mut start = 0_usize;
    while let Some(position) = raw.get(start..)?.iter().position(|byte| *byte == b'\n') {
        let newline = start.saturating_add(position);
        let line = raw.get(start..newline)?;
        let empty = line.is_empty() || line == b"\r";
        if empty {
            return Some(newline.saturating_add(1));
        }
        start = newline.saturating_add(1);
    }
    None
}

/// Вычисляет body test без обновления match variables (RFC 5173 §6).
pub(super) fn matches(
    transform: &BodyTransform,
    matcher: &StringMatch,
    context: &MessageContext<'_>,
    store: &VariableStore,
    variables: &super::MatchVariables,
) -> Result<bool, ExecutionError> {
    let Some(raw) = context.raw else {
        return Ok(false);
    };
    let matcher = variable_arguments::expand_matcher(
        matcher,
        store,
        variables.octets(),
        context.variables_enabled,
    )?;
    match transform {
        BodyTransform::Raw => {
            let Some(offset) = context.body.raw_body_offset(raw) else {
                return Ok(false);
            };
            let Some(body) = raw.get(offset..) else {
                return Ok(false);
            };
            body_string_matches(body, &matcher, &context.body)
        }
        BodyTransform::Text => {
            let types = vec![b"text".to_vec()];
            content_matches(raw, &types, &matcher, &context.body)
        }
        BodyTransform::Content(types) => {
            let types = variable_arguments::expand_octet_strings(
                types,
                store,
                variables.octets(),
                context.variables_enabled,
            )?;
            content_matches(raw, &types, &matcher, &context.body)
        }
    }
}

fn content_matches(
    raw: &[u8],
    types: &[Vec<u8>],
    matcher: &StringMatch,
    body: &BodyContext,
) -> Result<bool, ExecutionError> {
    if types.is_empty() {
        return Ok(false);
    }
    let entity = match body.parsed(raw) {
        Ok(entity) => entity,
        Err(_) => return Ok(false),
    };
    entity_matches(entity, raw, types, matcher, body)
}

fn entity_matches(
    entity: &Entity,
    raw: &[u8],
    types: &[Vec<u8>],
    matcher: &StringMatch,
    body: &BodyContext,
) -> Result<bool, ExecutionError> {
    if types.iter().any(|spec| content_type_matches(entity, spec)) {
        match &entity.media_type {
            MediaType::MultipartMixed
            | MediaType::MultipartAlternative
            | MediaType::MultipartRelated
            | MediaType::MultipartDigest
            | MediaType::MultipartOther(_) => {
                for range in [&entity.preamble_range, &entity.epilogue_range] {
                    if let Some(range) = range
                        && let Some(bytes) = entity.source_range(raw, range.clone())
                        && body_string_matches(bytes, matcher, body)?
                    {
                        return Ok(true);
                    }
                }
            }
            MediaType::MessageRfc822 | MediaType::MessageGlobal => {
                if let Some(child) = entity.children.first()
                    && let Some(header) = child.source_range(raw, child.header_range.clone())
                    && body_string_matches(header, matcher, body)?
                {
                    return Ok(true);
                }
            }
            _ => {
                let content = leaf_content(entity, raw);
                if body_string_matches(content.as_ref(), matcher, body)? {
                    return Ok(true);
                }
            }
        }
    }
    for child in &entity.children {
        if entity_matches(child, raw, types, matcher, body)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Декодирует leaf по CTE и приводит text/* к UTF-8 с local fallback.
fn leaf_content<'a>(entity: &'a Entity, raw: &'a [u8]) -> Cow<'a, [u8]> {
    let decoded = match entity.decoded_body(raw) {
        Ok(bytes) => Cow::Owned(bytes),
        Err(_) => entity
            .source_range(raw, entity.body_range.clone())
            .map(Cow::Borrowed)
            .unwrap_or(Cow::Borrowed(&[])),
    };
    if !is_text(entity) {
        return decoded;
    }
    let charset = match entity.parameters.get("charset") {
        Some(name) => match Charset::parse(name) {
            Ok(charset) => charset,
            Err(_) => return decoded,
        },
        None => Charset::UsAscii,
    };
    match charset.decode(decoded.as_ref()) {
        Ok(text) => Cow::Owned(text.into_bytes()),
        Err(_) => decoded,
    }
}

fn is_text(entity: &Entity) -> bool {
    matches!(
        entity.media_type,
        MediaType::TextPlain | MediaType::TextHtml | MediaType::TextOther(_)
    )
}

/// Сопоставляет media type с одним RFC 5173 :content spec.
fn content_type_matches(entity: &Entity, spec: &[u8]) -> bool {
    if spec.is_empty() {
        return true;
    }
    let (kind, subtype) = entity.media_type.type_and_subtype();
    let Some(slash) = spec.iter().position(|byte| *byte == b'/') else {
        return spec.eq_ignore_ascii_case(kind.as_bytes());
    };
    let Some(type_spec) = spec.get(..slash) else {
        return false;
    };
    let Some(subtype_spec) = spec.get(slash.saturating_add(1)..) else {
        return false;
    };
    if type_spec.is_empty() || subtype_spec.is_empty() || subtype_spec.contains(&b'/') {
        return false;
    }
    type_spec.eq_ignore_ascii_case(kind.as_bytes())
        && subtype_spec.eq_ignore_ascii_case(subtype.as_bytes())
}

/// Списывает стоимость и запускает ограниченный общий glob-бюджет.
fn body_string_matches(
    content: &[u8],
    matcher: &StringMatch,
    body: &BodyContext,
) -> Result<bool, ExecutionError> {
    let key_count = matcher.keys.len().max(1);
    let work = content
        .len()
        .saturating_mul(key_count)
        .saturating_add(content.len())
        .max(1);
    body.consume_scan(work)?;
    let mut steps = body.glob_remaining.get();
    let outcome = matching::evaluate_octets_shared_glob(content, matcher, &mut steps);
    body.glob_remaining.set(steps);
    let outcome = outcome.map_err(super::map_match_error)?;
    Ok(!matches!(outcome, MatchOutcome::NoMatch))
}
