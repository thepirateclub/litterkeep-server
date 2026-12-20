//! Протокол хуков v1 для внешних фильтров почты.
//!
//! Обмен идёт через Unix-сокет, одно соединение на один запрос: клиент читает
//! greeting, проверяет версию протокола, отправляет запрос и читает один ответ.
//! Кадр содержит длину и контрольную сумму, поэтому повреждённый или чужой
//! поток отвергается целиком.
//!
//! Недоступный хук никогда не превращается в молчаливую доставку: вызывающий
//! слой получает `Outcome::Unavailable` и отвечает временным отказом.

#[path = "hooks/client.rs"]
mod client;
#[cfg(test)]
#[path = "hooks/tests.rs"]
mod tests;
#[path = "hooks/wire.rs"]
mod wire;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError, RwLock};
use std::time::{Duration, Instant};

/// Версия протокола, которую сервер объявляет и требует в greeting.
pub const PROTOCOL_VERSION: u32 = 1;
/// Таймаут одного обмена по умолчанию.
pub const DEFAULT_TIMEOUT_MS: u64 = 5_000;
/// Верхняя граница таймаута, защищающая от опечатки в конфигурации.
pub const MAX_TIMEOUT_MS: u64 = 60_000;
/// Число последовательных отказов до размыкания цепи.
const FAILURE_THRESHOLD: u32 = 5;
/// Время, на которое цепь остаётся разомкнутой.
const COOLDOWN: Duration = Duration::from_secs(60);
/// Запас на поля кадра поверх максимального размера сообщения.
const FRAME_OVERHEAD: u64 = 64 * 1024;
/// Предел длины причины, попадающей в SMTP-ответ.
const MAX_REASON_CHARS: usize = 200;

/// Точка протокола, в которой сервер советуется с внешним фильтром.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Point {
    Connect,
    MailFrom,
    RcptTo,
    DataEnd,
    Outbound,
}

impl Point {
    /// Имя точки в поле `point` запроса.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Connect => "connect",
            Self::MailFrom => "mail_from",
            Self::RcptTo => "rcpt_to",
            Self::DataEnd => "data_end",
            Self::Outbound => "outbound",
        }
    }
}

/// Вердикт фильтра в ответе.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Verdict {
    Accept,
    Quarantine,
    Reject,
    Tempfail,
}

impl Verdict {
    fn parse(value: &str) -> Option<Self> {
        match value {
            "accept" => Some(Self::Accept),
            "quarantine" => Some(Self::Quarantine),
            "reject" => Some(Self::Reject),
            "tempfail" => Some(Self::Tempfail),
            _ => None,
        }
    }
}

/// Решение фильтра, приведённое к безопасным для SMTP границам.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Outcome {
    /// Доставка без изменений.
    Accept,
    /// Письмо попадает в карантин без исполнения Sieve.
    Quarantine,
    /// Постоянный отказ с проверенным кодом 5xx.
    Reject { code: u16, reason: String },
    /// Временный отказ с проверенным кодом 4xx.
    Tempfail { code: u16, reason: String },
    /// Фильтр недоступен либо нарушил протокол.
    Unavailable,
}

/// Контекст сессии без секретов: фильтр не получает пароли и тела сессии.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct Envelope {
    pub peer: String,
    pub helo: String,
    pub inbound: bool,
    pub tls: bool,
    pub authenticated: bool,
    pub mail_from: Option<String>,
    pub rcpt_to: Option<String>,
}

/// Настройки одного процесса, устанавливаемые до открытия listener-ов.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct HookConfig {
    socket: PathBuf,
    timeout: Duration,
    max_frame: usize,
}

impl HookConfig {
    /// Проверяет значения до их установки в процесс.
    pub fn new(socket: PathBuf, timeout_ms: u64, max_message_size: u64) -> io::Result<Self> {
        if socket.as_os_str().is_empty() {
            return Err(invalid("hook socket path is empty"));
        }
        if timeout_ms == 0 || timeout_ms > MAX_TIMEOUT_MS {
            return Err(invalid("hook_timeout_ms is out of range"));
        }
        let max_frame = max_message_size
            .checked_add(FRAME_OVERHEAD)
            .and_then(|value| usize::try_from(value).ok())
            .ok_or_else(|| invalid("hook frame limit is out of range"))?;
        Ok(Self {
            socket,
            timeout: Duration::from_millis(timeout_ms),
            max_frame,
        })
    }

    /// Путь Unix-сокета фильтра.
    pub fn socket(&self) -> &Path {
        &self.socket
    }

    /// Предел одного кадра в октетах.
    pub fn max_frame(&self) -> usize {
        self.max_frame
    }
}

/// Состояние предохранителя: после серии отказов хук не опрашивается.
struct Breaker {
    socket: PathBuf,
    failures: u32,
    open_until: Option<Instant>,
}

impl Breaker {
    fn new(socket: PathBuf) -> Self {
        Self {
            socket,
            failures: 0,
            open_until: None,
        }
    }
}

static CURRENT: OnceLock<RwLock<Option<HookConfig>>> = OnceLock::new();
static BREAKER: OnceLock<Mutex<Breaker>> = OnceLock::new();

fn slot() -> &'static RwLock<Option<HookConfig>> {
    CURRENT.get_or_init(|| RwLock::new(None))
}

fn breaker() -> &'static Mutex<Breaker> {
    BREAKER.get_or_init(|| Mutex::new(Breaker::new(PathBuf::new())))
}

/// Устанавливает настройки хуков процесса; `None` полностью отключает их.
pub fn install(config: Option<HookConfig>) {
    *slot().write().unwrap_or_else(PoisonError::into_inner) = config;
}

/// Возвращает действующие настройки хуков.
pub fn current() -> Option<HookConfig> {
    slot()
        .read()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

/// Сообщает, включены ли хуки в этом процессе.
pub fn enabled() -> bool {
    current().is_some()
}

/// Советуется с фильтром по конверту без тела сообщения.
pub fn consult_envelope(point: Point, envelope: &Envelope) -> Outcome {
    consult_with(current().as_ref(), point, envelope, &[])
}

/// Советуется с фильтром, передавая октеты сообщения.
pub fn consult_message(point: Point, envelope: &Envelope, body: &[u8]) -> Outcome {
    consult_with(current().as_ref(), point, envelope, body)
}

/// Советуется с фильтром при явно переданных настройках.
///
/// Вызывающий слой передаёт конфиг сам, поэтому проверки не обязаны менять
/// глобальное состояние процесса.
pub fn consult_with(
    config: Option<&HookConfig>,
    point: Point,
    envelope: &Envelope,
    body: &[u8],
) -> Outcome {
    let Some(config) = config else {
        return Outcome::Accept;
    };
    if !breaker_allows(&config.socket) {
        return Outcome::Unavailable;
    }
    let payload = wire::request_payload(point, envelope, body);
    let frame = match wire::encode(wire::KIND_REQUEST, &payload) {
        Ok(frame) if frame.len() <= config.max_frame => frame,
        _ => {
            breaker_record(&config.socket, false);
            return Outcome::Unavailable;
        }
    };
    match client::exchange(config, &frame).and_then(|reply| parse_reply(&reply)) {
        Ok(outcome) => {
            breaker_record(&config.socket, true);
            normalize(point, outcome)
        }
        Err(_) => {
            breaker_record(&config.socket, false);
            Outcome::Unavailable
        }
    }
}

/// Карантин решается только на `data_end`; на конвертных точках он означает
/// «решение пока не принято» и не блокирует приём.
fn normalize(point: Point, outcome: Outcome) -> Outcome {
    match (point, outcome) {
        (Point::DataEnd, outcome) => outcome,
        (_, Outcome::Quarantine) => Outcome::Accept,
        (_, outcome) => outcome,
    }
}

fn parse_reply(payload: &[u8]) -> io::Result<Outcome> {
    let (fields, _) = wire::decode_fields(payload)?;
    let verdict = fields
        .get("verdict")
        .ok_or_else(|| invalid("hook response has no verdict"))?;
    let reason = fields
        .get("reason")
        .map_or(String::new(), |value| sanitize_reason(value));
    let code = fields
        .get("code")
        .and_then(|value| value.parse::<u16>().ok());
    Ok(match Verdict::parse(verdict) {
        Some(Verdict::Accept) => Outcome::Accept,
        Some(Verdict::Quarantine) => Outcome::Quarantine,
        Some(Verdict::Reject) => Outcome::Reject {
            code: code
                .filter(|value| (500..=599).contains(value))
                .unwrap_or(550),
            reason,
        },
        Some(Verdict::Tempfail) => Outcome::Tempfail {
            code: code
                .filter(|value| (400..=499).contains(value))
                .unwrap_or(451),
            reason,
        },
        None => return Err(invalid("unknown hook verdict")),
    })
}

/// Приводит причину к одной строке печатных ASCII-символов.
fn sanitize_reason(value: &str) -> String {
    value
        .chars()
        .filter(|character| matches!(character, ' '..='~'))
        .take(MAX_REASON_CHARS)
        .collect()
}

fn breaker_allows(socket: &Path) -> bool {
    let mut state = breaker().lock().unwrap_or_else(PoisonError::into_inner);
    if state.socket != socket {
        *state = Breaker::new(socket.to_path_buf());
    }
    match state.open_until {
        Some(until) if Instant::now() < until => false,
        Some(_) => {
            state.open_until = None;
            state.failures = 0;
            true
        }
        None => true,
    }
}

fn breaker_record(socket: &Path, success: bool) {
    let mut state = breaker().lock().unwrap_or_else(PoisonError::into_inner);
    if state.socket != socket {
        *state = Breaker::new(socket.to_path_buf());
    }
    if success {
        state.failures = 0;
        state.open_until = None;
        return;
    }
    state.failures = state.failures.saturating_add(1);
    if state.failures >= FAILURE_THRESHOLD {
        state.open_until = Some(Instant::now() + COOLDOWN);
    }
}

/// Сообщает, разомкнута ли цепь для указанного сокета.
#[cfg(all(test, unix))]
pub(super) fn breaker_open(socket: &Path) -> bool {
    let state = breaker().lock().unwrap_or_else(PoisonError::into_inner);
    state.socket == socket && state.open_until.is_some_and(|until| Instant::now() < until)
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}
