//! RFC 9208 QUOTA: отчёт владельца Store без блокировки реактора.

use super::*;

#[cfg(test)]
#[path = "imap_quota_tests.rs"]
mod tests;

#[allow(clippy::too_many_arguments)]
pub(super) fn queue(
    session: &mut Session,
    tag: String,
    mailbox: Option<String>,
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
        Request::Quota {
            request_id: id,
            account,
            mailbox: mailbox.clone(),
        },
        Pending::Quota { tag, mailbox },
        slot,
        generation,
        worker,
        owners,
    );
    Ok(())
}

/// SETQUOTA разбирается, но персональной квотой управляет только администратор.
pub(super) fn refused(session: &mut Session, tag: &str) -> io::Result<()> {
    match session.authenticated_account.is_some() {
        true => session.push(format!("{tag} NO SETQUOTA is not permitted\r\n").as_bytes()),
        false => session.push(format!("{tag} NO authenticate first\r\n").as_bytes()),
    }
}

pub(super) fn completed(
    session: &mut Session,
    tag: String,
    mailbox: Option<String>,
    result: io::Result<Option<crate::storage_worker::QuotaReport>>,
) -> io::Result<()> {
    let report = match result {
        Ok(Some(report)) => report,
        Ok(None) => return without_quota(session, tag, mailbox),
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return session
                .push(format!("{tag} NO [NONEXISTENT] mailbox does not exist\r\n").as_bytes());
        }
        Err(_) => return session.push(format!("{tag} NO QUOTA failed\r\n").as_bytes()),
    };
    // RFC 9208: STORAGE измеряется в единицах 1024 октетов.
    let usage = report.usage_bytes.div_ceil(1024);
    let limit = report.limit_bytes.div_ceil(1024);
    let quota = format!("* QUOTA \"\" (STORAGE {usage} {limit})\r\n");
    match mailbox {
        Some(name) => {
            let quoted = imap_folders::quote(&name, session.imap_string_mode);
            session.push(
                format!("* QUOTAROOT {quoted} \"\"\r\n{quota}{tag} OK GETQUOTAROOT completed\r\n")
                    .as_bytes(),
            )
        }
        None => session.push(format!("{quota}{tag} OK GETQUOTA completed\r\n").as_bytes()),
    }
}

/// Квота не настроена: mailbox не имеет quota root, а GETQUOTA отвечает отказом.
fn without_quota(session: &mut Session, tag: String, mailbox: Option<String>) -> io::Result<()> {
    match mailbox {
        Some(name) => {
            let quoted = imap_folders::quote(&name, session.imap_string_mode);
            session.push(
                format!("* QUOTAROOT {quoted}\r\n{tag} OK GETQUOTAROOT completed\r\n").as_bytes(),
            )
        }
        None => {
            session.push(format!("{tag} NO [NONEXISTENT] quota root does not exist\r\n").as_bytes())
        }
    }
}
