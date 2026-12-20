//! Обработка RFC 5161 ENABLE и возможностей текущего IMAP-соединения.

use super::*;

#[cfg(test)]
#[path = "imap_enable_tests.rs"]
mod tests;

/// Отвечает только в authenticated state; неподдерживаемые возможности игнорируются.
pub(super) fn execute(
    session: &mut Session,
    tag: &str,
    requested: Vec<imap::enable::Capability>,
) -> io::Result<()> {
    if session.authenticated_account.is_none() {
        return session.push(format!("{tag} NO authenticate first\r\n").as_bytes());
    }
    let mut enabled: Vec<&'static str> = Vec::new();
    for capability in requested {
        match capability {
            imap::enable::Capability::Imap4rev2 if !session.imap_utf8_only => {
                session.imap_rev2 = true;
                session.imap_string_mode = imap::tokenizer::StringMode::Utf8Accept;
                push_enabled(&mut enabled, "IMAP4rev2");
            }
            imap::enable::Capability::Utf8Accept => {
                session.imap_string_mode = imap::tokenizer::StringMode::Utf8Accept;
                push_enabled(&mut enabled, "UTF8=ACCEPT");
            }
            _ => {}
        }
    }
    let response = match enabled.is_empty() {
        true => "* ENABLED\r\n".to_owned(),
        false => format!("* ENABLED {}\r\n", enabled.join(" ")),
    };
    session.push(response.as_bytes())?;
    session.push(format!("{tag} OK ENABLE completed\r\n").as_bytes())
}

fn push_enabled(enabled: &mut Vec<&'static str>, capability: &'static str) {
    if !enabled.contains(&capability) {
        enabled.push(capability);
    }
}
