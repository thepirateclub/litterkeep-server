# Задача T5: Разборщик элементов IMAP и интерпретатор FETCH (часть 1 из 2)

Часть плана реализации веб-почты. Сначала прочитайте [README.md](README.md): в нём изложены глобальные ограничения, общий контракт, формы JSON и факты о сервере.

**Файлы:**
- Создать: `webmail/src/imap/item.rs`, `webmail/src/imap/fetch.rs`, `webmail/src/imap/parse_tests.rs`
- Изменить: `webmail/src/imap/mod.rs` (добавить `pub mod fetch;` и `pub mod item;`)

**Интерфейсы:**
- Использует: `imap::{ImapError, Untagged}` и `imap::protocol` из T4.
- Предоставляет: `item::{Item, parse_items}`; `fetch::{Address, Envelope, MessageSummary, parse_summary, body_bytes}` как в общем контракте. Внутримодульный `item::text_of(&Item) -> Result<String, ImapError>` используется совместно в последующих задачах.

Существующий `litterkeep_server::imap::tokenizer` намеренно не переиспользуется: `tokenize_internal` ограничивает строку 64 токенами (`src/imap/tokenizer.rs:80`) и отвергает атомы со старшим битом, тогда как строка FETCH с ENVELOPE и длинной BODYSTRUCTURE легко превышает этот предел. У `parse_items` нет ограничения на число токенов. Литералы не имеют байтов в текстовой строке: читатель из T4 заменяет каждый маркер `{n}` на NUL (`\0`) и дописывает продолжение строки, поэтому `parse_items` извлекает из очереди следующий литерал на каждом NUL и заворачивает его в `Item::Bytes`. `Response.untagged` хранит `Untagged::Line`, за которым в порядке следуют его записи `Untagged::Literal`.

`parse_summary` принимает плоский список атрибутов одного ответа FETCH: после того как `parse_items` возвращает `[Item::List(inner)]` для данных в скобках, вызывающий код передаёт `inner`. ENVELOPE содержит десять полей RFC 3501 (date, subject, from, sender, reply-to, to, cc, bcc, in-reply-to, message-id); каждая запись списка адресов это name, adl, mailbox, host, а граница группы с пустым host пропускается. `has_attachment` истинно, когда лист несёт диспозицию `attachment` или когда лист не является ни `text/*`, ни `multipart/*` (поэтому лист `message/rfc822` считается вложением). У текстового листа список диспозиции стоит по индексу 9 (md5 по 8), у любого другого листа по индексу 8 (md5 по 7), как это записывают `src/mime/bodystructure.rs` и `src/mime/bodystructure_extensions.rs`.

- [ ] **Шаг 1: Написать падающие тесты**

Создайте `webmail/src/imap/parse_tests.rs`:

```rust
use super::*;
use crate::imap::ImapError;
use crate::imap::Untagged;
use crate::imap::item::{Item, parse_items};
use std::collections::VecDeque;

fn items(line: &str) -> Vec<Item> {
    parse_items(line, &mut VecDeque::new()).expect("items")
}

fn summary(line: &str) -> MessageSummary {
    let parsed = items(line);
    let inner = match parsed.as_slice() {
        [Item::List(inner)] => inner.clone(),
        other => panic!("list expected: {other:?}"),
    };
    parse_summary(&inner).expect("summary")
}

#[test]
fn parse_items_handles_atoms_quoted_literals_lists_and_nil() {
    let mut literals = VecDeque::from(vec![b"lit".to_vec()]);
    let line = "(\\Seen $label) \"a \\\"b\\\"\" \"\" NIL \0 (1 (2 3))";
    let parsed = parse_items(line, &mut literals).expect("items");
    assert_eq!(
        parsed,
        vec![
            Item::List(vec![
                Item::Atom("\\Seen".to_owned()),
                Item::Atom("$label".to_owned()),
            ]),
            Item::Text("a \"b\"".to_owned()),
            Item::Text(String::new()),
            Item::Nil,
            Item::Bytes(b"lit".to_vec()),
            Item::List(vec![
                Item::Atom("1".to_owned()),
                Item::List(vec![
                    Item::Atom("2".to_owned()),
                    Item::Atom("3".to_owned()),
                ]),
            ]),
        ]
    );
    assert!(literals.is_empty());
}

#[test]
fn parse_items_reports_malformed_input() {
    assert!(matches!(
        parse_items("(UID 1", &mut VecDeque::new()),
        Err(ImapError::Protocol(_))
    ));
    assert!(matches!(
        parse_items("UID 1)", &mut VecDeque::new()),
        Err(ImapError::Protocol(_))
    ));
    assert!(matches!(
        parse_items("\"open", &mut VecDeque::new()),
        Err(ImapError::Protocol(_))
    ));
    assert!(matches!(
        parse_items("UID \0", &mut VecDeque::new()),
        Err(ImapError::Protocol(_))
    ));
}

#[test]
fn parse_items_rejects_bare_carriage_return_and_line_feed() {
    assert!(matches!(
        parse_items("UID \r1", &mut VecDeque::new()),
        Err(ImapError::Protocol(_))
    ));
    assert!(matches!(
        parse_items("UID \n1", &mut VecDeque::new()),
        Err(ImapError::Protocol(_))
    ));
}

#[test]
fn parse_summary_reads_uid_flags_envelope_and_multipart() {
    let line = concat!(
        r#"(UID 42 FLAGS (\Seen \Flagged) ENVELOPE ("Mon, 1 Jan 2026 10:00:00 +0000" "Report""#,
        r#" (("Alice" NIL "alice" "litterkeep.test")) (("Alice" NIL "alice" "litterkeep.test"))"#,
        r#" (("Alice" NIL "alice" "litterkeep.test")) (("Bob" NIL "bob" "litterkeep.test"))"#,
        r#" NIL NIL NIL "<report@litterkeep.test>")"#,
        r#" BODYSTRUCTURE (("TEXT" "PLAIN" ("CHARSET" "UTF-8") NIL NIL "7BIT" 5 1)"#,
        r#"("TEXT" "HTML" ("CHARSET" "UTF-8") NIL NIL "7BIT" 20 2) "ALTERNATIVE"))"#,
    );
    let message = summary(line);
    assert_eq!(message.uid, 42);
    assert_eq!(message.flags, vec!["\\Seen".to_owned(), "\\Flagged".to_owned()]);
    assert_eq!(message.envelope.date, "Mon, 1 Jan 2026 10:00:00 +0000");
    assert_eq!(message.envelope.subject, "Report");
    assert_eq!(
        message.envelope.from,
        vec![Address {
            name: "Alice".to_owned(),
            mailbox: "alice".to_owned(),
            host: "litterkeep.test".to_owned(),
        }]
    );
    assert_eq!(message.envelope.to[0].mailbox, "bob");
    assert!(message.envelope.cc.is_empty());
    assert!(message.envelope.bcc.is_empty());
    assert_eq!(message.envelope.in_reply_to, "");
    assert_eq!(message.envelope.message_id, "<report@litterkeep.test>");
    assert!(!message.has_attachment);
}

#[test]
fn parse_summary_detects_attachment_disposition_and_binary_leaf() {
    let by_disposition = summary(
        r#"(UID 1 FLAGS () ENVELOPE (NIL "Fwd" NIL NIL NIL NIL NIL NIL NIL NIL) BODYSTRUCTURE ("TEXT" "PLAIN" ("CHARSET" "UTF-8") NIL NIL "7BIT" 12 1 NIL ("attachment" ("FILENAME" "a.txt")) NIL))"#,
    );
    assert!(by_disposition.has_attachment);
    let by_type = summary(
        r#"(UID 2 FLAGS () ENVELOPE (NIL "Inv" NIL NIL NIL NIL NIL NIL NIL NIL) BODYSTRUCTURE (("TEXT" "PLAIN" ("CHARSET" "UTF-8") NIL NIL "7BIT" 5 1)("APPLICATION" "PDF" ("NAME" "a.pdf") NIL NIL "BASE64" 100) "MIXED"))"#,
    );
    assert!(by_type.has_attachment);
    let plain = summary(
        r#"(UID 3 FLAGS () ENVELOPE (NIL "Plain" NIL NIL NIL NIL NIL NIL NIL NIL) BODYSTRUCTURE ("TEXT" "HTML" ("CHARSET" "UTF-8") NIL NIL "7BIT" 20 2))"#,
    );
    assert!(!plain.has_attachment);
    assert_eq!(plain.envelope.subject, "Plain");
    assert_eq!(plain.envelope.date, "");
}

#[test]
fn parse_summary_counts_message_rfc822_with_multipart_body_as_attachment() {
    let line = concat!(
        r#"(UID 5 FLAGS () ENVELOPE (NIL "Fwd" NIL NIL NIL NIL NIL NIL NIL NIL) BODYSTRUCTURE "#,
        r#"("MESSAGE" "RFC822" NIL NIL NIL "7BIT" 120 NIL "#,
        r#"(("TEXT" "PLAIN" ("CHARSET" "UTF-8") NIL NIL "7BIT" 5 1)"#,
        r#"("TEXT" "HTML" ("CHARSET" "UTF-8") NIL NIL "7BIT" 20 2) "ALTERNATIVE")"#,
        r#" 10 NIL NIL NIL NIL))"#,
    );
    let message = summary(line);
    assert!(message.has_attachment);
    assert_eq!(message.uid, 5);
    assert_eq!(message.envelope.subject, "Fwd");
}

#[test]
fn parse_summary_skips_group_boundaries_in_addresses() {
    let line = concat!(
        r#"(UID 9 FLAGS (\Seen) ENVELOPE (NIL "Group""#,
        r#" ((NIL NIL "team" NIL)("Bob" NIL "bob" "litterkeep.test"))"#,
        r#" (("Carol" NIL "carol" "litterkeep.test")) NIL"#,
        r#" (("Dan" NIL "dan" "litterkeep.test")) NIL NIL NIL NIL)"#,
        " BODYSTRUCTURE NIL)",
    );
    let message = summary(line);
    assert_eq!(message.envelope.from.len(), 1);
    assert_eq!(message.envelope.from[0].mailbox, "bob");
    assert_eq!(message.envelope.to.len(), 1);
    assert_eq!(message.envelope.to[0].mailbox, "dan");
    assert!(message.envelope.cc.is_empty());
    assert!(!message.has_attachment);
}

#[test]
fn parse_summary_rejects_missing_uid_and_short_envelope() {
    let missing_uid = parse_summary(&items("FLAGS ()"));
    assert!(matches!(missing_uid, Err(ImapError::Protocol(_))));
    let short = parse_summary(&items(
        r#"UID 1 ENVELOPE (NIL "x" NIL NIL NIL NIL NIL NIL NIL)"#,
    ));
    assert!(matches!(short, Err(ImapError::Protocol(_))));
}

#[test]
fn parse_summary_reads_literal_subject() {
    let mut literals = VecDeque::from(vec![b"Hello".to_vec()]);
    let line = concat!(
        "(UID 4 FLAGS () ENVELOPE (NIL \0",
        " ((\"Bob\" NIL \"bob\" \"litterkeep.test\")) NIL NIL NIL NIL NIL NIL NIL)",
        " BODYSTRUCTURE NIL)",
    );
    let parsed = parse_items(line, &mut literals).expect("items");
    let inner = match parsed.as_slice() {
        [Item::List(inner)] => inner.clone(),
        other => panic!("list expected: {other:?}"),
    };
    let message = parse_summary(&inner).expect("summary");
    assert_eq!(message.uid, 4);
    assert_eq!(message.envelope.subject, "Hello");
    assert_eq!(message.envelope.from[0].mailbox, "bob");
    assert!(literals.is_empty());
}

#[test]
fn body_bytes_returns_first_literal() {
    let untagged = vec![
        Untagged::Line("* 1 FETCH (UID 7 BODY[] \0)".to_owned()),
        Untagged::Literal(b"Subject: x\r\n".to_vec()),
        Untagged::Line("W2 OK FETCH completed".to_owned()),
    ];
    assert_eq!(body_bytes(&untagged), Some(b"Subject: x\r\n".to_vec()));
    assert_eq!(body_bytes(&[Untagged::Line("* OK done".to_owned())]), None);
}
```

Добавьте `pub mod fetch;` и `pub mod item;` в `webmail/src/imap/mod.rs` перед `mod reader;`. Создайте `webmail/src/imap/item.rs` только с документирующим комментарием модуля:

```rust
//! Разбор элементов IMAP-ответа: атомы, строки, литералы и вложенные списки.
```

Создайте `webmail/src/imap/fetch.rs` только с подключением тестов:

```rust
//! Сводка FETCH: конверт, флаги и признак вложения из BODYSTRUCTURE.

#[cfg(test)]
#[path = "parse_tests.rs"]
mod parse_tests;
```

- [ ] **Шаг 2: Запустить тесты и убедиться, что они падают**

Запуск: `cargo test --locked -p litterkeep-webmail --lib imap::fetch`
Ожидается: ошибка компиляции, неразрешённые имена `Item`, `parse_items`, `MessageSummary`, `Address`, `parse_summary`, `body_bytes`.
