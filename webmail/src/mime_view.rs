//! Представление письма для интерфейса: заголовки, текст, html и вложения.

use litterkeep_server::mime::charset::Charset;
use litterkeep_server::mime::disposition::DispositionKind;
use litterkeep_server::mime::encoded_word;
use litterkeep_server::mime::header_block::HeaderField;
use litterkeep_server::mime::parameters::MediaType;
use litterkeep_server::mime::tree::{self, Entity};

/// Ошибка разбора письма.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ViewError {
    Parse(&'static str),
}

/// Вложение письма и его IMAP-секция.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Attachment {
    pub section: String,
    pub filename: String,
    pub media_type: String,
    pub size: Option<u64>,
}

/// Представление письма для JSON API.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MessageView {
    pub headers: Vec<(String, String)>,
    pub from: String,
    pub to: String,
    pub cc: String,
    pub subject: String,
    pub date: String,
    pub text: Option<String>,
    pub html: Option<String>,
    pub attachments: Vec<Attachment>,
}

/// Строит представление письма из сырых байтов RFC 5322.
pub fn build(raw: &[u8]) -> Result<MessageView, ViewError> {
    let root = tree::parse(raw).map_err(ViewError::Parse)?;
    let mut view = MessageView {
        headers: root
            .headers
            .iter()
            .map(|field| (field.name.clone(), header_text(&field.value)))
            .collect(),
        from: header_value(&root.headers, "from"),
        to: header_value(&root.headers, "to"),
        cc: header_value(&root.headers, "cc"),
        subject: header_value(&root.headers, "subject"),
        date: header_value(&root.headers, "date"),
        text: None,
        html: None,
        attachments: Vec::new(),
    };
    visit(&root, raw, "", &mut view);
    Ok(view)
}

/// Декодирует тело вложения по его IMAP-секции.
pub fn attachment_body(raw: &[u8], section: &str) -> Result<Option<Vec<u8>>, ViewError> {
    let root = tree::parse(raw).map_err(ViewError::Parse)?;
    let Some(entity) = find_section(&root, "", section) else {
        return Ok(None);
    };
    entity.decoded_body(raw).map(Some).map_err(ViewError::Parse)
}

/// Ищет leaf entity по номеру IMAP-секции тем же обходом, что и представление.
fn find_section<'a>(entity: &'a Entity, prefix: &str, wanted: &str) -> Option<&'a Entity> {
    if is_multipart(&entity.media_type) {
        return entity
            .children
            .iter()
            .enumerate()
            .find_map(|(index, child)| {
                find_section(child, &join_section(prefix, index + 1), wanted)
            });
    }
    let section = if prefix.is_empty() { "1" } else { prefix };
    (section == wanted).then_some(entity)
}

/// Декодирует значение заголовка, при ошибке оставляя исходный текст.
fn header_text(value: &[u8]) -> String {
    let text = String::from_utf8_lossy(value);
    encoded_word::decode_header(&text).unwrap_or_else(|_| text.into_owned())
}

/// Объединяет повторы заголовка верхнего уровня через запятую.
fn header_value(headers: &[HeaderField], name: &str) -> String {
    let values: Vec<String> = headers
        .iter()
        .filter(|field| field.name == name)
        .map(|field| header_text(&field.value))
        .collect();
    values.join(", ")
}

/// Рекурсивно обходит дерево и заполняет части представления по IMAP-секциям.
fn visit(entity: &Entity, raw: &[u8], prefix: &str, view: &mut MessageView) {
    if is_multipart(&entity.media_type) {
        for (index, child) in entity.children.iter().enumerate() {
            visit(child, raw, &join_section(prefix, index + 1), view);
        }
        return;
    }
    let section = if prefix.is_empty() {
        "1".to_owned()
    } else {
        prefix.to_owned()
    };
    if matches!(
        &entity.disposition,
        Some(disposition) if disposition.kind == DispositionKind::Attachment
    ) {
        view.attachments.push(attachment(entity, raw, &section));
        return;
    }
    match &entity.media_type {
        MediaType::TextPlain if view.text.is_none() => view.text = decode_text(entity, raw),
        MediaType::TextHtml if view.html.is_none() => view.html = decode_text(entity, raw),
        MediaType::TextPlain | MediaType::TextHtml | MediaType::TextOther(_) => {}
        _ => view.attachments.push(attachment(entity, raw, &section)),
    }
}

/// Определяет, что entity является контейнером дочерних частей.
fn is_multipart(media_type: &MediaType) -> bool {
    matches!(
        media_type,
        MediaType::MultipartMixed
            | MediaType::MultipartAlternative
            | MediaType::MultipartRelated
            | MediaType::MultipartDigest
            | MediaType::MultipartOther(_)
    )
}

/// Добавляет номер дочерней части к IMAP-секции родителя.
fn join_section(prefix: &str, index: usize) -> String {
    if prefix.is_empty() {
        index.to_string()
    } else {
        format!("{prefix}.{index}")
    }
}

/// Собирает описание вложения с именем из disposition или параметра name.
fn attachment(entity: &Entity, raw: &[u8], section: &str) -> Attachment {
    let (type_name, subtype) = entity.media_type.type_and_subtype();
    let filename = entity
        .disposition
        .as_ref()
        .and_then(|disposition| disposition.parameters.get("filename"))
        .or_else(|| entity.parameters.get("name"));
    let filename = match filename {
        Some(name) => encoded_word::decode_header(name).unwrap_or_else(|_| name.clone()),
        None => "attachment".to_owned(),
    };
    Attachment {
        section: section.to_owned(),
        filename,
        media_type: format!(
            "{}/{}",
            type_name.to_ascii_lowercase(),
            subtype.to_ascii_lowercase()
        ),
        size: entity
            .decoded_body(raw)
            .ok()
            .map(|bytes| bytes.len() as u64),
    }
}

/// Декодирует текстовую часть по transfer encoding и объявленному charset.
fn decode_text(entity: &Entity, raw: &[u8]) -> Option<String> {
    let bytes = entity.decoded_body(raw).ok()?;
    let charset = match entity.parameters.get("charset") {
        Some(name) => Charset::parse(name).ok(),
        None => Some(Charset::Utf8),
    };
    match charset {
        Some(charset) if charset.is_suitable_for_text_mime() => charset.decode(&bytes).ok(),
        Some(_) => None,
        None => String::from_utf8(bytes).ok(),
    }
}

#[cfg(test)]
#[path = "mime_view_tests.rs"]
mod mime_view_tests;
