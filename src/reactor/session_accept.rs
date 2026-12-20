//! Принятие TCP-сессий и выдача им lifecycle lease.

use super::*;

/// Принимает ограниченную пачку клиентов, сохраняя одного владельца socket.
#[allow(clippy::too_many_arguments)]
pub(super) fn accept(
    listener: &TcpListener,
    kind: Kind,
    sessions: &mut Vec<Option<SessionLease>>,
    next: &mut u64,
    tls_mode: &TlsMode,
    lifecycle: &mut Orchestrator<Session>,
    worker: &mut WakingStorageWorker,
    owners: &mut HashMap<u64, (usize, u64, Pending)>,
    request_id: &mut u64,
    abuse: &crate::abuse::Guard,
    smtp_role: SmtpRole,
) -> io::Result<()> {
    for _ in 0..ACCEPT_BUDGET {
        match listener.accept() {
            Ok((stream, peer)) => {
                let Ok(permit) = abuse.admit(peer.ip(), std::time::Instant::now()) else {
                    continue;
                };
                let (implicit, upgrade) = match (tls_mode, kind) {
                    (TlsMode::Implicit(config), _) => (Some(config.clone()), None),
                    (TlsMode::StartTls(config), _) => (None, Some(config.clone())),
                    (TlsMode::Plain, _) => (None, None),
                };
                let mut session = Session::new(kind, stream, *next, implicit, upgrade)?;
                session.attach_admission(permit);
                if matches!(kind, Kind::Smtp) {
                    session.smtp_role = smtp_role;
                }
                let task = lifecycle.spawn_task();
                let resource = lifecycle.register_resource(session);
                let session = lifecycle.acquire(task, resource).map_err(|error| {
                    io::Error::other(format!("session lease failed: {error:?}"))
                })?;
                *next = next.wrapping_add(1).max(1);
                let slot = place(sessions, session)?;
                let Some(lease) = sessions.get_mut(slot).and_then(Option::as_mut) else {
                    continue;
                };
                let session = lease.get_mut();
                if matches!(kind, Kind::Smtp) && crate::hooks::enabled() {
                    let generation = session.generation;
                    super::smtp_hook::consult(
                        session,
                        crate::hooks::Point::Connect,
                        None,
                        None,
                        Pending::HookConnect,
                        slot,
                        generation,
                        worker,
                        owners,
                        request_id,
                    );
                }
                // Greeting уходит сразу, если вердикта connect-хука не ожидается.
                session.send_greeting_if_ready()?;
            }
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
            Err(error) => return Err(error),
        }
    }
    Ok(())
}

/// Переиспользует освобождённый slot и не раздувает таблицу сессий holes.
fn place(sessions: &mut Vec<Option<SessionLease>>, session: SessionLease) -> io::Result<usize> {
    if let Some(slot) = sessions.iter().position(Option::is_none) {
        let Some(entry) = sessions.get_mut(slot) else {
            return Err(io::Error::other("missing reusable session slot"));
        };
        *entry = Some(session);
        return Ok(slot);
    }
    sessions.push(Some(session));
    Ok(sessions.len() - 1)
}
