# Webmail open questions

> **About this document.** Technical questions of the first webmail version. Each question is written as it should be asked, then explained in simple terms, then given with options. All six are answered; the answers are in [Decisions](#decisions) and in the design document [webmail-design.md](webmail-design.md). The questions are kept as the record of the options that were weighed.
>
> Documentation navigation - [docs/README.md](README.md), project status - [STATUS.md](../STATUS.md).

## Contents

- [Decisions](#decisions)
- [Question 1: the HTTP stack](#question-1-the-http-stack)
- [Question 2: the concurrency model](#question-2-the-concurrency-model)
- [Question 3: session credentials](#question-3-session-credentials)
- [Question 4: the frontend framework and build](#question-4-the-frontend-framework-and-build)
- [Question 5: TLS termination and placement](#question-5-tls-termination-and-placement)
- [Question 6: the SMTP port](#question-6-the-smtp-port)

## Decisions

| Question | Decision |
|---|---|
| 1. HTTP stack | `axum` on `tokio`. The web dependencies live in the manifest of the webmail package; the mail server package keeps `argon2`, `rustls` and `ring`. |
| 2. Concurrency | The `tokio` event loop, not `poll(2)`. Blocking protocol clients run in `spawn_blocking`. |
| 3. Session credentials | In process memory, never written to disk. |
| 4. Frontend | React, TypeScript, Vite, Bootstrap 5 styles as in the mockups. |
| 5. TLS and placement | Plain HTTP on loopback as Roundcube does; the `Secure` cookie attribute only over HTTPS. |
| 6. SMTP port | Configurable 25, 465 or 587 with STARTTLS or implicit TLS; the stand uses 25 with STARTTLS. |

Two answers were revised while they were given. The first answer to Question 2 was "one `poll(2)` loop"; it conflicted with `axum`, which needs `tokio`, and was replaced by the `tokio` event loop. The answer to Question 6 was "25, 465, 587 depending on the requirements", which is recorded as a configurable port with both protections; the stand keeps port 25 with STARTTLS, the address of the deployed systemd profile.

## Question 1: the HTTP stack

**Question.** "Which HTTP stack should the webmail service use: a minimal own HTTP/1.1 server on `std`, or a ready library such as `hyper`, `axum` or `tiny_http`?"

**In simple terms.** The dependency allowlist of the project is `argon2`, `rustls` and `ring`; there is no HTTP library in it, and a new dependency needs a separate decision. An own stack means writing request parsing, routing, static files and body limits by hand, roughly a few hundred lines, with full control and no new dependency. A ready library gives tested parsing and HTTP/2, but pulls a dependency tree and often an async runtime.

**Options.**

1. A minimal own HTTP/1.1 server on `std`. Recommended: no new dependency, matches the project rule, and the surface is small (request line, headers, routing, static files, body limit). Risk: own parsing mistakes, so grammar tests are required.
2. `tiny_http`. Synchronous, small, no runtime, but it is still a new dependency with its own thread pool.
3. `hyper` or `axum`. A full stack with HTTP/2, but it pulls `tokio` and a large tree. Excessive for one process with three mail clients.

**Additional information.** The allowlist is described in [dependencies.md](dependencies.md). The rule "a new dependency only by a separate decision" is in `AGENTS.md`.

## Question 2: the concurrency model

**Question.** "How should the webmail service serve several users at once: a thread per connection with blocking input and output, or one `poll(2)` loop like the mail server?"

**In simple terms.** The mail server uses one reactor on `poll(2)`; that code is Linux-only and contains the only `unsafe` module. The webmail service is a separate process, so the "one reactor" rule of the server does not bind it. Threads are simpler and portable, but their number grows with the number of sessions. A `poll` loop reuses the existing primitive, but makes the service Linux-only and requires non-blocking IMAP, SMTP and ManageSieve clients, which are separate state machines.

**Options.**

1. A thread per HTTP connection plus IMAP connections per session, blocking input and output. Recommended: simple code, portable, `std` only. The limit is the number of threads, which is acceptable for a self-hosted mail server with tens of users.
2. One `poll(2)` loop in the webmail service. It reuses `platform::linux_poll`, but needs non-blocking clients, is Linux-only and keeps the same `unsafe` boundary.
3. A fixed thread pool with a queue. It caps the threads, but needs timeouts and rejections under load.

**Additional information.** Decision A in [code-audit.md](code-audit.md) describes the `poll(2)` boundary of the server; the wrapper is `src/platform/linux_poll.rs`.

## Question 3: session credentials

**Question.** "Where and how should the user's password be kept for the lifetime of a session?"

**In simple terms.** An IMAP connection breaks, and SMTP needs `AUTH` for every send. So the password, or something equivalent, is needed after login. Keeping it in process memory is the simplest way. Encrypting it with a process key protects only against a partial memory dump, because the key lives in the same memory.

**Options.**

1. In process memory inside the session structure, never written to disk. Recommended: simple, and the password does not leave the process. The risk is access to process memory.
2. In process memory, encrypted with a process key through `ring`. More expensive, and it protects only against a partial dump.
3. Not stored at all: after a broken IMAP connection or before sending, the user enters the password again. Safer, but it breaks the scenario "send a message an hour later".
4. On disk, encrypted with a service key. Survives a restart, but creates a file with secrets.

**Additional information.** [security.md](security.md) lists what never reaches the logs. The design already requires that passwords and message bodies stay out of the logs.

## Question 4: the frontend framework and build

**Question.** "Which framework and bundler should the frontend use, and where do its sources live?"

**In simple terms.** The chosen approach is an SPA with a build step. The framework decides the project layout, the set of npm dependencies and how the static files reach the image.

**Options.**

1. React with TypeScript and Vite, styled with Bootstrap 5 as in the mockups. Recommended: the mockups already use Bootstrap, and components are written by hand without an extra UI library.
2. Vue 3 with TypeScript and Vite. Less boilerplate and one file per component, with a smaller ecosystem.
3. Svelte with Vite. Minimal runtime, but fewer ready solutions for lists and virtualisation.

**Additional information.** The proposed layout is `webmail-ui/` in the same repository; `npm run build` puts `dist/` into the image; node tools are needed only for the build, not at runtime. Whether a virtual list is needed for large mailboxes is a question for the implementation plan, not for this document.

## Question 5: TLS termination and placement

**Question.** "Who terminates TLS for the web interface: the webmail service itself through `rustls`, or a reverse proxy?"

**In simple terms.** Today Roundcube listens on plain HTTP inside the container, and port 8080 is published on loopback. If the webmail service is reachable only on loopback, TLS is not required; if it is published outside, HTTPS is required. One detail matters: the design sets the session cookie as `Secure`, and a browser refuses such a cookie over plain HTTP, so over loopback HTTP the attribute has to be dropped.

**Options.**

1. The service listens on plain HTTP on loopback, as Roundcube does; an external proxy adds TLS when needed. Recommended: the smallest surface and the same behaviour as the current stand. The cookie attribute `Secure` is set only when the request arrives over HTTPS.
2. The service terminates TLS itself through `rustls` with the server certificate. No proxy, but the certificate must match the name and needs rotation.
3. nginx or caddy in compose in front of the service. HTTPS, static files and security headers live in the proxy, but a third component appears in the stand.

**Additional information.** The current stand is described in [webmail.md](webmail.md); the TLS material of the server is loaded by `ServerMaterial::load` in `src/main.rs`.

## Question 6: the SMTP port

**Question.** "Which port should be used for sending: port 25 with STARTTLS as Roundcube does, or a dedicated submission port?"

**In simple terms.** The server today accepts submission on port 25 with STARTTLS and `AUTH PLAIN`. A dedicated submission port (587 or 465) is a new setting of the mail server, not of the webmail service.

**Options.**

1. Port 25 with STARTTLS, as in the current stand. Recommended: nothing changes on the server.
2. Add submission port 587 to the server. Closer to RFC 6409, but it is a separate server task with tests and acceptance rows.
3. Port 465 with implicit TLS. Also a separate server task.

**Additional information.** The listener roles are in `src/reactor/smtp_role.rs`, and the advertised extensions are in `src/reactor/smtp_greeting.rs`.
