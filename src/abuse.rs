//! Учёт лимитов соединений, скорости подключений и отказов аутентификации.
//!
//! Один Guard принадлежит reactor-у. Сессии получают RAII ConnectionPermit,
//! который возвращает слот при закрытии сессии. Время передаётся явно, чтобы
//! окна и блокировки проверялись без sleep.

use std::collections::HashMap;
use std::io;
use std::net::IpAddr;
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError, RwLock};
use std::time::{Duration, Instant};

/// Глобальный предел одновременных клиентских сессий по умолчанию.
pub const DEFAULT_MAX_SESSIONS: usize = 256;
/// Предел одновременных сессий с одного IP по умолчанию.
pub const DEFAULT_MAX_SESSIONS_PER_IP: usize = 64;
/// Число принимаемых подключений с одного IP за окно по умолчанию.
pub const DEFAULT_CONNECTION_RATE_LIMIT: usize = 120;
/// Окно ограничения скорости подключений по умолчанию.
pub const DEFAULT_CONNECTION_RATE_WINDOW_SECONDS: u64 = 60;
/// Число неудачных попыток входа до блокировки по умолчанию.
pub const DEFAULT_AUTH_FAILURE_LIMIT: usize = 10;
/// Окно подсчёта неудачных попыток входа по умолчанию.
pub const DEFAULT_AUTH_FAILURE_WINDOW_SECONDS: u64 = 300;
/// Длительность блокировки после исчерпания попыток по умолчанию.
pub const DEFAULT_AUTH_BLOCK_SECONDS: u64 = 300;

/// Верхний предел max_sessions.
pub const MAX_SESSIONS: usize = 65_536;
/// Верхний предел max_sessions_per_ip.
pub const MAX_SESSIONS_PER_IP: usize = 65_536;
/// Верхний предел connection_rate_limit.
pub const MAX_CONNECTION_RATE_LIMIT: usize = 1_000_000;
/// Верхний предел auth_failure_limit.
pub const MAX_AUTH_FAILURE_LIMIT: usize = 10_000;
/// Верхний предел окон в секундах.
pub const MAX_WINDOW_SECONDS: u64 = 86_400;
/// Верхний предел длительности блокировки в секундах.
pub const MAX_BLOCK_SECONDS: u64 = 604_800;

/// Жёсткая граница таблицы учёта IP, чтобы распределённый поток не рос бесконечно.
const MAX_TRACKED_IPS: usize = 131_072;
const REJECTION_COUNT: usize = 4;

/// Настройки антиабуза из server.conf.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AbuseConfig {
    pub max_sessions: usize,
    pub max_sessions_per_ip: usize,
    pub connection_rate_limit: usize,
    pub connection_rate_window: Duration,
    pub auth_failure_limit: usize,
    pub auth_failure_window: Duration,
    pub auth_block_duration: Duration,
}

impl Default for AbuseConfig {
    fn default() -> Self {
        Self {
            max_sessions: DEFAULT_MAX_SESSIONS,
            max_sessions_per_ip: DEFAULT_MAX_SESSIONS_PER_IP,
            connection_rate_limit: DEFAULT_CONNECTION_RATE_LIMIT,
            connection_rate_window: Duration::from_secs(DEFAULT_CONNECTION_RATE_WINDOW_SECONDS),
            auth_failure_limit: DEFAULT_AUTH_FAILURE_LIMIT,
            auth_failure_window: Duration::from_secs(DEFAULT_AUTH_FAILURE_WINDOW_SECONDS),
            auth_block_duration: Duration::from_secs(DEFAULT_AUTH_BLOCK_SECONDS),
        }
    }
}

impl AbuseConfig {
    /// Проверяет диапазоны до установки в процесс.
    pub fn validate(&self) -> io::Result<()> {
        if self.max_sessions == 0 || self.max_sessions > MAX_SESSIONS {
            return Err(invalid("max_sessions is out of range"));
        }
        if self.max_sessions_per_ip == 0 || self.max_sessions_per_ip > MAX_SESSIONS_PER_IP {
            return Err(invalid("max_sessions_per_ip is out of range"));
        }
        if self.connection_rate_limit == 0 || self.connection_rate_limit > MAX_CONNECTION_RATE_LIMIT
        {
            return Err(invalid("connection_rate_limit is out of range"));
        }
        if self.connection_rate_window.is_zero()
            || self.connection_rate_window > Duration::from_secs(MAX_WINDOW_SECONDS)
        {
            return Err(invalid("connection_rate_window_seconds is out of range"));
        }
        if self.auth_failure_limit == 0 || self.auth_failure_limit > MAX_AUTH_FAILURE_LIMIT {
            return Err(invalid("auth_failure_limit is out of range"));
        }
        if self.auth_failure_window.is_zero()
            || self.auth_failure_window > Duration::from_secs(MAX_WINDOW_SECONDS)
        {
            return Err(invalid("auth_failure_window_seconds is out of range"));
        }
        if self.auth_block_duration.is_zero()
            || self.auth_block_duration > Duration::from_secs(MAX_BLOCK_SECONDS)
        {
            return Err(invalid("auth_block_seconds is out of range"));
        }
        Ok(())
    }
}

/// Причина отказа в новом соединении.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Rejection {
    MaxSessions,
    MaxSessionsPerIp,
    ConnectionRate,
    TrackingLimit,
}

impl Rejection {
    /// Все причины в порядке экспозиции метрик.
    pub const ALL: [Self; REJECTION_COUNT] = [
        Self::MaxSessions,
        Self::MaxSessionsPerIp,
        Self::ConnectionRate,
        Self::TrackingLimit,
    ];

    /// Значение метки reason.
    pub fn label(self) -> &'static str {
        match self {
            Self::MaxSessions => "max_sessions",
            Self::MaxSessionsPerIp => "max_sessions_per_ip",
            Self::ConnectionRate => "connection_rate",
            Self::TrackingLimit => "tracking_limit",
        }
    }

    fn index(self) -> usize {
        match self {
            Self::MaxSessions => 0,
            Self::MaxSessionsPerIp => 1,
            Self::ConnectionRate => 2,
            Self::TrackingLimit => 3,
        }
    }
}

/// Снимок счётчиков для control-команды metrics.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct AbuseMetrics {
    pub accepted_total: u64,
    pub rejections: [u64; REJECTION_COUNT],
    pub auth_failures_total: u64,
    pub auth_blocks_total: u64,
    pub blocked_ips: usize,
    pub max_sessions: usize,
}

#[derive(Default)]
struct PeerState {
    active: usize,
    rate_start: Option<Instant>,
    rate_count: usize,
    failure_start: Option<Instant>,
    failure_count: usize,
    blocked_until: Option<Instant>,
}

struct Inner {
    config: AbuseConfig,
    peers: HashMap<IpAddr, PeerState>,
    active_total: usize,
    accepted_total: u64,
    rejections: [u64; REJECTION_COUNT],
    auth_failures_total: u64,
    auth_blocks_total: u64,
}

impl Inner {
    fn new(config: AbuseConfig) -> Self {
        Self {
            config,
            peers: HashMap::new(),
            active_total: 0,
            accepted_total: 0,
            rejections: [0; REJECTION_COUNT],
            auth_failures_total: 0,
            auth_blocks_total: 0,
        }
    }

    fn admit(&mut self, peer: IpAddr, now: Instant) -> Result<(), Rejection> {
        if !self.peers.contains_key(&peer) {
            if self.peers.len() >= MAX_TRACKED_IPS {
                self.prune_idle(now);
            }
            if self.peers.len() >= MAX_TRACKED_IPS {
                self.note_rejection(Rejection::TrackingLimit);
                return Err(Rejection::TrackingLimit);
            }
        }
        let config = self.config;
        let state = self.peers.entry(peer).or_default();
        if state.rate_start.is_none_or(|start| {
            now.saturating_duration_since(start) >= config.connection_rate_window
        }) {
            state.rate_start = Some(now);
            state.rate_count = 0;
        }
        if state.rate_count >= config.connection_rate_limit {
            self.note_rejection(Rejection::ConnectionRate);
            return Err(Rejection::ConnectionRate);
        }
        state.rate_count = state.rate_count.saturating_add(1);
        if self.active_total >= config.max_sessions {
            self.note_rejection(Rejection::MaxSessions);
            return Err(Rejection::MaxSessions);
        }
        if state.active >= config.max_sessions_per_ip {
            self.note_rejection(Rejection::MaxSessionsPerIp);
            return Err(Rejection::MaxSessionsPerIp);
        }
        state.active = state.active.saturating_add(1);
        self.active_total = self.active_total.saturating_add(1);
        self.accepted_total = self.accepted_total.saturating_add(1);
        Ok(())
    }

    fn note_rejection(&mut self, reason: Rejection) {
        let slot = &mut self.rejections[reason.index()];
        *slot = slot.saturating_add(1);
    }

    fn prune_idle(&mut self, now: Instant) {
        let config = self.config;
        self.peers.retain(|_, state| {
            if state.active > 0 {
                return true;
            }
            if state.blocked_until.is_some_and(|until| until > now) {
                return true;
            }
            let rate_active = state.rate_start.is_some_and(|start| {
                now.saturating_duration_since(start) < config.connection_rate_window
            });
            let failure_active = state.failure_start.is_some_and(|start| {
                now.saturating_duration_since(start) < config.auth_failure_window
            });
            rate_active || failure_active
        });
    }
}

/// Разделяемый владелец состояния антиабуза на процесс.
#[derive(Clone)]
pub struct Guard {
    inner: Arc<Mutex<Inner>>,
}

impl Guard {
    /// Создаёт независимый учёт для одного reactor-а.
    pub fn new(config: AbuseConfig) -> Self {
        Self {
            inner: Arc::new(Mutex::new(Inner::new(config))),
        }
    }

    /// Проверяет лимиты и выдаёт permit с учётом соединения.
    pub fn admit(&self, peer: IpAddr, now: Instant) -> Result<ConnectionPermit, Rejection> {
        lock(&self.inner).admit(peer, now)?;
        Ok(ConnectionPermit {
            shared: Arc::clone(&self.inner),
            peer,
        })
    }

    /// Возвращает согласованный снимок счётчиков.
    pub fn metrics(&self, now: Instant) -> AbuseMetrics {
        let inner = lock(&self.inner);
        let blocked_ips = inner
            .peers
            .values()
            .filter(|state| state.blocked_until.is_some_and(|until| until > now))
            .count();
        AbuseMetrics {
            accepted_total: inner.accepted_total,
            rejections: inner.rejections,
            auth_failures_total: inner.auth_failures_total,
            auth_blocks_total: inner.auth_blocks_total,
            blocked_ips,
            max_sessions: inner.config.max_sessions,
        }
    }
}

/// RAII-разрешение одной принятой сессии.
pub struct ConnectionPermit {
    shared: Arc<Mutex<Inner>>,
    peer: IpAddr,
}

impl ConnectionPermit {
    /// Адрес peer-а, к которому относится разрешение.
    pub fn peer(&self) -> IpAddr {
        self.peer
    }

    /// Сообщает, заблокированы ли попытки входа с этого адреса.
    pub fn auth_blocked(&self, now: Instant) -> bool {
        let mut inner = lock(&self.shared);
        let Some(state) = inner.peers.get_mut(&self.peer) else {
            return false;
        };
        match state.blocked_until {
            Some(until) if until > now => true,
            Some(_) => {
                state.blocked_until = None;
                false
            }
            None => false,
        }
    }

    /// Учитывает отказ входа; true означает, что блокировка только что началась.
    pub fn record_auth_failure(&self, now: Instant) -> bool {
        let mut inner = lock(&self.shared);
        let config = inner.config;
        let peer = self.peer;
        let newly_blocked = {
            let Some(state) = inner.peers.get_mut(&peer) else {
                return false;
            };
            if state.blocked_until.is_some_and(|until| until > now) {
                return false;
            }
            state.blocked_until = None;
            if state.failure_start.is_none_or(|start| {
                now.saturating_duration_since(start) >= config.auth_failure_window
            }) {
                state.failure_start = Some(now);
                state.failure_count = 0;
            }
            state.failure_count = state.failure_count.saturating_add(1);
            if state.failure_count < config.auth_failure_limit {
                false
            } else {
                match now.checked_add(config.auth_block_duration) {
                    Some(until) => {
                        state.blocked_until = Some(until);
                        state.failure_start = None;
                        state.failure_count = 0;
                        true
                    }
                    None => false,
                }
            }
        };
        inner.auth_failures_total = inner.auth_failures_total.saturating_add(1);
        if newly_blocked {
            inner.auth_blocks_total = inner.auth_blocks_total.saturating_add(1);
        }
        newly_blocked
    }

    /// Сбрасывает окно отказов после успешного входа, не снимая активный бан.
    pub fn record_auth_success(&self, now: Instant) {
        let mut inner = lock(&self.shared);
        let Some(state) = inner.peers.get_mut(&self.peer) else {
            return;
        };
        state.failure_start = None;
        state.failure_count = 0;
        if state.blocked_until.is_some_and(|until| until <= now) {
            state.blocked_until = None;
        }
    }
}

impl Drop for ConnectionPermit {
    fn drop(&mut self) {
        let mut inner = lock(&self.shared);
        if let Some(state) = inner.peers.get_mut(&self.peer) {
            state.active = state.active.saturating_sub(1);
            inner.active_total = inner.active_total.saturating_sub(1);
        }
    }
}

static CURRENT: OnceLock<RwLock<AbuseConfig>> = OnceLock::new();

fn slot() -> &'static RwLock<AbuseConfig> {
    CURRENT.get_or_init(|| RwLock::new(AbuseConfig::default()))
}

/// Возвращает действующую политику антиабуза процесса.
pub fn current() -> AbuseConfig {
    *slot().read().unwrap_or_else(PoisonError::into_inner)
}

/// Устанавливает политику антиабуза после проверки диапазонов.
pub fn install(config: AbuseConfig) -> io::Result<()> {
    config.validate()?;
    *slot().write().unwrap_or_else(PoisonError::into_inner) = config;
    Ok(())
}

fn lock(shared: &Mutex<Inner>) -> MutexGuard<'_, Inner> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}

#[cfg(test)]
#[path = "abuse_tests.rs"]
mod tests;
