# Task T5: IMAP item parser and FETCH interpreter (part 1 of 2)

Part of the webmail implementation plan. Read [README.md](README.md) first: it holds the global constraints, the shared contract, the JSON shapes and the server facts.

**Files:**
- Create: `webmail/src/imap/item.rs`, `webmail/src/imap/fetch.rs`, `webmail/src/imap/parse_tests.rs`
- Modify: `webmail/src/imap/mod.rs` (add `pub mod fetch;` and `pub mod item;`)

**Interfaces:**
- Consumes: `imap::{ImapError, Untagged}` and `imap::protocol` from T4.
- Produces: `item::{Item, parse_items}`; `fetch::{Address, Envelope, MessageSummary, parse_summary, body_bytes}` as in the shared contract. Module-internal `item::text_of(&Item) -> Result<String, ImapError>` is shared by later tasks.

The existing `litterkeep_server::imap::tokenizer` is deliberately not reused: `tokenize_internal` caps a line at 64 tokens (`src/imap/tokenizer.rs:80`) and rejects high-bit atoms, while a FETCH line with ENVELOPE and a long BODYSTRUCTURE easily exceeds that cap. `parse_items` has no token limit. Literals have no bytes in the text line: the T4 reader replaces each `{n}` marker with NUL (`\0`) and appends the continuation text, so `parse_items` pops the next literal from the queue at every NUL and wraps it as `Item::Bytes`. `Response.untagged` holds `Untagged::Line` followed by its `Untagged::Literal` entries in order.

`parse_summary` takes the flat attribute list of one FETCH response: after `parse_items` returns `[Item::List(inner)]` for the parenthesized data, the caller passes `inner`. ENVELOPE has the ten RFC 3501 fields (date, subject, from, sender, reply-to, to, cc, bcc, in-reply-to, message-id); each address list entry is name, adl, mailbox, host, and a group boundary with an empty host is skipped. `has_attachment` is true when a leaf carries disposition `attachment` or when a leaf is neither `text/*` nor `multipart/*` (so a `message/rfc822` leaf counts as an attachment). On a text leaf the disposition list sits at index 9 (md5 at 8), on any other leaf at index 8 (md5 at 7), as `src/mime/bodystructure.rs` and `src/mime/bodystructure_extensions.rs` write it.

- [ ] **Step 1: Write the failing tests**

Create `webmail/src/imap/parse_tests.rs`:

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

Add `pub mod fetch;` and `pub mod item;` to `webmail/src/imap/mod.rs` before `mod reader;`. Create `webmail/src/imap/item.rs` with the module doc comment only:

```rust
//! Разбор элементов IMAP-ответа: атомы, строки, литералы и вложенные списки.
```

Create `webmail/src/imap/fetch.rs` with the test wiring only:

```rust
//! Сводка FETCH: конверт, флаги и признак вложения из BODYSTRUCTURE.

#[cfg(test)]
#[path = "parse_tests.rs"]
mod parse_tests;
```

- [ ] **Step 2: Run the tests to verify they fail**

Run: `cargo test --locked -p litterkeep-webmail --lib imap::fetch`
Expected: FAIL to compile, unresolved names `Item`, `parse_items`, `MessageSummary`, `Address`, `parse_summary`, `body_bytes`.
