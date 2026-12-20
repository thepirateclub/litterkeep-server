//! Обслуживание local control connections в контексте mail reactor-а.

use super::*;
use crate::control::{Command, Reply};

/// Одна одновременная копия каталога данных, ожидающая владельца Store.
#[derive(Default)]
pub(super) struct BackupState {
    request_id: Option<u64>,
    slot: usize,
}

/// Состояние reactor-а, которое видят control-команды.
pub(super) struct ControlContext<'a> {
    pub(super) lifecycle: &'a mut Orchestrator<Session>,
    pub(super) tls: &'a mut TlsMode,
    pub(super) shutdown: &'a mut bool,
    pub(super) sessions: &'a [Option<SessionLease>],
    pub(super) started: std::time::Instant,
    pub(super) worker: &'a mut WakingStorageWorker,
    pub(super) next_request: &'a mut u64,
    pub(super) backup: &'a mut BackupState,
    pub(super) abuse: &'a crate::abuse::Guard,
    pub(super) slot: usize,
}

impl ControlContext<'_> {
    /// Отвечает на одну команду, не раскрывая секреты и тела сообщений.
    pub(super) fn handle(&mut self, command: Command) -> Reply {
        match command {
            Command::Health => Reply::Text(format!(
                "HEALTH ok sessions={} tls={}\n",
                self.session_count(),
                self.tls_name()
            )),
            Command::Metrics => Reply::Text(self.metrics()),
            Command::TlsReload => match self.tls.reload() {
                Ok(()) => {
                    crate::log::info("tls", "material reloaded for new sessions");
                    Reply::Text("TLS reload ok\n".to_owned())
                }
                Err(error) => {
                    crate::log::error("tls", &format!("reload failed: {error}"));
                    Reply::Text(format!("ERROR tls reload failed: {error}\n"))
                }
            },
            Command::Shutdown => {
                *self.shutdown = true;
                crate::log::info("control", "shutdown requested");
                Reply::Text("SHUTDOWN accepted\n".to_owned())
            }
            Command::Backup(destination) => self.backup(destination),
            other => Reply::Text(crate::control::response(self.lifecycle, other)),
        }
    }

    /// Передаёт копирование владельцу Store, не блокируя реактор.
    fn backup(&mut self, destination: String) -> Reply {
        if self.backup.request_id.is_some() {
            return Reply::Text("ERROR backup already in progress\n".to_owned());
        }
        let request_id = *self.next_request;
        *self.next_request = self.next_request.wrapping_add(1).max(1);
        let request = Request::Backup {
            request_id,
            destination: std::path::PathBuf::from(destination),
        };
        match self.worker.worker.submit(request) {
            Ok(()) => {
                self.backup.request_id = Some(request_id);
                self.backup.slot = self.slot;
                crate::log::info("backup", "snapshot requested");
                Reply::Deferred
            }
            Err(error) => Reply::Text(format!("ERROR backup submission failed: {error:?}\n")),
        }
    }

    fn session_count(&self) -> usize {
        self.sessions.iter().flatten().count()
    }

    fn tls_name(&self) -> &'static str {
        match self.tls {
            TlsMode::Plain => "plain",
            TlsMode::Implicit(_) => "implicit",
            TlsMode::StartTls(_) => "starttls",
        }
    }

    /// Экспозиция только тех счётчиков, которые reactor действительно ведёт.
    fn metrics(&self) -> String {
        let value = self.lifecycle.stats();
        let uptime = self.started.elapsed().as_secs_f64();
        let mut lines = vec![
            "# HELP litterkeep_uptime_seconds Seconds since the reactor started serving."
                .to_owned(),
            "# TYPE litterkeep_uptime_seconds gauge".to_owned(),
            format!("litterkeep_uptime_seconds {uptime:.3}"),
            "# HELP litterkeep_sessions_active Client sessions owned by the reactor.".to_owned(),
            "# TYPE litterkeep_sessions_active gauge".to_owned(),
            format!("litterkeep_sessions_active {}", self.session_count()),
            "# HELP litterkeep_tasks Tasks by lifecycle state.".to_owned(),
            "# TYPE litterkeep_tasks gauge".to_owned(),
            format!("litterkeep_tasks{{state=\"ready\"}} {}", value.ready_tasks),
            format!(
                "litterkeep_tasks{{state=\"waiting\"}} {}",
                value.waiting_tasks
            ),
            format!(
                "litterkeep_tasks{{state=\"cancelling\"}} {}",
                value.cancelling_tasks
            ),
            format!(
                "litterkeep_tasks{{state=\"completed\"}} {}",
                value.completed_tasks
            ),
            format!(
                "litterkeep_tasks{{state=\"failed\"}} {}",
                value.failed_tasks
            ),
            "# HELP litterkeep_resources Resources by lifecycle state.".to_owned(),
            "# TYPE litterkeep_resources gauge".to_owned(),
            format!(
                "litterkeep_resources{{state=\"available\"}} {}",
                value.available_resources
            ),
            format!(
                "litterkeep_resources{{state=\"leased\"}} {}",
                value.leased_resources
            ),
            format!(
                "litterkeep_resources{{state=\"quarantined\"}} {}",
                value.quarantined_resources
            ),
            format!(
                "litterkeep_resources{{state=\"closed\"}} {}",
                value.closed_resources
            ),
            "# HELP litterkeep_ready_queue_depth Ready tasks waiting for a resource.".to_owned(),
            "# TYPE litterkeep_ready_queue_depth gauge".to_owned(),
            format!("litterkeep_ready_queue_depth {}", value.ready_queue_depth),
            "# HELP litterkeep_wait_registrations Versioned waits currently registered.".to_owned(),
            "# TYPE litterkeep_wait_registrations gauge".to_owned(),
            format!("litterkeep_wait_registrations {}", value.wait_registrations),
            "# HELP litterkeep_tracked_events Events retained for wakeup generations.".to_owned(),
            "# TYPE litterkeep_tracked_events gauge".to_owned(),
            format!("litterkeep_tracked_events {}", value.tracked_events),
        ];
        let abuse = self.abuse.metrics(std::time::Instant::now());
        lines.push(
            "# HELP litterkeep_sessions_limit Configured maximum of concurrent client sessions."
                .to_owned(),
        );
        lines.push("# TYPE litterkeep_sessions_limit gauge".to_owned());
        lines.push(format!("litterkeep_sessions_limit {}", abuse.max_sessions));
        lines.push(
            "# HELP litterkeep_connections_accepted_total Accepted client connections.".to_owned(),
        );
        lines.push("# TYPE litterkeep_connections_accepted_total counter".to_owned());
        lines.push(format!(
            "litterkeep_connections_accepted_total {}",
            abuse.accepted_total
        ));
        lines.push(
            "# HELP litterkeep_connection_rejections_total Rejected client connections by reason."
                .to_owned(),
        );
        lines.push("# TYPE litterkeep_connection_rejections_total counter".to_owned());
        for (index, reason) in crate::abuse::Rejection::ALL.into_iter().enumerate() {
            lines.push(format!(
                "litterkeep_connection_rejections_total{{reason=\"{}\"}} {}",
                reason.label(),
                abuse.rejections[index]
            ));
        }
        lines.push(
            "# HELP litterkeep_auth_failures_total Failed authentication attempts.".to_owned(),
        );
        lines.push("# TYPE litterkeep_auth_failures_total counter".to_owned());
        lines.push(format!(
            "litterkeep_auth_failures_total {}",
            abuse.auth_failures_total
        ));
        lines.push(
            "# HELP litterkeep_auth_blocks_total Authentication blocks started after failures."
                .to_owned(),
        );
        lines.push("# TYPE litterkeep_auth_blocks_total counter".to_owned());
        lines.push(format!(
            "litterkeep_auth_blocks_total {}",
            abuse.auth_blocks_total
        ));
        lines.push(
            "# HELP litterkeep_auth_blocked_ips Currently blocked peer addresses.".to_owned(),
        );
        lines.push("# TYPE litterkeep_auth_blocked_ips gauge".to_owned());
        lines.push(format!("litterkeep_auth_blocked_ips {}", abuse.blocked_ips));
        let mut text = lines.join("\n");
        text.push('\n');
        text
    }
}

/// Возвращает результат бэкапа ожидающему control-соединению.
pub(super) fn finish_backup(
    state: &mut BackupState,
    sessions: &mut [Option<crate::control::Connection>],
    request_id: u64,
    result: io::Result<crate::maintenance::BackupReport>,
) -> bool {
    if state.request_id != Some(request_id) {
        return false;
    }
    state.request_id = None;
    let text = match result {
        Ok(report) => {
            crate::log::event(
                crate::log::Level::Info,
                "backup",
                "snapshot completed",
                &[
                    ("files", &report.files.to_string()),
                    ("bytes", &report.bytes.to_string()),
                ],
            );
            format!(
                "BACKUP ok files={} bytes={} referenced_blobs={} orphan_blobs={}\n",
                report.files,
                report.bytes,
                report.check.referenced_blobs,
                report.check.orphan_blobs
            )
        }
        Err(error) => {
            crate::log::error("backup", &format!("snapshot failed: {error}"));
            format!("ERROR backup failed: {error}\n")
        }
    };
    if let Some(Some(connection)) = sessions.get_mut(state.slot) {
        connection.complete(&text);
    }
    true
}

/// Обслуживает control запрос тем же readiness-driven путём без отдельного thread.
pub(super) fn service_control(
    ready: crate::platform::linux_poll::Ready,
    slot: usize,
    sessions: &mut [Option<crate::control::Connection>],
    context: &mut ControlContext<'_>,
) -> io::Result<()> {
    let Some(entry) = sessions.get_mut(slot) else {
        return Ok(());
    };
    if ready.closed_or_error {
        *entry = None;
        return Ok(());
    }
    let Some(connection) = entry.as_mut() else {
        return Ok(());
    };
    let handler = &mut |command: Command| context.handle(command);
    match connection.service(ready.readable, ready.writable, handler)? {
        crate::control::ServiceResult::Keep => Ok(()),
        crate::control::ServiceResult::Close => {
            *entry = None;
            Ok(())
        }
    }
}
