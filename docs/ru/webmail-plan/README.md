# План реализации веб-почты, версия 1

> **Для агентов-исполнителей:** ОБЯЗАТЕЛЬНЫЙ НАВЫК: используйте superpowers:subagent-driven-development (рекомендуется) или superpowers:executing-plans, чтобы выполнять план задача за задачей. Шаги размечены флажками (`- [ ]`) для учёта.

**Цель:** собрать первую версию собственной веб-почты проекта: отдельный сервис на Rust, который общается с почтовым сервером по IMAP, SMTP и ManageSieve и отдаёт одностраничное приложение на React.

**Архитектура:** отдельный пакет `webmail/` в cargo workspace. `axum` на `tokio` обслуживает JSON API и статику интерфейса; блокирующие клиенты протоколов (IMAP, SMTP, ManageSieve) и разбор MIME работают в `spawn_blocking`. Сервис никогда не открывает Store. Одно IMAP-соединение на сессию держится и переиспользуется; SMTP и ManageSieve подключаются на запрос. Фронтенд - отдельный проект на Vite в `webmail-ui/`.

**Технологии:** Rust 1.97 (edition 2024), `axum`, `tokio`, `serde`, `serde_json`, `rustls` 0.23.45 (версия уже есть в lockfile), библиотечная цель корневого пакета для `mime`, `sasl` и примитивов TLS; React, TypeScript, Vite, Bootstrap 5.3.3, Bootstrap Icons 1.11.3.

Дизайн, который реализует этот план: [webmail-design.md](../webmail-design.md); решения за ним собраны в [webmail-open-questions.md](../webmail-open-questions.md).

## Глобальные ограничения

- Rust edition 2024, `rust-version = "1.97"`; `unsafe_code = "deny"`, clippy `all = "warn"`, CI работает с `-D warnings`.
- Никаких `unwrap`, никакого `unsafe`, никаких обходов проверок в новом коде.
- Файл исходного кода не длиннее 500 строк; тесты лежат в отдельных файлах `*_tests.rs`, подключаемых через `#[cfg(test)] #[path = "..."]`.
- DDD, KISS, DRY; стратегии вместо наследования; никакой тесной связи между компонентами.
- Корневой пакет сохраняет свой allowlist зависимостей (`argon2`, `rustls`, `ring`, dev `rcgen`). Новые зависимости живут только в `webmail/Cargo.toml`: `axum`, `tokio`, `serde`, `serde_json`, `rustls`, `ring` (`ring` даёт `SystemRandom` для идентификаторов сессии в T13). Кроме `tower` dev-зависимости не добавляются.
- Один коммит на принятую задачу, Conventional Commits на английском без scope; пуш только по прямому запросу.
- Документация парная: английский файл и его русская копия в `docs/ru/`. Длинное тире (U+2014) в новых и изменённых текстах не используется. `README.md` и `README.ru.md` остаются ровно в 500 строк и не трогаются.
- Тесты не подменяют окружение процесса: `std::env::set_var` небезопасен в edition 2024. Конфигурация читается через функцию поиска, которой тест передаёт карту.
- Windows используется для сборки, `fmt`, `clippy` и модульных тестов. Всё, что требует живого сервера, выполняется в контейнере `rust:1.97-bookworm`.
- Временные файлы и стенды удаляются после проверки; их имена уникальны.
- В блоках кода идентификаторы английские, а комментарии документации русские, как в существующих исходниках.

## Файлы задач

Один файл на задачу. T4 и T5 разделены на две половины каждая: прочитайте обе половины задачи, прежде чем начинать её.

| Файл | Задача | Результат |
|---|---|---|
| [T01-package.md](T01-package.md) | T1 | член workspace и эндпоинт здоровья |
| [T02-config.md](T02-config.md) | T2 | конфигурация |
| [T03-network.md](T03-network.md) | T3 | сетевой слой |
| [T04a-imap-tests.md](T04a-imap-tests.md) + [T04b-imap-client.md](T04b-imap-client.md) | T4 | IMAP-соединение и аутентификация |
| [T05a-imap-parser-tests.md](T05a-imap-parser-tests.md) + [T05b-imap-fetch.md](T05b-imap-fetch.md) | T5 | разбор элементов IMAP и интерпретатор FETCH |
| [T06-imap-mailbox.md](T06-imap-mailbox.md) | T6 | команды почтового ящика IMAP |
| [T07-imap-read.md](T07-imap-read.md) | T7 | команды чтения IMAP |
| [T08-imap-write.md](T08-imap-write.md) | T8 | команды записи IMAP |
| [T09-smtp.md](T09-smtp.md) | T9 | клиент отправки SMTP |
| [T10-sieve.md](T10-sieve.md) | T10 | клиент ManageSieve только для чтения |
| [T11-message-view.md](T11-message-view.md) | T11 | представление письма |
| [T12-compose.md](T12-compose.md) | T12 | сборка исходящего письма |
| [T13-sessions.md](T13-sessions.md) | T13 | сессии и cookie |
| [T14-http.md](T14-http.md) | T14 | слой HTTP |
| [T15-auth.md](T15-auth.md) | T15 | эндпоинты аутентификации и общие помощники обращения к серверу |
| [T16-mailbox-list.md](T16-mailbox-list.md) | T16 | эндпоинты ящиков и списка писем |
| [T17-message.md](T17-message.md) | T17 | эндпоинты письма и вложений |
| [T18-api-write.md](T18-api-write.md) | T18 | отправка, черновики, флаги, перенос, удаление, фильтры |
| [T19-stand.md](T19-stand.md) | T19 | образ контейнера и стенд compose |
| [T20-acceptance.md](T20-acceptance.md) | T20 | приёмка чёрного ящика |
| [T21-docs.md](T21-docs.md) | T21 | документация |
| [F1-scaffold.md](F1-scaffold.md) | F1 | каркас фронтенда |
| [F2-login.md](F2-login.md) | F2 | экран входа |
| [F3-list.md](F3-list.md) | F3 | ящики и список писем |
| [F4-message.md](F4-message.md) | F4 | просмотр письма |
| [F5-compose.md](F5-compose.md) | F5 | написание и черновики |
| [F6-filters.md](F6-filters.md) | F6 | страница фильтров и сборка |

Задачи T1-T21 дают работающий сервис, который можно проверить через `curl` и скрипт чёрного ящика. Задачи F1-F6 дают интерфейс поверх того же JSON API и начинаются после T18. T19 собирает образ со стадией `webmail-ui`, поэтому F1 должен быть готов до T19; T20 работает на стенде T19 и API из T18.

## Карта задач

| Задача | Название | Сообщение коммита |
|---|---|---|
| T1 | Workspace и каркас пакета | `feat: add webmail package skeleton with health endpoint` |
| T2 | Конфигурация | `feat: add webmail configuration` |
| T3 | Сетевой слой | `feat: add webmail network layer` |
| T4 | IMAP-соединение и аутентификация | `feat: add webmail imap connection and login` |
| T5 | Разбор элементов IMAP и интерпретатор FETCH | `feat: add webmail imap response parser` |
| T6 | Команды почтового ящика IMAP | `feat: add webmail imap mailbox commands` |
| T7 | Команды чтения IMAP | `feat: add webmail imap read commands` |
| T8 | Команды записи IMAP | `feat: add webmail imap write commands` |
| T9 | Клиент отправки SMTP | `feat: add webmail smtp submission client` |
| T10 | Клиент ManageSieve только для чтения | `feat: add webmail managesieve client` |
| T11 | Представление письма | `feat: add webmail message view` |
| T12 | Сборка исходящего письма | `feat: add webmail outgoing message builder` |
| T13 | Сессии и cookie | `feat: add webmail sessions` |
| T14 | Слой HTTP | `feat: add webmail http layer` |
| T15 | Эндпоинты аутентификации | `feat: add webmail auth endpoints` |
| T16 | Эндпоинты ящиков и списка писем | `feat: add webmail mailbox and list endpoints` |
| T17 | Эндпоинты письма и вложений | `feat: add webmail message endpoints` |
| T18 | Эндпоинты отправки, черновиков, флагов, фильтров | `feat: add webmail write endpoints` |
| T19 | Образ контейнера и стенд compose | `chore: add webmail image and compose stand` |
| T20 | Приёмка чёрного ящика | `test: add webmail acceptance script` |
| T21 | Документация | `docs: describe webmail service` |
| F1 | Каркас фронтенда | `feat: add webmail frontend scaffold` |
| F2 | Экран входа | `feat: add webmail login screen` |
| F3 | Ящики и список писем | `feat: add webmail message list` |
| F4 | Просмотр письма | `feat: add webmail message view screen` |
| F5 | Написание и черновики | `feat: add webmail compose screen` |
| F6 | Страница фильтров и сборка | `feat: add webmail filters screen` |

## Общий контракт

Каждая задача опирается на имена ниже и добавляет только то, что её собственный файл перечисляет в «Produces».

```rust
// webmail/src/config.rs (T2)
pub enum ConfigError { Missing(&'static str), Invalid { name: &'static str, value: String }, Io(io::Error) }
pub enum TlsMode { StartTls, Implicit }
pub struct Endpoint { pub address: String, pub tls: TlsMode }
pub struct Timeouts { pub connect: Duration, pub read: Duration, pub write: Duration }
pub struct Config {
    pub bind: SocketAddr,
    pub imap: Endpoint,
    pub smtp: Endpoint,
    pub sieve: Endpoint,
    pub server_name: String,
    pub ca_der: Vec<Vec<u8>>,
    pub static_dir: PathBuf,
    pub session_ttl: Duration,
    pub max_body_bytes: usize,
    pub timeouts: Timeouts,
}
pub fn from_lookup<S, R>(lookup: S, read_ca: R) -> Result<Config, ConfigError>
where S: Fn(&str) -> Option<String>, R: Fn(&Path) -> io::Result<Vec<u8>>;
pub fn from_env() -> Result<Config, ConfigError>;

// webmail/src/net.rs (T3)
pub struct TlsConfig { pub ca_der: Vec<Vec<u8>>, pub server_name: String }
pub enum Stream { Plain(TcpStream), Tls(Box<StreamOwned<ClientConnection, TcpStream>>) }
pub fn connect(address: &str, timeouts: Timeouts) -> io::Result<TcpStream>;
pub fn upgrade(stream: TcpStream, tls: &TlsConfig) -> io::Result<Stream>;
pub fn implicit(stream: TcpStream, tls: &TlsConfig) -> io::Result<Stream>;

// webmail/src/imap/mod.rs (T4)
pub enum Status { Ok, No, Bad }
pub enum ImapError { Io(io::Error), Rejected { status: Status, text: String }, Protocol(String) }
pub enum Untagged { Line(String), Literal(Vec<u8>) }
pub struct Response { pub untagged: Vec<Untagged>, pub text: String }
pub struct Client { /* private fields */ }
impl Client {
    pub fn connect(endpoint: &Endpoint, tls: &TlsConfig, timeouts: Timeouts) -> Result<Self, ImapError>;
    pub fn from_stream(stream: BufReader<Stream>, starttls: Option<&TlsConfig>) -> Result<Self, ImapError>;
    pub fn login(&mut self, account: &str, password: &[u8]) -> Result<(), ImapError>;
    pub fn capability(&self) -> &BTreeSet<String>;
    pub fn execute(&mut self, command: &str) -> Result<Response, ImapError>;
    pub fn logout(&mut self) -> Result<(), ImapError>;
}

// webmail/src/imap/item.rs (T5)
pub enum Item { Atom(String), Text(String), Bytes(Vec<u8>), List(Vec<Item>), Nil }
pub fn parse_items(line: &str, literals: &mut VecDeque<Vec<u8>>) -> Result<Vec<Item>, ImapError>;

// webmail/src/imap/fetch.rs (T5)
pub struct Address { pub name: String, pub mailbox: String, pub host: String }
pub struct Envelope {
    pub date: String, pub subject: String, pub from: Vec<Address>, pub to: Vec<Address>,
    pub cc: Vec<Address>, pub bcc: Vec<Address>, pub in_reply_to: String, pub message_id: String,
}
pub struct MessageSummary { pub uid: u32, pub flags: Vec<String>, pub envelope: Envelope, pub has_attachment: bool }
pub fn parse_summary(items: &[Item]) -> Result<MessageSummary, ImapError>;
pub fn body_bytes(untagged: &[Untagged]) -> Option<Vec<u8>>;

// webmail/src/imap/mailbox.rs (T6)
pub struct Mailbox { pub name: String, pub attributes: Vec<String>, pub messages: Option<u32>, pub unseen: Option<u32> }
pub struct Selected { pub exists: u32, pub uidvalidity: u32, pub uidnext: u32 }
impl Client {
    pub fn list_mailboxes(&mut self) -> Result<Vec<Mailbox>, ImapError>;
    pub fn select_readonly(&mut self, mailbox: &str) -> Result<Selected, ImapError>;
    pub fn select(&mut self, mailbox: &str) -> Result<Selected, ImapError>;
}

// webmail/src/imap/message.rs (T7, T8)
pub struct SearchPage { pub uids: Vec<u32>, pub total: u32 }
impl Client {
    pub fn search_uids(&mut self, criteria: &str, skip: u32, count: u32) -> Result<SearchPage, ImapError>;
    pub fn fetch_summaries(&mut self, uids: &[u32]) -> Result<Vec<MessageSummary>, ImapError>;
    pub fn fetch_message(&mut self, uid: u32) -> Result<Vec<u8>, ImapError>;
    pub fn store_flags(&mut self, uid: u32, add: &[String], remove: &[String]) -> Result<(), ImapError>;
    pub fn move_message(&mut self, uid: u32, destination: &str) -> Result<(), ImapError>;
    pub fn append(&mut self, mailbox: &str, flags: &[String], message: &[u8]) -> Result<u32, ImapError>;
    pub fn expunge_message(&mut self, uid: u32) -> Result<(), ImapError>;
}

// webmail/src/smtp.rs (T9)
pub enum SmtpError { Io(io::Error), Rejected { code: u16, text: String }, Protocol(String) }
pub struct SmtpClient { /* private fields */ }
impl SmtpClient {
    pub fn connect(endpoint: &Endpoint, tls: &TlsConfig, timeouts: Timeouts, helo: &str) -> Result<Self, SmtpError>;
    pub fn from_stream(reader: BufReader<Stream>, starttls: Option<&TlsConfig>, helo: &str) -> Result<Self, SmtpError>;
    pub fn authenticate(&mut self, account: &str, password: &[u8]) -> Result<(), SmtpError>;
    pub fn send(&mut self, sender: &str, recipients: &[String], message: &[u8]) -> Result<(), SmtpError>;
    pub fn quit(&mut self) -> Result<(), SmtpError>;
}

// webmail/src/sieve.rs (T10)
pub enum SieveError { Io(io::Error), Rejected(String), Protocol(String) }
pub struct SieveScript { pub name: String, pub active: bool }
pub struct SieveClient { /* private fields */ }
impl SieveClient {
    pub fn connect(endpoint: &Endpoint, tls: &TlsConfig, timeouts: Timeouts) -> Result<Self, SieveError>;
    pub fn from_stream(reader: BufReader<Stream>, starttls: Option<&TlsConfig>) -> Result<Self, SieveError>;
    pub fn authenticate(&mut self, account: &str, password: &[u8]) -> Result<(), SieveError>;
    pub fn list_scripts(&mut self) -> Result<Vec<SieveScript>, SieveError>;
    pub fn get_script(&mut self, name: &str) -> Result<String, SieveError>;
    pub fn logout(&mut self) -> Result<(), SieveError>;
}

// webmail/src/mime_view.rs (T11)
pub enum ViewError { Parse(&'static str) }
pub struct Attachment { pub section: String, pub filename: String, pub media_type: String, pub size: Option<u64> }
pub struct MessageView {
    pub headers: Vec<(String, String)>, pub from: String, pub to: String, pub cc: String,
    pub subject: String, pub date: String, pub text: Option<String>, pub html: Option<String>,
    pub attachments: Vec<Attachment>,
}
pub fn build(raw: &[u8]) -> Result<MessageView, ViewError>;
pub fn attachment_body(raw: &[u8], section: &str) -> Result<Option<Vec<u8>>, ViewError>;

// webmail/src/compose.rs (T12)
pub enum ComposeError { NoRecipients, InvalidHeader(&'static str) }
pub struct OutgoingAttachment { pub filename: String, pub media_type: String, pub bytes: Vec<u8> }
pub struct Outgoing {
    pub from: String, pub to: Vec<String>, pub cc: Vec<String>, pub bcc: Vec<String>,
    pub subject: String, pub text: String, pub in_reply_to: Option<String>,
    pub references: Vec<String>, pub attachments: Vec<OutgoingAttachment>,
}
pub fn build(outgoing: &Outgoing, boundary_seed: &str) -> Result<Vec<u8>, ComposeError>;
pub fn build_draft(outgoing: &Outgoing, boundary_seed: &str) -> Result<Vec<u8>, ComposeError>;

// webmail/src/error.rs (T14)
pub enum ApiError { BadRequest(String), Unauthorized, Forbidden, NotFound, PayloadTooLarge, BadGateway(String), GatewayTimeout }
impl IntoResponse for ApiError // {"error": {"code": "...", "message": "..."}}

// webmail/src/session.rs (T13)
pub struct SessionId(String);
impl SessionId {
    pub fn generate() -> io::Result<SessionId>;
    pub fn parse(text: &str) -> Option<SessionId>;
    pub fn as_str(&self) -> &str;
}
pub struct Session { pub account: String, pub password: Vec<u8>, pub expires_at: Instant, pub imap: Mutex<Option<Client>>, pub imap_turn: tokio::sync::Mutex<()> }
pub struct SessionStore { /* Mutex<HashMap<SessionId, Entry>>, Entry { session: Arc<Session>, expires_at: Instant } */ }
impl SessionStore {
    pub fn new(ttl: Duration) -> Self;
    pub fn insert(&self, account: String, password: Vec<u8>) -> io::Result<SessionId>;
    pub fn sweep(&self);
    pub fn get(&self, id: &SessionId) -> Option<Arc<Session>>;
    pub fn remove(&self, id: &SessionId);
    pub fn touch(&self, id: &SessionId);
}

// webmail/src/api/mod.rs (T14)
#[derive(Clone)]
pub struct AppState { pub config: Arc<Config>, pub sessions: Arc<SessionStore> }
pub fn router(state: AppState) -> Router;

// webmail/src/api/auth.rs (T15)
pub const COOKIE_NAME: &str = "lk_session";
pub struct Auth(pub Arc<Session>);
pub fn session_id(headers: &HeaderMap) -> Option<SessionId>;
pub fn cookie_text(value: &str, max_age: u64, secure: bool) -> String;
pub fn is_https(headers: &HeaderMap) -> bool;
pub fn routes() -> Router<AppState>;

// webmail/src/api/upstream.rs (T15)
pub async fn with_client<T: Send + 'static>(
    state: &AppState, session: &Arc<Session>,
    command: impl FnMut(&mut Client) -> Result<T, ImapError> + Send + 'static,
) -> Result<T, ApiError>;
pub fn connect_and_login(config: &Config, account: &str, password: &[u8]) -> Result<Client, ApiError>;
pub fn connect_error(error: ImapError) -> ApiError;
pub fn login_error(error: ImapError) -> ApiError;
pub fn map_imap_error(error: ImapError) -> ApiError;
pub fn tls_of(config: &Config) -> TlsConfig;
pub fn blocking_failed(error: tokio::task::JoinError) -> ApiError;

// webmail/src/api/origin.rs (T15)
pub async fn check(request: Request, next: Next) -> Response;
```

Переменные конфигурации: `WEBMAIL_BIND`, `WEBMAIL_IMAP_ADDR`, `WEBMAIL_IMAP_TLS`, `WEBMAIL_SMTP_ADDR`, `WEBMAIL_SMTP_TLS`, `WEBMAIL_SIEVE_ADDR`, `WEBMAIL_SIEVE_TLS`, `WEBMAIL_SERVER_NAME`, `WEBMAIL_CA_PATH`, `WEBMAIL_STATIC_DIR`, `WEBMAIL_SESSION_TTL_SECS`, `WEBMAIL_MAX_BODY_BYTES`. Значения по умолчанию: bind `127.0.0.1:8080`, IMAP `127.0.0.1:143` с `starttls`, SMTP `127.0.0.1:25` с `starttls`, ManageSieve `127.0.0.1:4190` с `starttls`, таймауты подключения 10 с, чтения 60 с, записи 60 с, TTL сессии 28800 с, лимит тела 26214400 байт (25 МиБ, `MAX_MESSAGE_SIZE` сервера).

Поверхность JSON API (все пути под `/api`): `POST /session`, `DELETE /session`, `GET /session`, `GET /mailboxes`, `GET /mailboxes/{name}/messages`, `GET /mailboxes/{name}/messages/{uid}`, `GET /mailboxes/{name}/messages/{uid}/parts/{section}`, `POST /mailboxes/{name}/messages/{uid}/flags`, `POST /mailboxes/{name}/messages/{uid}/move`, `DELETE /mailboxes/{name}/messages/{uid}`, `POST /messages`, `POST /drafts`, `PUT /drafts/{mailbox}/{uid}`, `DELETE /drafts/{mailbox}/{uid}`, `GET /filters`. Вложения передаются как base64 внутри JSON; лимит тела обеспечивает маршрутизатор.

Замечания к контракту:

- `search_uids(criteria, skip, count)` отправляет `UID SEARCH RETURN (PARTIAL -<skip+count>:-<skip+1> COUNT) <criteria>`: сервер принимает `RETURN` перед критериями. `skip` считается от самого нового письма, поэтому страница 1 при `skip = 0` - это `count` самых новых писем. `SearchPage.total` - поле `COUNT` ответа ESEARCH, оно и есть источник поля JSON `total`.
- Cookie сессии называется `lk_session` (`api::auth::COOKIE_NAME`), а `SessionId::parse` принимает ровно 64 шестнадцатеричные цифры. Каждый обработчик, кроме `create_session` и `delete_session`, берёт сессию из экстрактора `Auth` и выполняет команды IMAP через `api::upstream::with_client`; `create_session` открывает соединение сам через `connect_and_login`, а `delete_session` читает cookie через `session_id` и закрывает сессию напрямую.
- У черновика может не быть получателей: `compose::build_draft` - та же сборка, что `compose::build`, но без проверки получателей, и обработчики черновиков T18 вызывают `send::prepare_message` с `require_recipients = false`.
- Неизвестный UID в эндпоинтах письма и вложения даёт 404: обработчики проверяют `fetch_summaries(&[uid])` до чтения тела, а неизвестная секция вложения даёт 404 до декодирования, потому что список секций берётся из разобранного MIME-дерева.
- Поле `flags` в JSON одного письма приходит из `fetch_summaries(&[uid])`; эндпоинт письма вызывает `fetch_summaries` для этого UID и `fetch_message` для тела.
- Эндпоинт вложения читает письмо целиком через `fetch_message` и декодирует часть локально через `mime_view::attachment_body`; метода `fetch_part` у клиента нет.
- Поле JSON `date` - это сырой заголовок `Date`, а в списке сырая дата ENVELOPE, в форме RFC 5322. На сервере она не переводится; фронтенд разбирает её через `new Date(...)`.

## Формы JSON

Имена полей входят в контракт между задачами серверной части и задачами фронтенда; обе стороны используют ровно эти имена. Список упорядочен от новых к старым (UID по убыванию). Размер страницы 50.

```text
POST   /api/session                 {"account": "alice@litterkeep.test", "password": "..."}
                                   -> 200 {"account": "alice@litterkeep.test"} + Set-Cookie; 401 on bad credentials
GET    /api/session                 -> 200 {"account": "alice@litterkeep.test"} | 401
DELETE /api/session                 -> 204
GET    /api/mailboxes               -> {"mailboxes": [{"name": "INBOX", "attributes": ["\\Inbox"], "messages": 12, "unseen": 3}]}
GET    /api/mailboxes/{name}/messages?page=1&query=
                                   -> {"mailbox": "INBOX", "page": 1, "pageSize": 50, "total": 12,
                                       "messages": [{"uid": 12, "from": "peer@litterkeep.test", "to": "alice@litterkeep.test",
                                                     "subject": "...", "date": "Sat, 20 Dec 2026 14:05:00 +0300", "flags": ["\\Seen"],
                                                     "hasAttachment": false}]}
GET    /api/mailboxes/{name}/messages/{uid}
                                   -> {"uid": 12, "headers": [{"name": "from", "value": "..."}], "from": "...", "to": "...",
                                       "cc": "", "subject": "...", "date": "Sat, 20 Dec 2026 14:05:00 +0300", "text": "...", "html": "<html>...",
                                       "flags": ["\\Seen"],
                                       "attachments": [{"section": "2", "filename": "a.pdf", "mediaType": "application/pdf", "size": 1024}]}
GET    /api/mailboxes/{name}/messages/{uid}/parts/{section}
                                   -> bytes with Content-Type of the part, Content-Disposition: attachment; filename="...",
                                      X-Content-Type-Options: nosniff
POST   /api/mailboxes/{name}/messages/{uid}/flags   {"add": ["\\Seen"], "remove": ["\\Flagged"]} -> 204
POST   /api/mailboxes/{name}/messages/{uid}/move    {"destination": "Archive"}                       -> 204
DELETE /api/mailboxes/{name}/messages/{uid}                                                          -> 204
POST   /api/messages                {"to": ["..."], "cc": [], "bcc": [], "subject": "...", "text": "...",
                                      "inReplyTo": null, "references": [],
                                      "attachments": [{"filename": "a.pdf", "mediaType": "application/pdf", "content": "<base64>"}]}
                                   -> 201 {"sentUid": 5}
POST   /api/drafts                 same body as POST /api/messages -> 201 {"mailbox": "Drafts", "uid": 7}
PUT    /api/drafts/{mailbox}/{uid} same body as POST /api/messages -> 200 {"mailbox": "Drafts", "uid": 8}
DELETE /api/drafts/{mailbox}/{uid}                                -> 204
GET    /api/filters                -> {"scripts": [{"name": "main", "active": true}],
                                       "active": {"name": "main", "source": "..."}} | {"scripts": [], "active": null}
```

Тело ошибки: `{"error": {"code": "unauthorized", "message": "..."}}` с кодами `bad_request` (400), `unauthorized` (401), `forbidden` (403), `not_found` (404), `payload_too_large` (413), `bad_gateway` (502), `gateway_timeout` (504).

## Факты о сервере, на которые опирается план

- Строка capability IMAP (`src/reactor/imap_capability.rs:29`): `IMAP4rev1 [IMAP4rev2] IDLE UIDPLUS SPECIAL-USE QUOTA METADATA LIST-EXTENDED LIST-STATUS LITERAL+ MULTIAPPEND BINARY ID MOVE NAMESPACE UNSELECT ENABLE ESEARCH SEARCHRES PARTIAL UTF8=ACCEPT|UTF8=ONLY APPENDLIMIT=26214400 AUTH=PLAIN SASL-IR`. `SORT`, `THREAD` и `CONDSTORE` не рекламируются.
- `LOGIN` принимается; рекламируется `AUTHENTICATE PLAIN` с начальным ответом.
- `ENABLE` до входа отклоняется ответом `NO authenticate first` (`src/reactor/imap_enable.rs:15`), поэтому клиент отправляет сначала `AUTHENTICATE PLAIN <base64>` с начальным ответом, а `ENABLE UTF8=ACCEPT` после него.
- Ответы ESEARCH выглядят как `* ESEARCH (TAG "A1") UID ALL 2,4 COUNT 2`, а с `RETURN (PARTIAL n:m)` несут `PARTIAL (...)` вместо `ALL` (`src/reactor/imap_search_response.rs:70-72`). Форма, которую использует план: `* ESEARCH (TAG "W2") UID PARTIAL (-50:-1 10,11,12) COUNT 3`.
- Команда поиска: `UID SEARCH RETURN (PARTIAL -<skip+count>:-<skip+1> COUNT) <criteria>`. Порядок `UID SEARCH <criteria> RETURN (...)` сервер не разбирает.
- LIST отправляется как `LIST "" "*" RETURN (SPECIAL-USE STATUS (MESSAGES UNSEEN))`; на плоскую форму `RETURN (STATUS MESSAGES UNSEEN)` сервер отвечает `BAD`. Ответ: `* LIST (attrs) "/" "name"`, затем `* STATUS "name" (MESSAGES n UNSEEN n)` (`src/reactor/imap_list_status.rs:18`). INBOX не несёт атрибута special-use на проводе (`src/special_use.rs:28`), клиент добавляет `\Inbox`.
- `EXAMINE` и `SELECT` отвечают `* FLAGS (...)`, `* n EXISTS`, `* n RECENT`, `* OK [UIDVALIDITY n] ...`, `* OK [UIDNEXT n] ...` и тегированным `OK [READ-ONLY]` или `OK [READ-WRITE]`.
- `UID FETCH` отвечает `* n FETCH (... UID n ...)`; литерал приходит как `BODY[] {n}`, за которым идут n байт.
- APPEND отвечает `{tag} OK [APPENDUID {uidvalidity} {uid}] APPEND completed` или `NO [TRYCREATE]` (`src/reactor/completion.rs:97`).
- Отправка SMTP рекламирует `PIPELINING CHUNKING BINARYMIME ENHANCEDSTATUSCODES AUTH PLAIN 8BITMIME SMTPUTF8 DSN`; `AUTH` появляется только после TLS (`src/reactor/smtp_greeting.rs:64`).
- ManageSieve: приветствие перечисляет `"SASL" "PLAIN ..."` после TLS; `LISTSCRIPTS` отвечает строками `"name" ACTIVE` и `OK "list completed"`; `GETSCRIPT` отвечает литералом и `OK` (`src/managesieve/session.rs:146`, `src/reactor/managesieve_completion.rs:117-123`).

## Проверка

В каждой задаче, из корня репозитория:

```powershell
cargo fmt --all
cargo fmt --all -- --check
cargo clippy --locked -p litterkeep-webmail --all-targets -- -D warnings
cargo test --locked -p litterkeep-webmail --lib
```

У корневого пакета свой набор проверок (`cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked --lib`), он выполняется в T1, T12, T20 и T21, потому что эти задачи трогают общие файлы: T12 публикует два кодировщика корневого пакета вместо их копирования. Живые проверки выполняются в `rust:1.97-bookworm`.

## Что план не покрывает

- Редактирование фильтров, архив и `zipdownload`, настройки и адресную книгу, создание папок и подписку: следующие подпроекты.
- Push-обновления через `IDLE`: первая версия опрашивает сервер раз в минуту.
- Мобильные клиенты и приложение Litterkeep.
