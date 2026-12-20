//! Формирование CAPABILITY только из реально исполняемых IMAP возможностей.

use super::*;

#[cfg(test)]
#[path = "imap_capability_tests.rs"]
mod tests;

/// RFC 5258, RFC 5819 и RFC 7888 extensions объявляются вместе с wire-путями.
const LIST_CAPABILITIES: &str = "LIST-EXTENDED LIST-STATUS LITERAL+ MULTIAPPEND";

pub(super) fn write(session: &mut Session, tag: &str) -> io::Result<()> {
    match (session.tls.is_some(), session.can_starttls()) {
        (true, _) => session
            .push(
                format!(
                    "* CAPABILITY IMAP4rev1 IDLE UIDPLUS SPECIAL-USE QUOTA METADATA {LIST_CAPABILITIES} BINARY ID MOVE NAMESPACE UNSELECT ENABLE ESEARCH SEARCHRES PARTIAL UTF8=ACCEPT APPENDLIMIT={} AUTH=PLAIN SASL-IR\r\n",
                    crate::limits::max_message_size()
                )
                .as_bytes(),
            )?,
        (false, true) => session.push(
            format!(
                "* CAPABILITY IMAP4rev1 IDLE UIDPLUS SPECIAL-USE QUOTA METADATA {LIST_CAPABILITIES} BINARY ID MOVE NAMESPACE UNSELECT ENABLE ESEARCH SEARCHRES PARTIAL UTF8=ACCEPT APPENDLIMIT={} STARTTLS LOGINDISABLED\r\n",
                crate::limits::max_message_size()
            )
            .as_bytes(),
        )?,
        (false, false) => session.push(
            format!(
                "* CAPABILITY IMAP4rev1 IDLE UIDPLUS SPECIAL-USE QUOTA METADATA {LIST_CAPABILITIES} BINARY ID MOVE NAMESPACE UNSELECT ENABLE ESEARCH SEARCHRES PARTIAL UTF8=ACCEPT APPENDLIMIT={} LOGINDISABLED\r\n",
                crate::limits::max_message_size()
            )
            .as_bytes(),
        )?,
    }
    session.push(format!("{tag} OK CAPABILITY completed\r\n").as_bytes())
}
