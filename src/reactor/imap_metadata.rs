//! RFC 5464 METADATA: durable entries одного mailbox через владельца Store.

use super::*;

#[cfg(test)]
#[path = "imap_metadata_tests.rs"]
mod tests;

#[allow(clippy::too_many_arguments)]
pub(super) fn queue_get(
    session: &mut Session,
    tag: String,
    mailbox: String,
    entries: Vec<String>,
    slot: usize,
    generation: u64,
    worker: &mut WakingStorageWorker,
    owners: &mut HashMap<u64, (usize, u64, Pending)>,
    request_id: &mut u64,
) -> io::Result<()> {
    let Some(account) = session.authenticated_account.clone() else {
        return session.push(format!("{tag} NO authenticate first\r\n").as_bytes());
    };
    let id = *request_id;
    *request_id = request_id.wrapping_add(1).max(1);
    protocol::submit(
        session,
        Request::GetMetadata {
            request_id: id,
            account,
            mailbox: mailbox.clone(),
            entries,
        },
        Pending::GetMetadata { tag, mailbox },
        slot,
        generation,
        worker,
        owners,
    );
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn queue_set(
    session: &mut Session,
    tag: String,
    mailbox: String,
    changes: Vec<(String, Option<Vec<u8>>)>,
    slot: usize,
    generation: u64,
    worker: &mut WakingStorageWorker,
    owners: &mut HashMap<u64, (usize, u64, Pending)>,
    request_id: &mut u64,
) -> io::Result<()> {
    let Some(account) = session.authenticated_account.clone() else {
        return session.push(format!("{tag} NO authenticate first\r\n").as_bytes());
    };
    let id = *request_id;
    *request_id = request_id.wrapping_add(1).max(1);
    protocol::submit(
        session,
        Request::SetMetadata {
            request_id: id,
            account,
            mailbox,
            changes,
        },
        Pending::SetMetadata { tag },
        slot,
        generation,
        worker,
        owners,
    );
    Ok(())
}

pub(super) fn completed(
    session: &mut Session,
    tag: String,
    mailbox: String,
    result: io::Result<Vec<(String, Vec<u8>)>>,
) -> io::Result<()> {
    let values = match result {
        Ok(values) => values,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return session
                .push(format!("{tag} NO [NONEXISTENT] mailbox does not exist\r\n").as_bytes());
        }
        Err(_) => return session.push(format!("{tag} NO GETMETADATA failed\r\n").as_bytes()),
    };
    let quoted = imap_folders::quote(&mailbox, session.imap_string_mode);
    if values.is_empty() {
        return session.push(
            format!("* METADATA {quoted} LIST ()\r\n{tag} OK GETMETADATA completed\r\n").as_bytes(),
        );
    }
    let mut line = format!("* METADATA {quoted} (").into_bytes();
    for (index, (entry, value)) in values.iter().enumerate() {
        if index > 0 {
            line.push(b' ');
        }
        line.extend_from_slice(&wire_value(entry.as_bytes()));
        line.push(b' ');
        line.extend_from_slice(&wire_value(value));
    }
    line.extend_from_slice(b")\r\n");
    line.extend_from_slice(format!("{tag} OK GETMETADATA completed\r\n").as_bytes());
    session.push(&line)
}

pub(super) fn set_completed(
    session: &mut Session,
    tag: String,
    result: io::Result<()>,
) -> io::Result<()> {
    match result {
        Ok(()) => session.push(format!("{tag} OK SETMETADATA completed\r\n").as_bytes()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            session.push(format!("{tag} NO [NONEXISTENT] mailbox does not exist\r\n").as_bytes())
        }
        Err(error) if error.kind() == io::ErrorKind::StorageFull => {
            session.push(format!("{tag} NO [METADATA TOOMANY] entry limit reached\r\n").as_bytes())
        }
        Err(error) if error.kind() == io::ErrorKind::InvalidInput => session.push(
            format!("{tag} NO [METADATA TOOBIG] metadata value is not accepted\r\n").as_bytes(),
        ),
        Err(_) => session.push(format!("{tag} NO SETMETADATA failed\r\n").as_bytes()),
    }
}

/// Печатает значение как quoted-string либо как literal для непечатаемых октетов.
fn wire_value(value: &[u8]) -> Vec<u8> {
    let printable = std::str::from_utf8(value).is_ok()
        && value.iter().all(|byte| *byte >= 0x20 && *byte != 0x7f);
    if printable {
        let mut out = Vec::with_capacity(value.len() + 2);
        out.push(b'"');
        for byte in value {
            if matches!(byte, b'"' | b'\\') {
                out.push(b'\\');
            }
            out.push(*byte);
        }
        out.push(b'"');
        out
    } else {
        let mut out = format!("{{{}}}\r\n", value.len()).into_bytes();
        out.extend_from_slice(value);
        out
    }
}
