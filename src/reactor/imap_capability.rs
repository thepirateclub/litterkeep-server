//! Формирование CAPABILITY только из реально исполняемых IMAP возможностей.

use super::*;

#[cfg(test)]
#[path = "imap_capability_tests.rs"]
mod tests;

/// RFC 5258, RFC 5819 и RFC 7888 extensions объявляются вместе с wire-путями.
const LIST_CAPABILITIES: &str = "LIST-EXTENDED LIST-STATUS LITERAL+ MULTIAPPEND";

pub(super) fn write(session: &mut Session, tag: &str) -> io::Result<()> {
    let line = capability_line(session);
    session.push(line.as_bytes())?;
    session.push(format!("{tag} OK CAPABILITY completed\r\n").as_bytes())
}

/// Собирает CAPABILITY line по профилю сессии и состоянию TLS.
fn capability_line(session: &Session) -> String {
    let profile = match session.imap_utf8_only {
        true => imap::profile::Profile::Utf8Only,
        false => imap::profile::Profile::Standard,
    };
    let rev2 = match profile.advertises_rev2() {
        true => " IMAP4rev2",
        false => "",
    };
    let mut line = format!(
        "* CAPABILITY IMAP4rev1{rev2} IDLE UIDPLUS SPECIAL-USE QUOTA METADATA {LIST_CAPABILITIES} BINARY ID MOVE NAMESPACE UNSELECT ENABLE ESEARCH SEARCHRES PARTIAL {} APPENDLIMIT={}",
        profile.utf8_capability(),
        crate::limits::max_message_size()
    );
    match (session.tls.is_some(), session.can_starttls()) {
        (true, _) => line.push_str(" AUTH=PLAIN SASL-IR"),
        (false, true) => line.push_str(" STARTTLS LOGINDISABLED"),
        (false, false) => line.push_str(" LOGINDISABLED"),
    }
    line.push_str("\r\n");
    line
}
