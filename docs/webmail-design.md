# Webmail design

> **About this document.** The approved design of the first version of the project's own webmail: scope, architecture, components, data flows, error handling, testing and the compose stand. The design was approved section by section and is implemented by the `webmail/` package and the `webmail-ui/` frontend. Technical choices that need a separate decision are collected in [webmail-open-questions.md](webmail-open-questions.md).
>
> Documentation navigation - [docs/README.md](README.md), project status - [STATUS.md](../STATUS.md).

## Contents

- [Scope of the first version](#scope-of-the-first-version)
- [Architecture and boundaries](#architecture-and-boundaries)
- [Components](#components)
- [Data flows](#data-flows)
- [Errors and security](#errors-and-security)
- [Testing and acceptance](#testing-and-acceptance)
- [Stand](#stand)
- [Technical decisions](#technical-decisions)
- [What this document does not verify](#what-this-document-does-not-verify)

## Scope of the first version

In scope: login with account and password, mailbox list, message list with paging and search, reading a message with attachments, compose, reply and forward, drafts, sending with a copy in `Sent`, message operations (read flag, keyword flag, move, delete to `Trash`), a read-only filters page, logout.

Out of scope: filter editing, archive and `zipdownload`, settings and address book, creating and renaming mailboxes, mailbox subscription. These are the next sub-projects.

The filters page only reads in the first version: it lists the script sets and shows the active script. This keeps the ManageSieve check when the stand switches from Roundcube to the new service.

Sub-projects after the first version: filter editing, archive and `zipdownload`, settings and address book (new storage, the server has no CardDAV).

The final goal of the whole direction is full parity with Roundcube.

## Architecture and boundaries

The service is a separate process `litterkeep-webmail`. It talks to the server over three protocols and does nothing else. It never opens the Store, so no second writer appears. All three connections verify the server certificate and name against the CA bundle, as the Roundcube stand does.

| Protocol | Port | Protection | Used for |
|---|---|---|---|
| IMAP | 143 | STARTTLS | `LIST` with `SPECIAL-USE`, `STATUS`, `SELECT`, `UID FETCH`, `UID SEARCH`, `UID STORE`, `UID MOVE`, `APPEND` |
| SMTP | 25 in the stand, configurable (25, 465, 587) | STARTTLS or implicit TLS, `AUTH PLAIN` | sending with `AUTH PLAIN`; the assembled message is 7-bit `text/plain`, so `8BITMIME` and `SMTPUTF8` are not used |
| ManageSieve | 4190 | STARTTLS | `LISTSCRIPTS`, `GETSCRIPT` |

Server capabilities the design relies on (sources: `src/reactor/imap_capability.rs:29`, `src/reactor/smtp_greeting.rs:64`, `src/managesieve/command.rs:81-87`, `src/smtp/command.rs:97`):

- IMAP advertises `IMAP4rev1`, `IMAP4rev2` in the standard profile, `IDLE`, `UIDPLUS`, `SPECIAL-USE`, `QUOTA`, `METADATA`, `LIST-EXTENDED`, `LIST-STATUS`, `LITERAL+`, `MULTIAPPEND`, `BINARY`, `ID`, `MOVE`, `NAMESPACE`, `UNSELECT`, `ENABLE`, `ESEARCH`, `SEARCHRES`, `PARTIAL`, `APPENDLIMIT`, `AUTH=PLAIN` and `SASL-IR`.
- IMAP does not advertise `SORT`, `THREAD` or `CONDSTORE`. Consequences: the list is ordered by arrival (UID descending), there is no server-side sorting or threading, and a page is taken in two steps: `UID SEARCH ... RETURN (PARTIAL n:m)` gives the UID window, then one `UID FETCH` reads that window.
- SMTP submission advertises `PIPELINING`, `CHUNKING`, `BINARYMIME`, `ENHANCEDSTATUSCODES`, `AUTH PLAIN`, `8BITMIME`, `SMTPUTF8` and `DSN`. `AUTH` is advertised only after TLS.
- ManageSieve implements `LISTSCRIPTS`, `GETSCRIPT` and `SETACTIVE`; the first version uses the first two.
- The maximum message size is 25 MiB (`MAX_MESSAGE_SIZE`), and the same value is advertised as `APPENDLIMIT`.

Two IMAP profiles exist (`src/imap/profile.rs`): standard with `IMAP4rev2` and `UTF8=ACCEPT`, and strict with `UTF8=ONLY`. The client reads `CAPABILITY` and works with both; it does not send modified UTF-7 mailbox names.

Code placement: a separate package `webmail/` added as a workspace member, with a path dependency on the library target of the root package. It reuses `mime`, `imap`, `sasl` and the existing rustls client (`outbound_tls`, `tls`), which are `pub` modules of `src/lib.rs`. No existing file moves, so Decision D, option 1 in [code-audit.md](code-audit.md) still holds: the full split stays a separate stage. The existing IMAP client in `src/seed/imap_client.rs` is narrow and seed-only, so the webmail client is a new component that shares the TLS and parsing primitives.

HTTP stack and concurrency: `axum` on `tokio`. This is a new dependency tree (`axum`, `hyper`, `tokio`, `tower`, `http`, `bytes` and their transitive crates) and a deliberate exception: the allowlist of the mail server package stays `argon2`, `rustls` and `ring`, and the web dependencies live in the manifest of the webmail package. The service is a separate process with its own event loop and does not use the `poll(2)` reactor of the mail server. The protocol clients and the MIME parsers are blocking, so they run in the blocking pool of `tokio` (`spawn_blocking`), while the HTTP layer stays asynchronous. The full list of answers is in [webmail-open-questions.md](webmail-open-questions.md).

## Components

| Component | Responsibility | Depends on |
|---|---|---|
| `webmail/http` | `axum` router and handlers, static files, body limit | `axum`, `tokio` |
| `webmail/session` | cookie, lifetime, credentials for the session | `http` |
| `webmail/imap_client` | IMAP commands and response parsing | TLS client, `imap` |
| `webmail/smtp_client` | `EHLO`, `STARTTLS`, `AUTH PLAIN`, `MAIL`, `RCPT`, `DATA` | TLS client |
| `webmail/sieve_client` | `LISTSCRIPTS`, `GETSCRIPT` | TLS client |
| `webmail/mime_view` | message tree for the interface: headers, text, parts, attachments | `mime` |
| `webmail/api` | JSON endpoints, knows nothing about IMAP | all clients, `session` |
| frontend | SPA with a build step, talks only to the JSON API | none of the server code |

Domain types (message, mailbox, flag, draft) live apart from the protocol clients, so the API can be tested without a network. The three protocol clients are blocking and are called through `spawn_blocking`; the domain types carry no `tokio` types, so they can be tested without a runtime.

## Data flows

| Action | Request to the service | What the service does |
|---|---|---|
| Login | `POST /api/session` | IMAP connection and login; on success a session and a cookie `HttpOnly`, `SameSite=Strict`, and `Secure` when the request arrived over HTTPS |
| Mailboxes | `GET /api/mailboxes` | `LIST "" "*" RETURN (SPECIAL-USE)` with counters through `LIST-STATUS` |
| Message list | `GET /api/mailboxes/{name}/messages?page=N&query=...` | read-only `SELECT`, `UID SEARCH ... RETURN (PARTIAL n:m)` for the UID window of the page, then one `UID FETCH` over that window: `UID FLAGS ENVELOPE BODYSTRUCTURE` |
| Search | the same endpoint with `query` | `UID SEARCH` over subject, sender, recipient and body; result in UID order, no `SORT` |
| Message | `GET /api/mailboxes/{name}/messages/{uid}` | `UID FETCH` with `BODYSTRUCTURE` and `BODY.PEEK[]`, parsed by `mime_view` |
| Attachment | `GET /api/mailboxes/{name}/messages/{uid}/parts/{section}` | `UID FETCH` of the message, the part is decoded by `mime_view`, bytes with `Content-Disposition: attachment` |
| Send | `POST /api/messages` | MIME assembly, SMTP send, on success `APPEND` to `Sent` with the `\Seen` flag |
| Draft | `POST /api/drafts`, `PUT`, `DELETE` | `APPEND` to `Drafts`; `PUT` replaces the UID with a new `APPEND`, removes the old UID with `UID EXPUNGE` and returns the new UID |
| Flags | `POST /api/mailboxes/{name}/messages/{uid}/flags` | `UID STORE` |
| Move | `POST /api/mailboxes/{name}/messages/{uid}/move` | `UID MOVE` |
| Delete | `DELETE /api/mailboxes/{name}/messages/{uid}` | `UID MOVE` to `Trash`; from `Trash` the `\Deleted` flag and `UID EXPUNGE` of that UID |
| Filters | `GET /api/filters` | `LISTSCRIPTS` and `GETSCRIPT` of the active set |
| Logout | `DELETE /api/session` | `LOGOUT`, session removal |

Message bodies are not cached in the service: every request goes to the server. The list is refreshed by polling once a minute, without `IDLE`: for an HTTP interface `IDLE` needs a separate channel, and the gain is small in the first version.

The message body is assembled as `text/plain` in UTF-8 with `quoted-printable`, as Roundcube does with `force_7bit`. Sending then does not depend on whether the server advertises `8BITMIME` in a particular session.

## Errors and security

One error format: `{"error": {"code": "...", "message": "..."}}`.

| Code | When |
|---|---|
| 400 | invalid request parameters |
| 401 | no session or an expired session; a rejected login; a broken IMAP connection after the retry |
| 403 | the Origin header of a changing request does not match the service |
| 404 | no such mailbox or message |
| 413 | the assembled message (text plus decoded attachments) is larger than 25 MiB |
| 502 | the mail server could not be reached or answered with a protocol error |
| 504 | timeout |

- Timeouts are set for connect, read and write. The 25 MiB limit applies to the assembled message (text plus decoded attachments), the server's own maximum. Attachments travel base64-encoded inside the JSON body, and for attachments the assembled message is larger than the body that carries them because it adds line wrapping, MIME headers and boundaries, so the HTTP body limit equals the message limit. A text with many escaped characters (quotes, backslashes, control characters) can make the JSON body larger than the assembled message, in which case the transport layer answers 413 before the assembled-size check.
- Broken IMAP connection: the service reconnects once with the same credentials; if that fails it answers 401 and the interface shows the login screen. A command that timed out is not retried, because it may already be applied on the server; the request answers 504 and the connection is dropped.
- Sessions live in process memory: an expired session is dropped together with its IMAP connection when a new session is created, and parallel requests of one session use its single connection in turn. The number of concurrent webmail sessions is bounded by the server's `max_sessions_per_ip` (64 by default).
- The HTML part of a message is shown in an `<iframe sandbox>` without scripts and without access to the origin. External images are not loaded by default.
- Changing requests check the `Origin` header in addition to `SameSite=Strict`.
- Passwords and message bodies never reach the logs.

## Testing and acceptance

- Unit tests in separate `*_tests.rs` files: parsing of IMAP, SMTP and ManageSieve responses, MIME assembly, HTTP routing, sessions, `mime_view`.
- Integration on a live server in the `rust:1.97-bookworm` container.
- Acceptance: a new `tests/blackbox/webmail_acceptance.py` for the new API. It checks login, mailboxes, list, reading, sending confirmed through independent SMTP and IMAP, the copy in `Sent` and the filters page. Row T475 stays as the Roundcube record; new rows are added to the matrix.
- Gate before a commit: `cargo fmt --all`, `cargo fmt --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked --lib`.

## Stand

- `deploy/webmail/compose.yaml`: the `webmail` service built from the repository, port 8080 on loopback, `restart: unless-stopped`, frontend static files inside the image.
- `deploy/roundcube/` stays in the repository as the historical stand of T475.
- [webmail.md](webmail.md) and its Russian pair are extended with the new service.

Mockups and screenshots of the interface are design artifacts in `docs/design/webmail/mockups/` and `docs/design/webmail/screens/`.

## Technical decisions

| Question | Decision |
|---|---|
| HTTP stack | `axum` on `tokio`; the web dependencies live in the webmail package |
| Concurrency | the `tokio` event loop, no `poll(2)`; blocking protocol clients run in `spawn_blocking` |
| Session credentials | in process memory, never written to disk |
| Frontend | React, TypeScript, Vite, Bootstrap 5 styles as in the mockups |
| TLS and placement | plain HTTP on loopback as Roundcube does; the `Secure` cookie attribute only over HTTPS |
| SMTP port | configurable 25, 465 or 587 with STARTTLS or implicit TLS; the stand uses 25 with STARTTLS |

The SMTP client supports both protections with a configurable port. The stand uses port 25 with STARTTLS, because that is the address of the deployed systemd profile (`deploy/litterkeep-server.service`). Ports 465 and 587 need a different start command of the server: listener addresses are command-line arguments (`src/main.rs:174-231`), so no server code changes, but the first version does not add them.

The options behind every decision are kept in [webmail-open-questions.md](webmail-open-questions.md).

## What this document does not verify

- This document describes the approved design; behavior details are verified by the code, tests and the acceptance matrix, not by this text.
- Mockups and screenshots are design artifacts, not implementation evidence.
- The acceptance matrix records the checks performed; the own webmail service rows are T478 and T479.
