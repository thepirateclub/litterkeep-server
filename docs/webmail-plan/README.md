# Webmail v1 Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Build the first version of the project's own webmail: a separate Rust service that talks to the mail server over IMAP, SMTP and ManageSieve and serves a React single-page application.

**Architecture:** A separate package `webmail/` in the cargo workspace. `axum` on `tokio` serves a JSON API and the static frontend; blocking protocol clients (IMAP, SMTP, ManageSieve) and the MIME parsers run in `spawn_blocking`. The service never opens the Store. One IMAP connection per session is kept and reused; SMTP and ManageSieve connect per request. The frontend is a separate Vite project in `webmail-ui/`.

**Tech Stack:** Rust 1.97 (edition 2024), `axum`, `tokio`, `serde`, `serde_json`, `rustls` 0.23.45 (the version already in the lockfile), the library target of the root package for `mime`, `sasl` and TLS primitives; React, TypeScript, Vite, Bootstrap 5.3.3, Bootstrap Icons 1.11.3.

The design this plan implements is [webmail-design.md](../webmail-design.md); the decisions behind it are in [webmail-open-questions.md](../webmail-open-questions.md).

## Global Constraints

- Rust edition 2024, `rust-version = "1.97"`; `unsafe_code = "deny"`, clippy `all = "warn"`, CI runs with `-D warnings`.
- No `unwrap`, no `unsafe`, no bypasses of checks anywhere in the new code.
- No source file longer than 500 lines; tests live in separate `*_tests.rs` files wired with `#[cfg(test)] #[path = "..."]`.
- DDD, KISS, DRY; strategy objects instead of inheritance; no tight coupling between components.
- The root package keeps its dependency allowlist (`argon2`, `rustls`, `ring`, dev `rcgen`). New dependencies live only in `webmail/Cargo.toml`: `axum`, `tokio`, `serde`, `serde_json`, `rustls`, `ring` (`ring` gives `SystemRandom` for session identifiers in T13). No dev-dependency beyond `tower` is added.
- One commit per accepted task, Conventional Commits in English without a scope; no push without a direct request.
- Documentation is paired: an English file and its Russian copy under `docs/ru/`. No em dash (U+2014) in new or changed texts. `README.md` and `README.ru.md` stay at exactly 500 lines and are not touched.
- Tests must not replace the process environment: `std::env::set_var` is unsafe in edition 2024. Configuration is read through a lookup function that tests feed with a map.
- Windows is used for build, `fmt`, `clippy` and unit tests. Everything that needs a live server runs in the container `rust:1.97-bookworm`.
- Temporary files and stands are removed after a check; their names are unique.
- Inside code snippets, identifiers are English and doc comments are Russian, as in the existing sources.

## Task files

One file per task. T4 and T5 are split in two halves each: read both halves of a task before starting it.

| File | Task | Deliverable |
|---|---|---|
| [T01-package.md](T01-package.md) | T1 | workspace member and health endpoint |
| [T02-config.md](T02-config.md) | T2 | configuration |
| [T03-network.md](T03-network.md) | T3 | network layer |
| [T04a-imap-tests.md](T04a-imap-tests.md) + [T04b-imap-client.md](T04b-imap-client.md) | T4 | IMAP connection and authentication |
| [T05a-imap-parser-tests.md](T05a-imap-parser-tests.md) + [T05b-imap-fetch.md](T05b-imap-fetch.md) | T5 | IMAP item parser and FETCH interpreter |
| [T06-imap-mailbox.md](T06-imap-mailbox.md) | T6 | IMAP mailbox commands |
| [T07-imap-read.md](T07-imap-read.md) | T7 | IMAP read commands |
| [T08-imap-write.md](T08-imap-write.md) | T8 | IMAP write commands |
| [T09-smtp.md](T09-smtp.md) | T9 | SMTP submission client |
| [T10-sieve.md](T10-sieve.md) | T10 | ManageSieve read-only client |
| [T11-message-view.md](T11-message-view.md) | T11 | message view |
| [T12-compose.md](T12-compose.md) | T12 | outgoing message assembly |
| [T13-sessions.md](T13-sessions.md) | T13 | sessions and cookies |
| [T14-http.md](T14-http.md) | T14 | HTTP layer |
| [T15-auth.md](T15-auth.md) | T15 | auth endpoints and shared upstream helpers |
| [T16-mailbox-list.md](T16-mailbox-list.md) | T16 | mailbox and message list endpoints |
| [T17-message.md](T17-message.md) | T17 | message and attachment endpoints |
| [T18-api-write.md](T18-api-write.md) | T18 | send, drafts, flags, move, delete, filters |
| [T19-stand.md](T19-stand.md) | T19 | container image and compose stand |
| [T20-acceptance.md](T20-acceptance.md) | T20 | black-box acceptance |
| [T21-docs.md](T21-docs.md) | T21 | documentation |
| [F1-scaffold.md](F1-scaffold.md) | F1 | frontend scaffold |
| [F2-login.md](F2-login.md) | F2 | login screen |
| [F3-list.md](F3-list.md) | F3 | mailboxes and message list |
| [F4-message.md](F4-message.md) | F4 | message view |
| [F5-compose.md](F5-compose.md) | F5 | compose and drafts |
| [F6-filters.md](F6-filters.md) | F6 | filters page and build |

Tasks T1-T21 produce a working service that can be checked with `curl` and the black-box script. Tasks F1-F6 produce the interface on top of the same JSON API and start after T18. T19 builds the image with the `webmail-ui` stage, so F1 must be finished before T19; T20 runs against the stand of T19 and the API of T18.

## Task map

| Task | Name | Commit message |
|---|---|---|
| T1 | Workspace and package skeleton | `feat: add webmail package skeleton with health endpoint` |
| T2 | Configuration | `feat: add webmail configuration` |
| T3 | Network layer | `feat: add webmail network layer` |
| T4 | IMAP connection and authentication | `feat: add webmail imap connection and login` |
| T5 | IMAP item parser and FETCH interpreter | `feat: add webmail imap response parser` |
| T6 | IMAP mailbox commands | `feat: add webmail imap mailbox commands` |
| T7 | IMAP read commands | `feat: add webmail imap read commands` |
| T8 | IMAP write commands | `feat: add webmail imap write commands` |
| T9 | SMTP submission client | `feat: add webmail smtp submission client` |
| T10 | ManageSieve read-only client | `feat: add webmail managesieve client` |
| T11 | Message view | `feat: add webmail message view` |
| T12 | Outgoing message assembly | `feat: add webmail outgoing message builder` |
| T13 | Sessions and cookies | `feat: add webmail sessions` |
| T14 | HTTP layer | `feat: add webmail http layer` |
| T15 | Auth endpoints | `feat: add webmail auth endpoints` |
| T16 | Mailbox and message list endpoints | `feat: add webmail mailbox and list endpoints` |
| T17 | Message and attachment endpoints | `feat: add webmail message endpoints` |
| T18 | Send, drafts, flags, filters endpoints | `feat: add webmail write endpoints` |
| T19 | Container image and compose stand | `chore: add webmail image and compose stand` |
| T20 | Black-box acceptance | `test: add webmail acceptance script` |
| T21 | Documentation | `docs: describe webmail service` |
| F1 | Frontend scaffold | `feat: add webmail frontend scaffold` |
| F2 | Login screen | `feat: add webmail login screen` |
| F3 | Mailboxes and message list | `feat: add webmail message list` |
| F4 | Message view | `feat: add webmail message view screen` |
| F5 | Compose and drafts | `feat: add webmail compose screen` |
| F6 | Filters page and build | `feat: add webmail filters screen` |

## Shared contract

Every task relies on the names below and adds only what its own file lists under "Produces".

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

Configuration variables: `WEBMAIL_BIND`, `WEBMAIL_IMAP_ADDR`, `WEBMAIL_IMAP_TLS`, `WEBMAIL_SMTP_ADDR`, `WEBMAIL_SMTP_TLS`, `WEBMAIL_SIEVE_ADDR`, `WEBMAIL_SIEVE_TLS`, `WEBMAIL_SERVER_NAME`, `WEBMAIL_CA_PATH`, `WEBMAIL_STATIC_DIR`, `WEBMAIL_SESSION_TTL_SECS`, `WEBMAIL_MAX_BODY_BYTES`. Defaults: bind `127.0.0.1:8080`, IMAP `127.0.0.1:143` with `starttls`, SMTP `127.0.0.1:25` with `starttls`, ManageSieve `127.0.0.1:4190` with `starttls`, timeouts connect 10 s, read 60 s, write 60 s, session TTL 28800 s, body limit 26214400 bytes (25 MiB, the server's `MAX_MESSAGE_SIZE`).

JSON API surface (all paths under `/api`): `POST /session`, `DELETE /session`, `GET /session`, `GET /mailboxes`, `GET /mailboxes/{name}/messages`, `GET /mailboxes/{name}/messages/{uid}`, `GET /mailboxes/{name}/messages/{uid}/parts/{section}`, `POST /mailboxes/{name}/messages/{uid}/flags`, `POST /mailboxes/{name}/messages/{uid}/move`, `DELETE /mailboxes/{name}/messages/{uid}`, `POST /messages`, `POST /drafts`, `PUT /drafts/{mailbox}/{uid}`, `DELETE /drafts/{mailbox}/{uid}`, `GET /filters`. Attachments are sent as base64 inside JSON; the body limit is enforced by the router.

Contract notes:

- `search_uids(criteria, skip, count)` sends `UID SEARCH RETURN (PARTIAL -<skip+count>:-<skip+1> COUNT) <criteria>`: the server takes `RETURN` before the criteria. `skip` counts from the newest message, so page 1 with `skip = 0` is the newest `count` messages. `SearchPage.total` is the `COUNT` field of the ESEARCH answer and is the source of the JSON field `total`.
- The session cookie is `lk_session` (`api::auth::COOKIE_NAME`), and `SessionId::parse` accepts exactly 64 hex digits. Every handler except `create_session` and `delete_session` takes the session from the `Auth` extractor and runs IMAP commands through `api::upstream::with_client`; `create_session` opens the connection itself through `connect_and_login`, and `delete_session` reads the cookie through `session_id` and closes the session directly.
- A draft may have no recipients: `compose::build_draft` is the assembly of `compose::build` without the recipient check, and the draft handlers of T18 call `send::prepare_message` with `require_recipients = false`.
- An unknown UID in the message and attachment endpoints gives 404: the handlers check `fetch_summaries(&[uid])` before fetching the body, and an unknown attachment section gives 404 before decoding, because the section list comes from the parsed MIME tree.
- The `flags` field of the single message JSON comes from `fetch_summaries(&[uid])`; the message endpoint calls `fetch_summaries` for that UID and `fetch_message` for the body.
- The attachment endpoint reads the whole message with `fetch_message` and decodes the part locally with `mime_view::attachment_body`; the client has no `fetch_part`.
- The JSON field `date` is the raw `Date` header, or the raw ENVELOPE date in the list, in RFC 5322 form. It is not converted on the server; the frontend parses it with `new Date(...)`.

## JSON shapes

Field names are part of the contract between the backend tasks and the frontend tasks; both sides use exactly these names. The list is ordered newest first (UID descending). Page size is 50.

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

Error body: `{"error": {"code": "unauthorized", "message": "..."}}` with codes `bad_request` (400), `unauthorized` (401), `forbidden` (403), `not_found` (404), `payload_too_large` (413), `bad_gateway` (502), `gateway_timeout` (504).

## Server facts the plan relies on

- IMAP capability line (`src/reactor/imap_capability.rs:29`): `IMAP4rev1 [IMAP4rev2] IDLE UIDPLUS SPECIAL-USE QUOTA METADATA LIST-EXTENDED LIST-STATUS LITERAL+ MULTIAPPEND BINARY ID MOVE NAMESPACE UNSELECT ENABLE ESEARCH SEARCHRES PARTIAL UTF8=ACCEPT|UTF8=ONLY APPENDLIMIT=26214400 AUTH=PLAIN SASL-IR`. `SORT`, `THREAD` and `CONDSTORE` are not advertised.
- `LOGIN` is accepted; `AUTHENTICATE PLAIN` with an initial response is advertised.
- `ENABLE` before login is refused with `NO authenticate first` (`src/reactor/imap_enable.rs:15`), so the client sends `AUTHENTICATE PLAIN <base64>` with an initial response first and `ENABLE UTF8=ACCEPT` after it.
- ESEARCH answers look like `* ESEARCH (TAG "A1") UID ALL 2,4 COUNT 2` and, with `RETURN (PARTIAL n:m)`, carry `PARTIAL (...)` instead of `ALL` (`src/reactor/imap_search_response.rs:70-72`). The form used by the plan is `* ESEARCH (TAG "W2") UID PARTIAL (-50:-1 10,11,12) COUNT 3`.
- The search command is `UID SEARCH RETURN (PARTIAL -<skip+count>:-<skip+1> COUNT) <criteria>`. The order `UID SEARCH <criteria> RETURN (...)` is not parsed by the server.
- LIST is sent as `LIST "" "*" RETURN (SPECIAL-USE STATUS (MESSAGES UNSEEN))`; the flat form `RETURN (STATUS MESSAGES UNSEEN)` is answered with `BAD`. The answer is `* LIST (attrs) "/" "name"` followed by `* STATUS "name" (MESSAGES n UNSEEN n)` (`src/reactor/imap_list_status.rs:18`). INBOX carries no special-use attribute on the wire (`src/special_use.rs:28`), the client adds `\Inbox`.
- `EXAMINE` and `SELECT` answer `* FLAGS (...)`, `* n EXISTS`, `* n RECENT`, `* OK [UIDVALIDITY n] ...`, `* OK [UIDNEXT n] ...` and a tagged `OK [READ-ONLY]` or `OK [READ-WRITE]`.
- `UID FETCH` answers `* n FETCH (... UID n ...)`; a literal part arrives as `BODY[] {n}` followed by n bytes.
- APPEND answers `{tag} OK [APPENDUID {uidvalidity} {uid}] APPEND completed` or `NO [TRYCREATE]` (`src/reactor/completion.rs:97`).
- SMTP submission advertises `PIPELINING CHUNKING BINARYMIME ENHANCEDSTATUSCODES AUTH PLAIN 8BITMIME SMTPUTF8 DSN`; `AUTH` appears only after TLS (`src/reactor/smtp_greeting.rs:64`).
- ManageSieve: the greeting lists `"SASL" "PLAIN ..."` after TLS; `LISTSCRIPTS` answers `"name" ACTIVE` lines and `OK "list completed"`; `GETSCRIPT` answers a literal and `OK` (`src/managesieve/session.rs:146`, `src/reactor/managesieve_completion.rs:117-123`).

## Verification

Per task, from the repository root:

```powershell
cargo fmt --all
cargo fmt --all -- --check
cargo clippy --locked -p litterkeep-webmail --all-targets -- -D warnings
cargo test --locked -p litterkeep-webmail --lib
```

The root package keeps its own gate (`cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked --lib`) and is run in T1, T12, T20 and T21 because those tasks touch shared files: T12 publishes two encoders of the root package instead of copying them. Live checks run in `rust:1.97-bookworm`.

## What this plan does not cover

- Filter editing, archive and `zipdownload`, settings and address book, folder creation and subscription: later sub-projects.
- `IDLE` push updates: the first version polls once a minute.
- Mobile clients and the Litterkeep application.
