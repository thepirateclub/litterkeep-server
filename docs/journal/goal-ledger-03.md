# Goal ledger, часть 3 из 27

Фрагмент хронологического журнала [GOAL.md](../../GOAL.md): записи 48-72
в исходном порядке файла. Записи отражают состояние на дату записи.

### 2026-09-28: G18 RFC 3461 queue recipient correlation audit, GAP T385

- Повторно проверены текущие `Store`, `OwnedDelivery` и `deliver_sieve_many`.
  DSN sidecar индексируется исходной transaction ID, а outbound queue journal
  сохраняет только конечные sender/recipient и состояние попытки.
- Sieve redirect создаёт job для нового адреса, не сохраняя связь с исходным
  RCPT DSN metadata. Без recipient-scoped корреляции нельзя безопасно
  применять NOTIFY, ORCPT, RET или ENVID к generated failure report.
- EHLO `DSN` остаётся выключенным. Это инвентаризация подтверждённого GAP,
  не реализация RFC 3461 и не PASS.
- Источник: RFC 3461 §§5.2.7 и 6; локально сверены
  `src/store/sieve_delivery.rs`, `src/store/append.rs`, `src/queue.rs`,
  `src/queue_owned.rs` и `src/store/outbound_access.rs`.

### 2026-09-29: G18 durable multi-origin queue recovery, T404 PARTIAL

- Sieve delivery groups source RCPT indices by resolved local account. A single
  redirect route for duplicate recipients now journals its full ordered origin
  set rather than only the first index. Owned queue recovery and retry
  transitions retain the list; report idempotency keys serialize the same set.
- Existing single-index queue and report-journal tokens still recover as a
  one-element set. Writers reject duplicate/unordered origins and enforce the
  SMTP envelope's current 100-recipient bound.
- Focused Windows tests pass for queue recovery, legacy journal compatibility,
  retry transition recovery, Store reopen for coalesced same-account redirects,
  and multi-ordinal DSN report-journal identity.
- Full Windows Rust 1.97.1 gate passes with 1050 library + 1 CLI tests
  (4 ignored), strict Clippy and rustfmt. Linux Rust 1.97.1 gate passes with
  1171 library + 1 CLI tests (4 ignored), strict Clippy and rustfmt using the
  existing `rust:1.97-bookworm` image. Its disposable test container was removed;
  no image was created.
- This is not complete T385: outbound relay policy still uses the first
  recipient's DSN metadata and generated failure DSN still contains one
  per-recipient block. EHLO DSN is not advertised, MAIL/RCPT DSN parameters are
  refused, and no new independent wire or Litterkeep app test was run.
- Normative basis: RFC 3461 §§5.2.7-5.2.8 and RFC 3464 §§1.2, 2.3.

### 2026-09-29: G18 RFC 3461 multi-origin failure policy, T385 PARTIAL

- Store now resolves every durable source RCPT ordinal to its typed DSN
  metadata. A coalesced Sieve redirect preserves the first recipient policy
  only for the downstream SMTP RCPT command, while failure policy and report
  serialization retain the full origin set.
- Failure publication is allowed when at least one source RCPT requests
  FAILURE (or uses the RFC default). RFC 3464 output contains one recipient
  field group per eligible origin and omits NOTIFY=NEVER and explicit policies
  that do not include FAILURE. MAIL ENVID and RET remain common message fields.
- Regression checks cover mixed NEVER/FAILURE aliases, recipient-group count,
  ORCPT filtering, and aggregate failure selection. No external relay policy
  or independent SMTP/IMAP wire test was exercised in this checkpoint.
- Windows Rust 1.97.1: `cargo test` passed (1052 library + 1 CLI, 4 ignored),
  strict Clippy and rustfmt passed. Linux Rust 1.97.1 in the existing image:
  `cargo test` passed (1173 library + 1 CLI, 4 ignored), strict Clippy and
  rustfmt passed. The initial Linux test shared a target directory with an
  already-running user container and printed incremental-copy warnings; a
  repeat on a distinct `./data/g27-sieve-case-insensitive-dsn/target` passed
  cleanly. Both disposable containers were removed; no image was created.
- T385 remains PARTIAL: EHLO DSN is not advertised, DSN MAIL/RCPT parameters
  remain refused, and downstream outbound policy still sends one RCPT command
  for a coalesced route. No Litterkeep phone acceptance is claimed.
- Follow-up Store regression reopens a coalesced two-origin job with distinct
  `NOTIFY=FAILURE` and `NOTIFY=NEVER` plus distinct ORCPT values, then exercises
  the real recovered metadata through failure policy and report rendering.
  Windows gate: 1053 library + 1 CLI tests, 4 ignored; Linux gate: 1174 library
  + 1 CLI, 4 ignored. Strict Clippy and rustfmt passed in both environments.
- The extra disposable Linux container used the separate
  `./data/g27-sieve-case-insensitive-dsn/target`; it was removed. The active
  user container was left running and no Docker image was created.

### 2026-09-29: G18 SMTP DSN ESMTP negotiation enabled, PARTIAL T385

- EHLO now advertises the parameter-free RFC 3461 `DSN` capability in clear,
  STARTTLS-capable, and TLS-established profiles. HELO remains basic SMTP and
  DSN parameters are rejected there. The ESMTP gate no longer rejects typed
  `MAIL RET/ENVID` and `RCPT NOTIFY/ORCPT` parameters.
- Linux reactor tests verify capability output, ESMTP acceptance, persistence
  of decoded ENVID/RET/NOTIFY/ORCPT in the accepted envelope, and continued
  rejection after HELO. The earlier Store recovery and DSN report tests cover
  sidecar durability and report generation; this step did not run an
  independent TCP client against a running server.
- Windows Rust 1.97.1 full gate: 1053 library + 1 CLI passed, 4 ignored,
  strict Clippy and rustfmt passed. Linux Rust 1.97.1 full gate: 1176 library
  + 1 CLI passed, 4 ignored, strict Clippy and rustfmt passed. Linux artifacts
  used `./data/g18-smtp-dsn-wire-clean/target`, with incremental compilation
  disabled to avoid the user's concurrent Cargo workload. The disposable
  container was removed; the existing image and user container were untouched.
- T385 remains PARTIAL: wire behavior has only reactor unit coverage, not an
  independent network acceptance. Delivery of delay DSNs and external
  downstream parameter propagation are not claimed. G18 remains ACTIVE.
- RFC basis: [RFC 3461 §§5.2.7.3, 5.2.8](https://www.rfc-editor.org/rfc/rfc3461.html#section-5.2.8)
  permits shared DSN reporting for recipient aliases while applying each
  recipient's notification entitlement; [RFC 3464 §2.3](https://www.rfc-editor.org/rfc/rfc3464.html#section-2.3)
  defines recipient-scoped field groups.

### 2026-09-29: G18 independent SMTP DSN negotiation acceptance, PARTIAL T405

- Built the Linux release binary with Rust 1.97.1, initialized a dedicated
  `./data/g18-smtp-dsn-blackbox/runtime`, and ran the server in a disposable
  container on loopback. Two independent Python raw-socket peers verified
  EHLO's `250-DSN`, accepted MAIL `RET/ENVID` and RCPT `NOTIFY/ORCPT`, completed
  DATA, and verified that the same parameters remain rejected after HELO.
- Commands passed: `python tests/blackbox/smtp_dsn_negotiation.py 127.0.0.1 2525`
  and `python tests/blackbox/smtp_dsn_refusal.py 127.0.0.1 2525`. The server
  container was stopped and removed; `rust:1.97-bookworm` was reused, not
  created. Build and Store artifacts remain under `./data`.
- This verifies plain ESMTP negotiation and transaction acceptance only.
  It does not yet verify emitted failure/success/delay DSNs on the network,
  parameter propagation to an external relay, or Litterkeep app behavior.

### 2026-09-28: G18 RFC 3464 Final-Recipient mailbox syntax, T382 PASS

- Исправлен generated failure DSN: `Final-Recipient` теперь содержит
  `rfc822; mailbox` без угловых скобок. Unit regression проверяет точное поле
  и отсутствие прежней SMTP path формы.
- Независимый Linux acceptance: Bob redirect настроен ManageSieve STARTTLS;
  Alice отправляет письмо через SMTP. Файловая очередь доставляет job к
  независимому SMTP peer, который подтверждает последовательность EHLO, MAIL,
  RCPT, `550 5.1.1`, RSET и QUIT. `queue-drain` сообщает
  `permanent_failures=1`. Стандартный независимый IMAP STARTTLS клиент читает
  DSN из Alice INBOX и проверяет MIME report type, `Action: failed` и точный
  `Final-Recipient: rfc822; remote@peer.test`.
- Linux Rust 1.97.1: all-target suite (1115 library + 1 CLI, 4 ignored), strict
  Clippy и release build прошли. Windows Rust 1.97.1: all-target suite (999
  library + 1 CLI, 4 ignored), strict Clippy и fmt прошли. Python syntax и diff
  check прошли. Переиспользованы `rust:1.97-bookworm`, `python:3.14-slim` и
  `./data`; временные контейнеры удалены, новые образы не создавались.
  Независимые тестовые клиенты, не приложение Litterkeep. RFC 3461 DSN
  capability остаётся неподдержанным.
- Источник: [RFC 3464 §2.3.2](https://www.rfc-editor.org/rfc/rfc3464.html#section-2.3.2).

### 2026-09-28: G18 RFC 3502 zero-length MULTIAPPEND rollback, T381 PASS

- RFC 3502 §3.1 требует ответить tagged `NO` на нулевой message literal и
  отменить весь APPEND. Добавлена Store regression: batch с допустимым первым
  сообщением и пустым вторым отклоняется; после закрытия и повторного открытия
  ни один элемент пакета не виден.
- Независимый STARTTLS клиент передаёт тот же пакет по wire: первый literal
  получает continuation, второй имеет размер `{0}`, команда завершается `NO`,
  последующий SELECT показывает ноль сообщений. Встроенный прогон также
  повторно проверяет LITERAL+, SEARCH, успешный MULTIAPPEND и точные байты.
- Linux Rust 1.97.1: fmt, all-target suite (1115 library + 1 CLI, 4 ignored),
  strict Clippy и release build прошли; Windows Rust 1.97.1: fmt, all-target
  suite (999 library + 1 CLI, 4 ignored) и strict Clippy прошли. Python syntax
  прошёл. Использованы существующие `rust:1.97-bookworm` и
  `./data`; созданный listener остановлен и автоматически удалён, новый image
  не создавался. Проверен независимый клиент, не приложение Litterkeep.
- Источник: [RFC 3502 §3.1](https://www.rfc-editor.org/rfc/rfc3502.html).

### 2026-09-28: G18 RFC 5322 military-zone grammar vectors, T380 PASS

- Расширен unit regression для obsolete military timezone: проверяются все
  однобуквенные зоны A-I и K-Z в верхнем и нижнем регистре; J остаётся
  отвергнутой. Каждый разрешённый вариант нормализуется к unknown offset и
  сохраняет ожидаемый UTC-день.
- Целевая Rust 1.97.1 unit проверка прошла; strict Clippy и форматирование
  проходят. Это unit evidence общего RFC 5322 Date parser для IMAP SEARCH и MIME
  date projection, не независимый IMAP wire acceptance и не полное покрытие
  obsolete date-time grammar.
- Источник: [RFC 5322 §4.3](https://www.rfc-editor.org/rfc/rfc5322.html#section-4.3).

### 2026-09-28: G19 POP3 near-transport-budget SCRAM, T379 PARTIAL

- Общий bounded SCRAM message limit увеличен с 256 KiB до 700 KiB. При
  server nonce suffix и обязательных client-final полях Base64 continuation
  остаётся внутри POP3 reactor input budget 1 MiB.
- Независимый STARTTLS peer проверил client-first ровно 700 KiB, затем
  соответствующий SHA-256 client-final ровно 700 KiB + 72 октета. Он дошёл до
  proof verification и ожидаемого `invalid-proof`; размерного отказа нет.
  Это негативный proof path и транспортная граница, не успешный вход.
- Полная Linux Rust 1.97.1 suite, strict Clippy, release build, Python syntax и
  живая acceptance прошли. Использованы существующие `rust:1.97-bookworm` и
  `./data`; временный listener удалён, новый image не создавался. T377 остаётся
  GAP: конечный parser cap не подтверждает безграничные nonce/response размеры.

### 2026-09-28: G19 POP3 larger bounded SCRAM transcript, T378 PARTIAL

- Увеличен общий bounded SCRAM attribute-message limit с 16 KiB до 256 KiB;
  отдельный client-final limit автоматически стал 256 KiB + 136 октетов.
  POP3 continuation wire line остаётся в пределах существующего 1 MiB транспортного
  бюджета, при этом SCRAM nonce expansion и channel-binding overhead укладываются
  в parser profile.
- Независимый STARTTLS peer передал client-first ровно 256 KiB, проверил
  сохранённый nonce и послал соответствующий SHA-256 client-final длиной
  256 KiB + 72 октета. Сообщение дошло до proof verification и ожидаемого
  `invalid-proof`; сессия завершила AUTH обычным отказом. Это проверяет parser
  и wire-boundary path, но не успешный вход с большим payload.
- Rust 1.97.1 Linux suite прошла (1113 library + 1 CLI, 4 ignored), strict
  Clippy, release build, Python syntax и живая acceptance прошли. Переиспользованы
  существующие `rust:1.97-bookworm` и `./data`; временный listener удалён, новый
  image не создавался. T377 остаётся GAP: RFC 5034/RFC 5802 не дают конечной
  верхней границы для supported SCRAM nonce.

### 2026-09-28: G19 POP3 arbitrary SASL response size, GAP T377

- RFC 5034 §4 says encoded SASL challenges and responses may have arbitrary
  mechanism-dependent length and requires each peer to handle the largest
  messages generated by mechanisms it supports. RFC 5802 defines SCRAM nonce as
  printable ASCII and does not set a maximum. Current shared SCRAM attribute
  parser used to cap client-first at 16 KiB and client-final at 16 KiB + 136
  octets. T378 raised those limits to 256 KiB and 256 KiB + 136; T379 raised
  them again to 700 KiB and 700 KiB + 136. POP3 still drains a continuation
  above 1 MiB. Thus boundary tests prove only the larger local limits, not
  complete size interoperability for advertised SCRAM.
- This remains an explicit GAP, not PASS. Closing it requires a deliberate
  bounded streaming/input policy and end-to-end size contract across POP3
  Base64 framing, shared SCRAM parsing and SASL mechanism state; raising one
  parser constant alone would leave the wire path incompatible. The next
  acceptance must demonstrate the maximum advertised profile end to end or
  stop advertising a mechanism whose accepted limits are not interoperable.
- Source: [RFC 5034 §4](https://www.rfc-editor.org/rfc/rfc5034.html#section-4)
  and [RFC 5802 §5.1](https://www.rfc-editor.org/rfc/rfc5802.html#section-5.1).

### 2026-09-28: G19 POP3 SASL CAPA after successful AUTH, T376 PASS

- RFC 5034 §3 requires `CAPA` to keep advertising the `SASL` capability after
  successful AUTH, while §4 prohibits another AUTH in that session. Added a
  session regression test and independent STARTTLS wire check that authenticate
  Bob with PLAIN, read CAPA in TRANSACTION, and confirm its SASL mechanism line
  still includes PLAIN. Existing transaction command flow then continues.
- Rust 1.97.1 Linux suite passed (1113 library + 1 CLI, 4 ignored), strict
  Clippy and release build passed; Python syntax and live acceptance passed.
  Clippy component was installed in the disposable test container only.
  Existing `rust:1.97-bookworm` and `./data` were reused; listener container
  removed, no image created. This is RFC 5034 §3 scoped coverage, not complete
  POP3 conformance or Litterkeep application interoperability.

### 2026-09-28: G19 POP3 SCRAM nonce-expansion final bound, T375 PASS

- На момент T375 SCRAM client-first был ограничен 16 KiB. Его допустимый nonce
  мог расшириться серверным nonce suffix, channel-binding и proof полями в
  client-final; единый лимит ранее отвергал корректный ответ этого обмена.
  Client-final теперь использует отдельный жёсткий лимит 16 KiB + 136 октетов,
  сохраняя исходный лимит для остальных SCRAM сообщений.
- Независимый STARTTLS peer тогда послал client-first ровно 16 KiB и получил
  challenge с сохранённым nonce. Соответствующий SHA-256 client-final длиной
  16 KiB + 72 октета прошёл parser и дошёл до ожидаемого `invalid-proof`;
  сессия завершилась обычным отказом аутентификации. Это проверка границы
  проекта, не полный размерный аудит или заявление о полном RFC 5034.
- Rust 1.97.1 Linux полная suite прошла (1113 library + 1 CLI, 4 ignored),
  strict Clippy и release build прошли; Python syntax и независимая живая
  acceptance прошли. Переиспользованы `rust:1.97-bookworm` и `./data`;
  временный listener удалён, новый image не создавался. Litterkeep app не
  проверялась.

### 2026-09-28: G19 POP3 PLAIN maximum supported password continuation, T374 PASS

- Независимый STARTTLS peer отправляет RFC 5034 PLAIN continuation с паролем
  ровно 4096 байт, что соответствует верхней границе установленного SCRAM
  credential verifier. Вместе с `bob` и двумя NUL разделителями Base64
  response занимает 5468 октетов. Сервер принимает его как SASL response и
  доходит до ожидаемого `-ERR authentication failed` для намеренно неверного
  пароля; ошибка лимита POP3 command или invalid Base64 не возвращается.
- Проверен именно парольный максимум текущего credential профиля, а не
  наибольшие теоретические SCRAM nonce/все валидные authcid. RFC 5034 §4
  обязывает peer-ы обрабатывать наибольшие ответы поддерживаемых механизмов;
  полный такой размерный аудит остаётся открытым.
- Python 3.14.7 syntax и полный независимый STARTTLS POP3 acceptance прошли на
  имеющемся Linux Rust 1.97.1 release listener-е. `rust:1.97-bookworm` и
  `./data/g19-pop3-scram-linux` переиспользованы; временный listener удалён,
  новый image не создавался. Litterkeep app этим тестом не проверялась.

### 2026-09-28: G19 oversized POP3 SASL continuation bounded discard, T373 PASS

- Reactor больше не закрывает POP3 session только из-за превышения общего
  входного буфера во время SASL continuation. Для ответа длиннее 1 MiB сервер
  ограниченно отбрасывает bytes до CRLF, возвращает `-ERR authentication
  failed` и сохраняет синхронизацию с pipelined командой. Состояние discard
  хранит только признак предыдущего CR, не тело oversized строки.
- Три Linux unit-теста покрывают полную строку с pipelined хвостом, CRLF между
  чтениями и неизменность общего лимита для других состояний. Независимый Python
  STARTTLS peer отправил continuation длиной 1 MiB + 1 и pipelined CAPA; затем
  тот же сценарий подтвердил последующий PASS для ранее выбранного USER Bob.
  Это тест стороннего клиента, не приложение Litterkeep.
- Rust 1.97.1 Linux полная suite прошла (1112 library + 1 CLI, 4 ignored),
  strict Clippy и три целевых unit-теста прошли; release listener и Python
  acceptance прошли. Использованы `./data/g19-pop3-scram-linux`
  и существующий `rust:1.97-bookworm`; временный listener-контейнер удалён,
  новый Docker image не создавался. Транспортный input остаётся ограничен 1 MiB:
  этот отказной сценарий не доказывает поддержку произвольно больших PLAIN
  payload и не закрывает весь RFC 5034 профиль.

### 2026-09-28: G19 POP3 AUTH initial-response size fallback, T372 PASS

- Независимый Python peer теперь выбирает AUTH PLAIN initial-response только
  если вся команда, включая CRLF, укладывается в 255 октетов. Короткий пароль
  проходит initial-response ветвь; 256-байтовый пароль кодируется в 348-октетный
  Base64 payload, из-за чего полная AUTH команда превышает предел, и peer
  корректно начинает exchange без initial-response, получает пустой `+ ` и
  передаёт payload continuation строкой. Сервер обрабатывает его как SASL,
  не как команду, и отвечает результатом проверки credentials.
- RFC 5034 §4 требует не включать initial-response, если AUTH команда превышает
  лимит RFC 2449, а перейти к challenge/response форме. Это проверка поведения
  acceptance peer, а не реального клиентского приложения.
- Python 3.14.7 `py_compile`, полный независимый Linux STARTTLS acceptance и
  `git diff --check` прошли. Существующие Rust 1.97.1 release listener/image и
  `./data` fixture переиспользованы; контейнер удалён и отсутствие проверено,
  новый image не создавался. Litterkeep app этим этапом не проверялась.
- Проверка единственной SASL capability выражена структурным `match`, без
  прямой индексации списка; после этой корректировки полный acceptance повторно
  прошёл.

### 2026-09-28: G19 POP3 SASL continuation beyond command limit, T371 PASS

- RFC 5034 §4 отделяет ограничение initial-response команды (255 октетов по
  RFC 2449) от последующих SASL challenge/response строк, длина которых зависит
  от механизма. Независимый STARTTLS acceptance отправляет корректный PLAIN
  continuation с 256-байтовым паролем; Base64 строка превышает 255 октетов.
  Сервер принимает framing как SASL response и возвращает результат проверки
  credentials, а не ошибку длины обычной POP3 команды.
- Полный Python STARTTLS acceptance `pop3_sasl_prior_user.py` прошёл на Linux
  Rust 1.97.1 listener-е, включая не рекламируемый DIGEST-MD5 и сохранение USER
  через отказы. Python 3.14.7 `py_compile` и `git diff --check` прошли.
- Переиспользованы `rust:1.97-bookworm` и локальный runtime под `./data`;
  listener удалён и отсутствие проверено, образ не создавался. Эта граница
  подтверждена для 348-октетного Base64 PLAIN payload; не заявляется испытание
  максимального разрешённого transport buffer или всех SASL-механизмов.

### 2026-09-28: G19 reject unadvertised SASL mechanism, T370 PASS

- Исправлен устаревший независимый acceptance `pop3_sasl_prior_user.py`: после
  SCRAM-SHA-256 стал поддержанным, его ошибочно называли unsupported. Теперь
  STARTTLS peer сначала читает CAPA, подтверждает, что `DIGEST-MD5` не объявлен,
  отправляет его с валидным Base64 initial response и проверяет точный
  `-ERR unsupported SASL mechanism`. Затем тот же сценарий подтверждает, что
  USER bob сохранён через отказы пустого/битого PLAIN, cancellation, malformed
  continuation, неверный пароль и неизвестный account; завершает PLAIN login,
  STAT и QUIT.
- Нормативная база: RFC 5034 §3 задаёт CAPA SASL механизмами, а §4 требует
  отклонить неподдерживаемый механизм. Это приёмка сервера, а не требование к
  клиенту отправлять initial response для не объявленного механизма.
- Python 3.14.7 `py_compile` прошёл. Независимый Python STARTTLS client прошёл
  весь сценарий против Linux Rust 1.97.1 release listener-а. Использован уже
  существующий `rust:1.97-bookworm` image и `./data/g19-pop3-scram-linux/runtime`;
  disposable listener удалён и его отсутствие проверено, нового image нет.
  Историческую запись T276 не переписывали; этот этап подтверждает исправленную
  текущую acceptance семантику. Litterkeep app и полный RFC 5034 профиль не
  проверялись.

### 2026-09-28: G19 POP3 SCRAM-SHA-256-PLUS, T365 PASS

- POP3 теперь разбирает типизированный `SCRAM-SHA-256-PLUS` и рекламирует его
  только после TLS 1.3, когда завершённый `ServerTls` предоставляет 32-октетный
  RFC 9266 `EXPORTER-Channel-Binding`. GS2 допускает `p=tls-exporter,,`; сервер
  связывает canonical `c=` с точной GS2 header и exporter, затем проверяет
  proof до доступа к maildrop. Обычный SCRAM-SHA-256 сохраняет прежний путь.
- Unit tests проверяют parser, отсутствие PLUS без exporter, capability,
  корректный binding/proof, server signature и acknowledgement. Независимый
  Rustls Linux peer проверяет CA и TLS 1.3, получает greeting, CAPA, независимо
  экспортирует channel binding, проходит полный PLUS обмен, сверяет server
  signature и выполняет STAT/QUIT. SHA-256 verifier старой acceptance учётки
  создаётся предварительным штатным USER/PASS. Crypto peer повторно использует
  crate SHA/HMAC/PBKDF2 helpers, поэтому он независим по transport/protocol,
  но не является независимым crypto oracle и не проверяет приложение Litterkeep.
- Windows Rust 1.97.1 all-target: 996 library + 1 CLI passed, 4 ignored; fmt,
  strict Clippy и `git diff --check` прошли. Linux release build прошёл в
  `rust:1.97-bookworm`; Linux integration peer прошёл (1/1). Windows all-target:
  один явно требующий listener peer ожидаемо ignored.
- Существующий image ID `sha256:0e2bcaef56d041a486784e54104a81aebe0da44bd03019bd70bc0401e42e4a97`
  переиспользован; созданный POP3 listener удалён и его отсутствие проверено;
  новый image не создавался. Linux target/cache и artifacts лежат в
  `./data/g20-pop3-scram-plus`; предыдущие G19 runtime fixtures использованы
  для существующей test account. Изменённые source/test файлы меньше 300 строк
  каждый. POP3 PLUS wire этап принят, G19 в целом остаётся ACTIVE.

### 2026-09-28: G19 SCRAM-SHA-256-PLUS failure recovery, T366 PASS

- Независимый TLS 1.3 peer расширен отрицательными wire сценариями: transcript
  с синтаксически корректным, но чужим exporter отклоняется; правильный exporter
  с валидно сформированным proof на неверном пароле также отклоняется после
  server-final acknowledgement. После каждого отказа `USER bob` принимается,
  что проверяет возврат в POP3 AUTHORIZATION согласно RFC 5034 §4. Успешный PLUS
  вход, server signature и доступ к maildrop остаются частью того же acceptance.
- Первоначальная попытка ожидала `NOOP` после отказа, но это противоречит RFC
  1939 §5, где NOOP допустим лишь в TRANSACTION; тест скорректирован на допустимый
  USER. Никакое серверное ограничение или тестовая семантика не ослаблялись.
- Windows Rust 1.97.1 all-target: 996 library + 1 CLI passed, 4 ignored; fmt,
  strict Clippy и `git diff --check` прошли. Linux live peer прошёл (1/1) на
  существующем release binary; выделенный wire target собран с incremental off.
- Существующий rust image переиспользован; listener удалён и проверен отсутствующим;
  нового image нет. Acceptance sources разделены на peer и scenario файлы по
  лимиту 300 строк; кэш расположен в `./data/g20-pop3-scram-plus`. Это расширяет
  доказательства отказов/восстановления, G19 и общий RFC 5034 профиль остаются ACTIVE.

### 2026-09-28: G19 SCRAM-SHA-256-PLUS cancellation, T367 PASS

- Независимый POP3 TLS 1.3 peer выбирает `USER bob`, начинает `AUTH
  SCRAM-SHA-256-PLUS` без initial response, отменяет запрос client-first через
  RFC 5034 `*`, затем успешно отправляет `PASS` с тем же паролем и завершает
  соединение через `QUIT`. Это проверяет восстановление прежней AUTHORIZATION
  пары USER/PASS при отмене до передачи verifier lookup.
- Windows Rust 1.97.1 all-target: 996 library + 1 CLI passed, 4 ignored; fmt и
  strict Clippy прошли. Linux независимый implicit-TLS acceptance прошёл (1/1),
  включая cancellation, wrong exporter/proof failure recovery, успешный PLUS,
  server signature, STAT и QUIT. `git diff --check` прошёл.
- Существующий `rust:1.97-bookworm` образ переиспользован; listener удалён,
  отсутствие проверено; нового образа нет. Peer остаётся отдельным файлом меньше
  300 строк, артефакты в `./data/g20-pop3-scram-plus`. Доказательство отмены
  добавлено, полный RFC 5034 профиль и G19 остаются ACTIVE.

### 2026-09-28: G19 reject AUTH after success, T368 PASS

- RFC 5034 §4 требует отклонять повторный AUTH в той же session после успешной
  SASL-аутентификации. Независимый TLS 1.3 POP3 peer теперь после успешного
  SCRAM-SHA-256-PLUS отправляет второй AUTH, проверяет `-ERR`, затем выполняет
  `STAT` в уже открытой TRANSACTION и закрывает её через QUIT. Так проверяется
  не только код отказа, но и сохранение активной maildrop session.
- Windows Rust 1.97.1 all-target: 996 library + 1 CLI passed, 4 ignored; fmt,
  strict Clippy и `git diff --check` прошли. Linux Rust 1.97.1 live acceptance
  прошёл (1/1), сохранив проверки PLUS success/failure/cancellation.
- Переиспользован `rust:1.97-bookworm`; listener удалён и отсутствие проверено,
  новый образ не создавался. Изменение локализовано в wire acceptance под
  `./data/g20-pop3-scram-plus`; полный RFC 5034 профиль остаётся ACTIVE.

### 2026-09-28: G19 POP3 SCRAM-SHA-256-PLUS over STLS, T369 PASS

- Независимый peer начинает с plaintext POP3: проверяет отсутствие SASL и
  наличие STLS, получает положительный STLS boundary, согласует TLS 1.3 и
  проверяет сертификат локальным CA. После upgrade CAPA включает
  `SCRAM-SHA-256-PLUS`; peer экспортирует RFC 9266 channel binding, проходит
  PLUS proof/server signature, получает maildrop через STAT и закрывает QUIT.
  Verifier для исходной acceptance учётки создаётся перед сценарием обычным
  USER/PASS через тот же STLS listener.
- Windows Rust 1.97.1 all-target: 996 library + 1 CLI passed, 4 ignored; fmt,
  strict Clippy и `git diff --check` прошли. Linux Rust 1.97.1 независимый
  STARTTLS live test прошёл (1/1); существующий implicit-TLS плюс suite остаётся
  отдельным сценарием T365–T368.
- Использован существующий `rust:1.97-bookworm`; временный STLS listener удалён,
  отсутствие проверено; нового Docker image нет. Peer лежит в
  `tests/support/`, source-файлы не превышают 300 строк, cache в
  `./data/g20-pop3-scram-plus`. Это подтверждает PLUS через POP3 STLS, не
  совместимость приложения Litterkeep и не полный RFC 5034 профиль.

### 2026-09-28: G18 MIME parameter separator whitespace, T364 PASS

- RFC 2045 §5.1 и RFC 2231 §7: parser отклоняет SP/HTAB непосредственно до и
  после `=` в regular, extended и continuation параметрах. Допустимый OWS после
  `;` и комментарии RFC 822 не превращаются в ложные ошибки.
- Unit regressions и независимый IMAP STARTTLS wire acceptance проверяют
  fallback для испорченного Content-Type, отбрасывание только некорректного
  filename при сохранении `attachment` в BODYSTRUCTURE и исходные RFC822 bytes
  без изменений. Peer отправляет обычный literal RFC 9755 после ENABLE.
- Windows Rust 1.97.1: 995 library + 1 CLI, 4 ignored; all-target tests, fmt,
  strict Clippy и Python 3.14 syntax check прошли. Linux Rust 1.97.1:
  1108 library + 1 CLI, 4 ignored; fmt, strict Clippy, all-target tests и
  release build прошли. Независимый IMAP STARTTLS acceptance прошёл.
- Существующий `rust:1.97-bookworm` переиспользован; listener-контейнер удалён,
  его отсутствие проверено; нового image нет. Build cache лежит в
  `./data/g18-mime-rfc2231-equals`. Это узкий parser/wire этап, не полная MIME
  совместимость и не проверка приложения Litterkeep; G18 остаётся ACTIVE.

### 2026-09-28: G17 RFC 9755 FETCH BODYSTRUCTURE string mode, PARTIAL T352

- Connection-local `StringMode` теперь проходит через BODY, BODYSTRUCTURE,
  рекурсивные MIME parts и nested message ENVELOPE. RFC 3501 `string` значения
  MIME description, Content-ID и RFC 2231 parameters используют literals до
  ENABLE, а quoted UTF-8 после ENABLE. ASCII поля сохраняют compact quoted form.
- Unit-проверка покрывает decoded Content-Description, Unicode Content-ID,
  Content-Type `name*`, disposition `filename*` и обе сериализации. Независимый
  STARTTLS клиент через APPEND сохранённого ASCII RFC 2047/RFC 2231 fixture
  подтвердил ENVELOPE и BODYSTRUCTURE до ENABLE и после `ENABLE UTF8=ACCEPT`.
  PASS: `python tests/blackbox/imap_utf8_envelope_mode.py --port 32143 --ca
  data/pki/ca.pem --credentials data/g22-imap-bodystructure-runtime/test-accounts.tsv`.
- Windows Rust 1.97.1: 965 library + 1 CLI, 4 ignored; all-target tests,
  fmt и strict Clippy прошли. Linux `rust:1.97-bookworm`, Rust 1.97.1:
  1076 library + 1 CLI, 4 ignored; fmt, strict Clippy, all-target tests и
  release build прошли. Runtime fixture `./data/g22-imap-bodystructure-runtime`,
  target `./data/g22-imap-bodystructure-linux-target`; existing image reused,
  disposable listener container удалён и его отсутствие проверено, новый image
  не создавался. Изменённые code/test файлы не превышают 300 строк.
- Остаются непокрытые IMAP response strings и исходный RFC822 header downgrade;
  capability `UTF8=ACCEPT` не рекламируется, Litterkeep не запускался. G17
  остаётся PARTIAL/ACTIVE.

---

[GOAL.md](../../GOAL.md) · [Навигация по документации](../README.md)
