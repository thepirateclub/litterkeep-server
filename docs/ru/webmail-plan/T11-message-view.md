# Задача T11: Представление письма

Часть плана реализации веб-почты. Сначала прочитайте [README.md](README.md): в нём изложены глобальные ограничения, общий контракт, формы JSON и факты о сервере.

**Файлы:**
- Создать: `webmail/src/mime_view.rs`, `webmail/src/mime_view_tests.rs`
- Изменить: `webmail/src/lib.rs`
**Интерфейсы:**
- Использует: `litterkeep_server::mime::{tree, header_block, parameters, disposition, charset, encoded_word}` (существующие публичные модули корневого пакета).
- Предоставляет: `mime_view::{ViewError, Attachment, MessageView, build}` как в общем контракте.

`build` обходит дерево `Entity` из `mime::tree::parse`. Заголовки верхнего уровня выдаются с декодированными значениями; `from`, `to`, `cc`, `subject` и `date` объединяют повторяющиеся поля верхнего уровня. `text` и `html` берут первый лист `text/plain` и `text/html`, декодированный по его transfer encoding и объявленной кодировке (отсутствующая кодировка означает UTF-8, неизвестное имя откатывается к UTF-8). Листья с `Content-Disposition: attachment` или с типом не из `text/*` становятся вложениями; HTML здесь не санитизируется, потому что фронтенд рендерит его в песочнице iframe. `section` - это номер части IMAP: одночастное сообщение имеет `1`, дети multipart нумеруются с `1` (`1`, `2`, `2.1`).
- [ ] **Шаг 1: Написать падающие тесты**
Создайте `webmail/src/mime_view_tests.rs`:
```
use super::*;
fn view(raw: &[u8]) -> MessageView { build(raw).expect("view") }
#[test]
fn plain_text_message_is_decoded_from_quoted_printable() {
    let raw = b"From: Alice <alice@litterkeep.test>\r\nTo: Bob <bob@litterkeep.test>\r\nSubject: =?UTF-8?B?0J/RgNC40LLQtdGC?=\r\nDate: Sun, 20 Dec 2026 10:00:00 +0000\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n=D0=9F=D1=80=D0=B8=D0=B2=D0=B5=D1=82, Bob!";
    let view = view(raw);
    assert_eq!(view.from, "Alice <alice@litterkeep.test>");
    assert_eq!(view.to, "Bob <bob@litterkeep.test>");
    assert_eq!(view.cc, "");
    assert_eq!(view.subject, "Привет");
    assert_eq!(view.date, "Sun, 20 Dec 2026 10:00:00 +0000");
    assert_eq!(view.text.as_deref(), Some("Привет, Bob!"));
    assert_eq!(view.html, None);
    assert!(view.attachments.is_empty());
    assert!(view.headers.contains(&("subject".to_owned(), "Привет".to_owned())));
}
#[test]
fn multipart_alternative_keeps_text_and_html() {
    let raw = concat!(
        "Subject: Alt\r\nMIME-Version: 1.0\r\nContent-Type: multipart/alternative; boundary=\"b\"\r\n\r\n",
        "--b\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nplain body\r\n",
        "--b\r\nContent-Type: text/html; charset=utf-8\r\nContent-Transfer-Encoding: quoted-printable\r\n\r\n<p>=D1=82=D0=B5=D0=BB=D0=BE</p>\r\n--b--\r\n",
    ).as_bytes();
    let view = view(raw);
    assert_eq!(view.text.as_deref(), Some("plain body"));
    assert_eq!(view.html.as_deref(), Some("<p>тело</p>"));
    assert!(view.attachments.is_empty());
}
#[test]
fn attachments_use_imap_sections_and_decoded_names() {
    let raw = concat!(
        "Subject: Files\r\nMIME-Version: 1.0\r\nContent-Type: multipart/mixed; boundary=\"m\"\r\n\r\n",
        "--m\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nsee attached\r\n",
        "--m\r\nContent-Type: application/pdf\r\nContent-Transfer-Encoding: base64\r\nContent-Disposition: attachment; filename*=UTF-8''%D0%BE%D1%82%D1%87%D1%91%D1%82.pdf\r\n\r\nJVBERi0xLjQK\r\n",
        "--m\r\nContent-Type: text/plain; charset=utf-8\r\nContent-Disposition: attachment; filename=\"notes.txt\"\r\n\r\nnotes\r\n--m--\r\n",
    ).as_bytes();
    let view = view(raw);
    assert_eq!(view.text.as_deref(), Some("see attached"));
    let expected = vec![
        Attachment { section: "2".to_owned(), filename: "отчёт.pdf".to_owned(), media_type: "application/pdf".to_owned(), size: Some(9) },
        Attachment { section: "3".to_owned(), filename: "notes.txt".to_owned(), media_type: "text/plain".to_owned(), size: Some(5) },
    ];
    assert_eq!(view.attachments, expected);
}
#[test]
fn malformed_message_is_a_parse_error() {
    assert!(matches!(build(b"no header separator"), Err(ViewError::Parse(_))));
}
```
- [ ] **Шаг 2: Запустить тесты и убедиться, что они падают**
Добавьте `pub mod mime_view;` в `webmail/src/lib.rs` и создайте `webmail/src/mime_view.rs` только с объявлением тестового модуля:
```
#[cfg(test)]
#[path = "mime_view_tests.rs"]
mod mime_view_tests;
```
Запуск: `cargo test --locked -p litterkeep-webmail --lib mime_view` - Ожидается: FAIL, неразрешённые имена `build`, `MessageView`, `Attachment`, `ViewError`.
- [ ] **Шаг 3: Написать реализацию**
Замените `webmail/src/mime_view.rs`:
```
//! Представление письма для интерфейса: заголовки, текст, html и вложения.
use litterkeep_server::mime::charset::Charset;
use litterkeep_server::mime::disposition::DispositionKind;
use litterkeep_server::mime::encoded_word;
use litterkeep_server::mime::header_block::HeaderField;
use litterkeep_server::mime::parameters::MediaType;
use litterkeep_server::mime::tree::{self, Entity};
/// Ошибка разбора письма.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ViewError { Parse(&'static str) }
/// Вложение письма и его IMAP-секция.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Attachment { pub section: String, pub filename: String, pub media_type: String, pub size: Option<u64> }
/// Представление письма для JSON API.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct MessageView {
    pub headers: Vec<(String, String)>,
    pub from: String, pub to: String, pub cc: String, pub subject: String, pub date: String,
    pub text: Option<String>, pub html: Option<String>, pub attachments: Vec<Attachment>,
}
/// Строит представление письма из сырых байтов RFC 5322.
pub fn build(raw: &[u8]) -> Result<MessageView, ViewError> {
    let root = tree::parse(raw).map_err(ViewError::Parse)?;
    let mut view = MessageView {
        headers: root.headers.iter().map(|field| (field.name.clone(), header_text(&field.value))).collect(),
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
fn header_text(value: &[u8]) -> String {
    let text = String::from_utf8_lossy(value);
    encoded_word::decode_header(&text).unwrap_or_else(|_| text.into_owned())
}
fn header_value(headers: &[HeaderField], name: &str) -> String {
    let values: Vec<String> = headers.iter().filter(|field| field.name == name).map(|field| header_text(&field.value)).collect();
    values.join(", ")
}
fn visit(entity: &Entity, raw: &[u8], prefix: &str, view: &mut MessageView) {
    if is_multipart(&entity.media_type) {
        for (index, child) in entity.children.iter().enumerate() {
            visit(child, raw, &join_section(prefix, index + 1), view);
        }
        return;
    }
    let section = match prefix.is_empty() { true => "1".to_owned(), false => prefix.to_owned() };
    if matches!(&entity.disposition, Some(disposition) if disposition.kind == DispositionKind::Attachment) {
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
fn is_multipart(media_type: &MediaType) -> bool {
    matches!(media_type, MediaType::MultipartMixed | MediaType::MultipartAlternative | MediaType::MultipartRelated | MediaType::MultipartDigest | MediaType::MultipartOther(_))
}
fn join_section(prefix: &str, index: usize) -> String {
    match prefix.is_empty() { true => index.to_string(), false => format!("{prefix}.{index}") }
}
fn attachment(entity: &Entity, raw: &[u8], section: &str) -> Attachment {
    let (type_name, subtype) = entity.media_type.type_and_subtype();
    let filename = entity.disposition.as_ref().and_then(|disposition| disposition.parameters.get("filename")).or_else(|| entity.parameters.get("name"));
    let filename = match filename {
        Some(name) => encoded_word::decode_header(name).unwrap_or_else(|_| name.clone()),
        None => "attachment".to_owned(),
    };
    Attachment {
        section: section.to_owned(),
        filename,
        media_type: format!("{}/{}", type_name.to_ascii_lowercase(), subtype.to_ascii_lowercase()),
        size: entity.decoded_body(raw).ok().map(|bytes| bytes.len() as u64),
    }
}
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
```
- [ ] **Шаг 4: Запустить тесты и проверки**
Запуск: `cargo test --locked -p litterkeep-webmail --lib mime_view` - Ожидается: PASS, 4 теста.
Запуск: `cargo fmt --all`, `cargo fmt --all -- --check`, `cargo clippy --locked -p litterkeep-webmail --all-targets -- -D warnings`, `cargo test --locked -p litterkeep-webmail --lib` - Ожидается: PASS, прежний итог плюс 4 теста этого модуля.
- [ ] **Шаг 5: Коммит**
```powershell
git add webmail/src/lib.rs webmail/src/mime_view.rs webmail/src/mime_view_tests.rs
git commit -m "feat: add webmail message view"
```
