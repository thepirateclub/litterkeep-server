# Задача T8: Команды записи IMAP

Часть плана реализации веб-почты. Сначала прочитайте [README.md](README.md): в нём изложены глобальные ограничения, общий контракт, формы JSON и факты о сервере.

**Файлы:**
- Создать: `webmail/src/imap/write_tests.rs`
- Изменить: `webmail/src/imap/message.rs` (импорты, модуль `write_tests`, `store_flags`, `move_message`, `append`, `expunge` и помощники)

**Интерфейсы:**
- Использует: приватные помощники `Client` из `imap/mod.rs` из T4 (`begin`, `finish`, `read_event`, `write_raw`, `collect_untagged`, `protocol`, `quote`), `reader::Event` и `Status`, `parse_summary` и `body_bytes` из T5; методы `Client` из T7.
- Предоставляет: `impl Client { store_flags, move_message, append, expunge }` как в общем контракте.

Токены флагов (`\Seen`, `$label`) проверяются на соответствие ASCII-алфавитно-цифровым символам и `\`, `$`, `_`, `-` до выхода в сеть: флаг отправляется как есть внутри списка в скобках, поэтому пробел или скобка в флаге сломали бы грамматику команды. `store_flags` отправляет один `UID STORE ... +FLAGS.SILENT (...)` на каждый непустой список и один `-FLAGS.SILENT` для снятия флагов; пустые списки ничего не отправляют. `append` использует синхронизирующий литерал `{n}`: он записывает команду, ждёт продолжения `+`, затем записывает байты письма и CRLF и читает завершение с тегом; теговое `NO`/`BAD` до продолжения возвращается как `ImapError::Rejected`, и байты письма не отправляются. UID берётся из `[APPENDUID <uidvalidity> <uid>]` в теговом тексте. `expunge` отправляет простой `EXPUNGE` для выбранного ящика.

- [ ] **Шаг 1: Написать падающие тесты**

Создайте `webmail/src/imap/write_tests.rs`:

```rust
use super::*;
use crate::imap::peer_support::client_with;
use crate::imap::{ImapError, Status};

fn text(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).expect("utf8")
}

#[test]
fn store_flags_sends_add_and_remove_silently() {
    let script = concat!(
        "W2 OK STORE completed\r\n",
        "W3 OK STORE completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    client
        .store_flags(7, &["\\Seen".to_owned()], &["\\Flagged".to_owned()])
        .expect("store");
    client.store_flags(7, &[], &[]).expect("no-op");
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!(
            "W1 CAPABILITY\r\n",
            "W2 UID STORE 7 +FLAGS.SILENT (\\Seen)\r\n",
            "W3 UID STORE 7 -FLAGS.SILENT (\\Flagged)\r\n",
        )
    );
}

#[test]
fn store_flags_rejects_malformed_flag_names() {
    let (mut client, handle) = client_with("");
    let error = client
        .store_flags(7, &["\\Seen \\Deleted".to_owned()], &[])
        .expect_err("flag");
    assert!(matches!(error, ImapError::Protocol(_)));
    drop(client);
    assert_eq!(text(handle.join().expect("thread")), "W1 CAPABILITY\r\n");
}

#[test]
fn move_message_sends_uid_move() {
    let script = "W2 OK [COPYUID 1 7 3] MOVE completed\r\n";
    let (mut client, handle) = client_with(script);
    client.move_message(7, "Archive/2026").expect("move");
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!(
            "W1 CAPABILITY\r\n",
            "W2 UID MOVE 7 \"Archive/2026\"\r\n",
        )
    );
}

#[test]
fn append_waits_for_continuation_and_returns_uid() {
    let script = concat!(
        "+ Ready for literal data\r\n",
        "W2 OK [APPENDUID 1 5] APPEND completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let uid = client
        .append("Sent", &["\\Seen".to_owned()], b"Subject: x\r\n\r\nbody\r\n")
        .expect("append");
    assert_eq!(uid, 5);
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!(
            "W1 CAPABILITY\r\n",
            "W2 APPEND \"Sent\" (\\Seen) {20}\r\n",
            "Subject: x\r\n\r\nbody\r\n",
            "\r\n",
        )
    );
}

#[test]
fn append_without_flags_omits_flag_list() {
    let script = concat!(
        "+ go\r\n",
        "W2 OK [APPENDUID 1 9] APPEND completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let uid = client.append("Drafts", &[], b"x").expect("append");
    assert_eq!(uid, 9);
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!(
            "W1 CAPABILITY\r\n",
            "W2 APPEND \"Drafts\" {1}\r\n",
            "x\r\n",
        )
    );
}

#[test]
fn append_reports_rejection_before_continuation() {
    let script = "W2 NO [TRYCREATE] mailbox does not exist\r\n";
    let (mut client, handle) = client_with(script);
    let error = client.append("Missing", &[], b"x").expect_err("rejected");
    assert!(matches!(
        error,
        ImapError::Rejected { status: Status::No, ref text }
            if text == "[TRYCREATE] mailbox does not exist"
    ));
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!(
            "W1 CAPABILITY\r\n",
            "W2 APPEND \"Missing\" {1}\r\n",
        )
    );
}

#[test]
fn append_requires_appenduid_response() {
    let script = concat!(
        "+ go\r\n",
        "W2 OK APPEND completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    let error = client.append("Drafts", &[], b"x").expect_err("no uid");
    assert!(matches!(error, ImapError::Protocol(_)));
    drop(client);
    handle.join().expect("thread");
}

#[test]
fn expunge_sends_command_and_ignores_expunge_lines() {
    let script = concat!(
        "* 1 EXPUNGE\r\n",
        "W2 OK EXPUNGE completed\r\n",
    );
    let (mut client, handle) = client_with(script);
    client.expunge().expect("expunge");
    drop(client);
    assert_eq!(
        text(handle.join().expect("thread")),
        concat!(
            "W1 CAPABILITY\r\n",
            "W2 EXPUNGE\r\n",
        )
    );
}
```

Добавьте объявление модуля `write_tests` в `webmail/src/imap/message.rs` после объявления `read_tests`:

```rust
#[cfg(test)]
#[path = "write_tests.rs"]
mod write_tests;
```

- [ ] **Шаг 2: Запустить тесты и убедиться, что они падают**

Запуск: `cargo test --locked -p litterkeep-webmail --lib imap::message`
Ожидается: ошибка компиляции, отсутствующие методы `store_flags`, `move_message`, `append`, `expunge` у `Client`.

- [ ] **Шаг 3: Написать реализацию**

В `webmail/src/imap/message.rs` замените блок импортов на:

```rust
use super::fetch::{MessageSummary, body_bytes, parse_summary};
use super::item::{Item, parse_items, text_of};
use super::reader::Event;
use super::{Client, ImapError, Status, collect_untagged, protocol, quote, response_lines};
```

Допишите в конец `webmail/src/imap/message.rs` после закрывающей скобки существующего блока `impl Client`:

```rust
impl Client {
    /// Добавляет и снимает флаги письма без ответных данных STORE.
    pub fn store_flags(
        &mut self,
        uid: u32,
        add: &[String],
        remove: &[String],
    ) -> Result<(), ImapError> {
        validate_flags(add)?;
        validate_flags(remove)?;
        for (operation, flags) in [("+FLAGS.SILENT", add), ("-FLAGS.SILENT", remove)] {
            if flags.is_empty() {
                continue;
            }
            self.execute(&format!(
                "UID STORE {uid} {operation} ({})",
                flags.join(" ")
            ))?;
        }
        Ok(())
    }

    /// Переносит письмо в другой ящик командой UID MOVE.
    pub fn move_message(&mut self, uid: u32, destination: &str) -> Result<(), ImapError> {
        self.execute(&format!("UID MOVE {uid} {}", quote(destination)?))?;
        Ok(())
    }

    /// Добавляет письмо в ящик синхронизирующим литералом и возвращает UID.
    pub fn append(
        &mut self,
        mailbox: &str,
        flags: &[String],
        message: &[u8],
    ) -> Result<u32, ImapError> {
        validate_flags(flags)?;
        let flag_list = match flags.is_empty() {
            true => String::new(),
            false => format!(" ({})", flags.join(" ")),
        };
        let command = format!(
            "APPEND {}{flag_list} {{{}}}",
            quote(mailbox)?,
            message.len()
        );
        let tag = self.begin(&command)?;
        let mut untagged = Vec::new();
        loop {
            match self.read_event()? {
                Event::Continuation(_) => break,
                Event::Untagged { line, literals } => {
                    collect_untagged(&mut untagged, line, literals);
                }
                Event::Tagged { status, text, .. } => {
                    return Err(match status {
                        Status::Ok => protocol("APPEND ended before continuation"),
                        Status::No | Status::Bad => ImapError::Rejected { status, text },
                    });
                }
            }
        }
        self.write_raw(message)?;
        self.write_raw(b"\r\n")?;
        let response = self.finish(&tag, untagged)?;
        appenduid(&response.text).ok_or_else(|| protocol("APPENDUID response is missing"))
    }

    /// Удаляет письма с флагом \Deleted в выбранном ящике.
    pub fn expunge(&mut self) -> Result<(), ImapError> {
        self.execute("EXPUNGE")?;
        Ok(())
    }
}

fn validate_flags(flags: &[String]) -> Result<(), ImapError> {
    for flag in flags {
        let valid = !flag.is_empty()
            && flag.chars().all(|character| {
                character.is_ascii_alphanumeric() || matches!(character, '\\' | '$' | '_' | '-')
            });
        if !valid {
            return Err(protocol(format!("invalid IMAP flag: {flag}")));
        }
    }
    Ok(())
}

fn appenduid(text: &str) -> Option<u32> {
    let marker = "[APPENDUID ";
    let start = text.find(marker)? + marker.len();
    let rest = text.get(start..)?;
    let end = rest.find(']')?;
    let mut parts = rest.get(..end)?.split_whitespace();
    let _validity = parts.next()?;
    parts.next()?.parse().ok()
}
```

- [ ] **Шаг 4: Запустить тесты и проверки**

Запуск: `cargo test --locked -p litterkeep-webmail --lib` - Ожидается: PASS, 50 тестов (8 новых).
Запуск: `cargo fmt --all`, `cargo fmt --all -- --check`, `cargo clippy --locked -p litterkeep-webmail --all-targets -- -D warnings`.

- [ ] **Шаг 5: Коммит**

```powershell
git add webmail
git commit -m "feat: add webmail imap write commands"
```
