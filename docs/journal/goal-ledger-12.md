# Goal ledger, часть 12 из 27

Фрагмент хронологического журнала [GOAL.md](../../GOAL.md): записи 302-328
в исходном порядке файла. Записи отражают состояние на дату записи.

### 2026-09-25: G17 SMTP RFC 6531 UTF-8 local-part groundwork, PARTIAL

- SMTP mailbox grammar now accepts non-ASCII UTF-8 characters in dot-atom and
  quoted local-parts while measuring RFC 5321's 64-octet limit on the wire form.
  Unicode DNS domains remain rejected because IDNA U-label validation and DNS
  conversion are not implemented. MAIL with a UTF-8 reverse-path requires the
  valueless `SMTPUTF8` parameter; the reactor guard refuses a UTF-8 RCPT unless
  the active MAIL set it. `SMTPUTF8` no longer incorrectly requires `BODY=8BITMIME`; high-bit
  body octets still require 8BITMIME, independently of UTF-8 headers.
- PASS: Windows Rust 1.97.1 `cargo test --all-targets --locked` (505 library +
  1 binary tests), strict Clippy, fmt and diff checks. The first focused run
  exposed an obsolete ASCII-only quoted local-part expectation, which was
  corrected. Linux Docker Rust 1.97 target passed release build, strict
  Clippy, 550 library + 1 binary test and doc-tests. The separate runtime image
  returned `litterkeep-server 0.1.0` for `version`.
- Not claimed: SMTPUTF8 EHLO capability (it is still not advertised), IDNA,
  Unicode-domain routing, or end-to-end network delivery to a UTF-8 account.
  No Litterkeep client test. Temporary test/runtime image tags were removed;
  `litterkeep-g12-phone` is preserved. G17 remains ACTIVE.

### 2026-09-25: G17 Unicode account persistence checkpoint, PARTIAL

- Обратимое namespace-кодирование теперь используется не только для mailbox
  journal/flags/expunges, но и для password credentials, folder catalog,
  подписок и Sieve state/temp. Существующие безопасные ASCII имена оставляют
  прежние filenames. Unicode ключи сохраняют исходные UTF-8 байты, без
  Unicode normalization; длина account ограничена 64 октетами, controls
  отвергаются. Новые кодированные каталоги синхронизируются до Store root.
- Regression создаёт Unicode credential, каталог папок, подписку и active Sieve
  script, закрывает владельца и восстанавливает все четыре области после reopen.
  Это storage/auth API доказательство, не SMTPUTF8 network acceptance: SMTP
  mailbox parser и EAI delivery path остаются ASCII-only, capability не
  рекламируется. Litterkeep app не тестировалось.
- PASS: Windows Rust 1.97.1 `cargo test --all-targets --locked` (503 library
  + 1 binary), strict Clippy, fmt и diff checks. Linux Docker Rust 1.97 test
  target: 548 library + 1 binary, doc-tests, strict Clippy; release runtime
  image built and `version` command returned `litterkeep-server 0.1.0`. Temporary
  tags removed, and `docker ps -a` retained only `litterkeep-g12-phone`.
  G17 remains ACTIVE.

### 2026-09-25: G17 Unicode-safe mailbox storage key groundwork, PARTIAL

- Store mailbox keys that are valid UTF-8 and contain no controls can now be
  persisted without using protocol text as a path component. Existing ASCII
  keys retain their legacy filenames; other values use a reversible lowercase
  UTF-8 hex namespace under `mailboxes/utf8/`, split into bounded path
  components. Recovery, flags, expunge and MOVE use the same mapping and sync
  encoded directories at durable boundaries.
- Independent Store regressions verify an adversarial `用户/../почта` logical
  key, append/flags/expunge/reopen, Unicode MOVE, and unchanged legacy paths.
  This is storage groundwork only: SMTP local-part parsing, account credential
  keys, folder/subscription/Sieve journals, and inbound SMTPUTF8 network delivery
  remain incomplete. The server does not advertise SMTPUTF8.
- PASS: Windows Rust 1.97.1 `cargo test --all-targets --locked` (502 library
  + 1 binary), strict Clippy, fmt and diff checks. Linux Docker Rust 1.97 test
  target: 547 library + 1 binary test, doc-tests and strict Clippy. Linux runtime
  image built and `version` command ran successfully. No SMTP network acceptance
  was claimed because SMTPUTF8 envelope parsing and account-key wiring remain
  incomplete. Temporary image tags were removed; `docker ps -a` shows only the
  pre-existing `litterkeep-g12-phone`. G17 remains ACTIVE.

### 2026-09-25: G17 SMTPUTF8 header octet transport checkpoint, PARTIAL

- Parser распознаёт MAIL-параметр `SMTPUTF8` без значения, отвергает повтор и
  значение, требует вместе с ним `BODY=8BITMIME` и разрешает предусмотренные
  RFC 6531 дополнительные 10 октетов длины MAIL-команды. Входящий DATA разделяет
  UTF-8 field values заголовков и 8-bit MIME body: первое разрешает только флаг
  SMTPUTF8, второе только BODY=8BITMIME; UTF-8 field names остаются запрещены.
- Исходящий SMTP обнаруживает валидные UTF-8 заголовки и перед MAIL требует от
  peer обе capability, `8BITMIME` и `SMTPUTF8`; передаёт `BODY=8BITMIME`
  и `SMTPUTF8`, сохраняя message octets. Независимый Linux SMTP peer подтвердил
  команду MAIL и точные DATA bytes; Linux Rust 1.97 test image: strict Clippy,
  541 library + 1 binary test и doc-tests. Windows Rust 1.97.1: 497 library
  + 1 binary test, strict Clippy, fmt и diff check.
- Локальный EHLO намеренно не рекламирует SMTPUTF8: Unicode envelope local-part,
  IDNA U-label validation и безопасные Unicode account/storage keys ещё не
  реализованы. Входящий wire сценарий полного SMTP listener не проверялся;
  Litterkeep app не тестировалось. Это ограниченный transport checkpoint, не
  реализация EAI/SMTPUTF8 целиком. Fixture: `./data/g17-smtputf8`.

### 2026-09-25: G17 SMTP RFC 5321 address-literal syntax

- SMTP mailbox grammar now accepts IPv4 address-literals and registered tagged
  IPv6 address-literals (including compressed and IPv4-embedded IPv6). IPv4
  octets are decimal 0..255 with 1..3 digits; malformed literals and unregistered
  tags are syntax errors. Correct literals retain their domain form through
  parsing but do not match a configured local domain or enable relay.
- PASS: Windows Rust 1.97.1 `cargo test --locked` (494 library + 1 binary),
  strict Clippy, fmt, Python compile and diff check. Linux Docker Rust 1.97:
  release, strict Clippy, 537 library + 1 binary tests and doc-tests. Independent
  STARTTLS SMTP/IMAP test confirms valid IPv4/IPv6 paths reach sender/recipient
  policy (553/550), malformed IPv4 gets 501, and quoted/source-routed messages
  still reach Bob's INBOX.
- Temporary runtime container and test image were removed; `litterkeep-g12-phone`
  remains. Fixture: `./data/g17-smtp-address-literals`. Litterkeep app was not
  tested; SMTPUTF8 and general unregistered literal tags remain unsupported.
  G17 remains active; the full SMTP profile is not complete.

### 2026-09-25: G17 SMTP RFC 5321 source-route compatibility

- SMTP MAIL FROM и RCPT TO распознают устаревший `@domain,@domain:mailbox`
  согласно RFC 5321 §4.1.2, проверяют каждый route element и удаляют route до
  локальной policy. Route не используется для relay; downstream получает только
  конечный mailbox. Некорректные пустые, частично заданные и DNS-invalid routes
  отвергаются как синтаксическая ошибка.
- PASS: Windows Rust 1.97.1 `cargo test --locked` (490 библиотечных + 1 бинарный),
  strict Clippy, `cargo fmt --check`, Python compile и `git diff --check`.
  Linux Docker Rust 1.97: release, strict Clippy, 533 библиотечных + 1 бинарный
  тест и doc-tests. Независимый STARTTLS SMTP-клиент передал quoted MAIL/RCPT с
  source routes; отдельный IMAP STARTTLS-клиент нашёл оба письма в INBOX Bob.
- Временные runtime container и test image удалены; `litterkeep-g12-phone`
  сохранён. Fixture: `./data/g17-smtp-source-route`. Прямое подключение
  Litterkeep app не проверялось; address literals и SMTPUTF8 остаются вне этого
  checkpoint. Общий RFC 5321 профиль не завершён, G17 остаётся активной.

### 2026-09-25: G17 SMTP RFC 5321 quoted local-part support

- Исправлена ранее задокументированная несовместимость: MAIL FROM и RCPT TO
  теперь принимают dot-atom и ASCII quoted-string local-part по RFC 5321
  §4.1.2, включая quoted-pair и `@`/`>` внутри кавычек. Ограничение 64
  октета считается по исходной wire-форме local-part.
- Для локальной policy экранированный local-part канонизируется; wire reverse
  path при этом сохраняется без изменения для Received/DSN. Независимый
  STARTTLS SMTP peer отправил письмо с `"alice"@litterkeep.test` к
  `"bob"@litterkeep.test`; отдельный IMAP STARTTLS peer нашёл письмо в INBOX Bob.
- PASS: Windows Rust 1.97.1 полный suite (488 библиотечных + 1 бинарный тест),
  strict Clippy, fmt, Python compile и diff check. Linux Docker Rust 1.97:
  531 библиотечных + 1 бинарный тест, strict Clippy и doc-tests; quoted
  SMTP-to-IMAP acceptance прошёл на Linux runtime.
- Address literals, source routes и SMTPUTF8 остаются неподдержанными; это не
  объявляется полной реализацией mailbox grammar. Litterkeep app не проверялось.
  Временные container/image очищены; `litterkeep-g12-phone` сохранён. Fixture:
  `./data/g17-smtp-quoted-localpart`; G17 остаётся активной.

### 2026-09-25: G17 POP3 RFC 6856 LANG state acceptance

- PASS: независимый TLS peer подтвердил `LANG` capability в AUTHORIZATION и
  TRANSACTION, RFC language listing `en`, case-insensitive `EN`, preferred `*`
  и корректное отклонение неподдерживаемого `de` без потери сессии. После
  ошибки TRANSACTION продолжил успешно выполнять STAT.
- PASS: Windows Rust 1.97.1 полный suite (484 библиотечных + 1 бинарный тест),
  strict Clippy, fmt, Python compile и diff check. Linux Docker Rust 1.97 image
  подтверждён: 527 библиотечных + 1 бинарный тест, strict Clippy и doc-tests;
  новый независимый socket acceptance прошёл на Linux runtime.
- Litterkeep app не тестировалось. Временные runtime container и test image
  удалены, существующий `litterkeep-g12-phone` сохранён. Fixture:
  `./data/g17-pop3-lang`; G17 остаётся активной.

### 2026-09-25: G17 SMTP DATA transparency and POP3 TOP wire regression

- Независимый SMTP → Store → POP3 TOP тест выявил, что входящий SMTP DATA
  удалял две точки вместо одной для dot-leading строк. Исправлено снятие
  ровно одного transparency dot; RFC 5321 предел строки проверяется после
  unstuffing, включая CRLF и исключая дополнительную wire-точку.
- POP3 `TOP` зафиксирован независимым STLS peer по RFC 1939 §7: ноль строк
  сохраняет headers и пустой разделитель, один возвращает ровно одну строку,
  запрос больше тела возвращает всё тело. `.first` и `..second` совпали после
  SMTP DATA и POP3 multiline dot transparency.
- PASS: Windows Rust 1.97.1 `cargo fmt --check`, 484 библиотечных + 1 бинарный
  тест, strict Clippy, Python compile и `git diff --check`. Linux Docker Rust
  1.97: 527 библиотечных + 1 бинарный тест, strict Clippy и doc-tests.
- PASS: независимый SMTP → Store → POP3 STARTTLS wire acceptance с валидными
  локальными учётными данными; TOP 0/1/9 и dot-transparency прошли. Litterkeep
  app не тестировалось. Runtime container и два созданных для этапа image tags
  очищены; `litterkeep-g12-phone` сохранён. Fixture: `./data/g17-pop3-top-dotfix`.

### 2026-09-25: G17 RFC 1870 длинный SMTP SIZE advertisement

- EHLO `SIZE` принимает произвольную последовательность десятичных цифр, как
  задано RFC 1870; ограничение в 20 цифр относится к MAIL `SIZE` value, а не к
  объявлению peer-а. Переполнение `u64` сохраняется отдельным typed состоянием
  конечного лимита выше диапазона локального message size. Исходящий клиент
  продолжает посылать точный локальный размер, не отбрасывая корректное
  объявление peer-а.
- PASS: целевые Rust тесты проверили SIZE выше `u64::MAX`, длинную запись с
  ведущими нулями и построение MAIL. Windows Rust 1.97.1: 484 библиотечных +
  1 бинарный тест, strict Clippy, fmt, Python compile и diff check. Linux Docker
  Rust 1.97: strict Clippy, 525 библиотечных + 1 бинарный тест и doc-tests.
  Независимый Linux SMTP peer подтвердил 21-значное EHLO SIZE и точный MAIL
  SIZE, вместе с существующими 8BITMIME, reply-line и phase-reply cases.
  Временные образы удалены; `litterkeep-g12-phone` сохранён. Litterkeep app не
  проверялось; G17 остаётся RUNNING.

### 2026-09-25: G17 потоковая запись исходящего SMTP DATA

- Убран временный `Vec` полного размера письма, который удваивал память
  активной доставки до 25 MiB payload. DATA теперь проходит строками: каждая
  строка dot-stuffing-уется и передаётся `write_all`; временный фрагмент
  ограничен SMTP-пределом 1000 октетов. Завершающий CRLF и terminator
  сохраняют прежнюю wire-семантику для plaintext и implicit TLS.
- PASS: Windows Rust 1.97.1: 481 библиотечный + 1 бинарный тест, strict
  Clippy, fmt, Python compile и diff check. Новый unit regression формирует
  2 MiB dotted payload, ограничивает каждый записываемый фрагмент и заставляет
  writer возвращать частичные записи. Linux Docker Rust 1.97: strict Clippy,
  522 библиотечных + 1 бинарный тест и doc-tests; release image собран.
  Независимый SMTP peer принял около 2 MiB и сверил все DATA octets после
  dot-unstuffing. Временные образы удалены; `litterkeep-g12-phone` сохранён.
  Fixture: `./data/g17-smtp-outbound-stream`. Litterkeep app не тестировалось;
  G17 остаётся RUNNING.

### 2026-09-25: G17 outbound SMTP per-phase timeouts

- Replaced the shared 10-second socket I/O timeout with RFC 5321 §4.5.3.2
  per-phase defaults for plaintext and implicit TLS: 300 seconds for greeting,
  MAIL, RCPT and ordinary commands; 120 seconds awaiting DATA acceptance;
  180 seconds per DATA send; 600 seconds for the post-terminator completion.
  Tests can retain short uniform deadlines for deterministic stalled-peer checks.
- PASS: Windows Rust 1.97.1: 478 library + 1 binary test, strict Clippy, fmt
  and diff check. Linux Docker Rust 1.97: 519 library + 1 binary test, strict
  Clippy and doc-tests. Timeout table unit test and stalled-greeting wire test
  pass. Temporary image removed; only `litterkeep-g12-phone` remains. Fixture:
  `./data/g17-smtp-phase-timeouts`. Runtime timeout reconfiguration and slow
  peer behavior for each phase remain unverified; G17 stays RUNNING.

### 2026-09-25: G17 configurable outbound SMTP phase timeouts

- Added five positive-seconds environment overrides for greeting, ordinary
  command, DATA acceptance, DATA writes and final DATA completion. Missing values
  retain the RFC defaults; invalid values fail outbound-worker configuration.
  Plaintext and implicit-TLS transports share the same phase policy. README now
  documents the actual defaults and explicitly notes that cancelling active
  socket work waits for its current phase timeout, up to 600 seconds.
- PASS: Windows Rust 1.97.1 `cargo test --locked` (480 library + 1 binary
  test), strict Clippy, format and diff check. Linux Docker Rust 1.97 test target
  passed strict Clippy, 521 library + 1 binary test and doc-tests. Unit tests
  cover defaults, partial overrides and zero rejection. Slow-peer behavior for
  every phase and interruption of active socket I/O on cancel remain unverified.
  Temporary Docker image removed; only `litterkeep-g12-phone` remains. Fixture:
  `./data/g17-smtp-timeout-env`. Litterkeep client was not tested; G17 remains
  RUNNING.

### 2026-09-25: G17 outbound SMTP EHLO-to-HELO fallback

- Outbound plaintext and implicit-TLS transports now fall back to `HELO` when
  `EHLO` receives the RFC-defined single-line `500 command not recognized`.
  The fallback session has no ESMTP capability state and therefore sends no
  `SIZE` or `BODY=8BITMIME` MAIL parameters. Other negative EHLO replies, such
  as policy rejection `550`, remain errors and do not trigger downgrade.
- PASS: Windows Rust 1.97.1: 477 library + 1 binary test, strict Clippy, fmt,
  diff check. Linux Docker Rust 1.97: 518 library + 1 binary test, strict
  Clippy and doc-tests. Independent plaintext and implicit-TLS peers verified
  EHLO -> 500 -> HELO -> 250 -> MAIL and full delivery. Temporary image removed;
  only `litterkeep-g12-phone` remains. Fixture directory:
  `./data/g17-smtp-helo-fallback`. Litterkeep client not tested; G17 remains
  RUNNING.

### 2026-09-25: G17 outbound SMTP 421 channel closure

- RFC 5321 §4.2.2 `421` теперь сохраняет результат `Deferred`, но отдельно
  помечает соединение как закрываемое. Обычный и implicit-TLS pool не посылают
  `RSET` в закрывающийся канал и не возвращают его в idle pool; следующая задача
  устанавливает новое соединение. Общее чтение SMTP reply и классификация кодов
  выделены в отдельный профильный модуль, чтобы исходный файл оставался в лимите
  300 строк.
- PASS: Windows Rust 1.97.1: 473 библиотечных + 1 бинарный тест, strict Clippy,
  fmt и diff check. Linux Docker Rust 1.97: 514 библиотечных + 1 бинарный тест,
  strict Clippy и doc-tests. Независимые plaintext/TLS SMTP test peers выдали
  421 и подтвердили отсутствие RSET и повторное подключение. Временный образ
  удалён; `litterkeep-g12-phone` оставлен. Данные этапа: `./data/g17-smtp-421-channel-close`.
  Litterkeep-клиент не проверялся; G17 остаётся RUNNING.

### 2026-09-25: G17 outbound SMTP reply phase semantics

- Reply success now follows SMTP command phase instead of treating every 2yz
  and 3yz as generic success. `354` is accepted only for DATA; greeting, QUIT
  and AUTH use their phase-specific success replies. MAIL/RCPT/final DATA/RSET
  accept positive completion codes while unexpected 3yz fails closed. Existing
  4yz deferred and 5yz permanent mapping remains. Multiline reply status codes
  must remain identical across all lines.
- PASS: Windows Rust 1.97.1 suite, 470 library + 1 binary test, strict Clippy,
  fmt, Python compile and diff check. Linux Docker Rust 1.97 test target, strict
  Clippy, 511 library + 1 binary test and doc-tests. Independent runtime peer
  returned 354 and 221 to MAIL and confirmed no RCPT followed; prior outbound
  SIZE, 8BITMIME and reply-boundary cases passed in the same run. Fixtures:
  `./data/g17-smtp-reply-semantics`. Temporary images removed; only pre-existing
  `litterkeep-g12-phone` remains. Litterkeep client not tested; G17 remains
  RUNNING.

### 2026-09-25: G17 outbound SMTP SIZE declaration

- Outbound ESMTP now parses the RFC 1870 `SIZE` keyword, optional numeric
  maximum and zero/unlimited form. When advertised it sends exact message
  octets in `MAIL FROM SIZE=`, including the terminal CRLF added to DATA but
  excluding dot-stuffing and the SMTP terminator. An advertised fixed maximum
  smaller than the message yields permanent failure before MAIL. Plain and
  implicit-TLS paths share the command builder; TLS regression combines SIZE
  with 8BITMIME.
- PASS: Windows Rust 1.97.1 suite, 468 library + 1 binary test, strict Clippy,
  fmt, Python compile and diff check. Linux Docker Rust 1.97 test target, strict
  Clippy, 509 library + 1 binary test and doc-tests. Independent runtime peer
  verifies declaration, omitted SIZE when unavailable, maximum rejection and
  existing 8BITMIME/reply-limit cases. Fixture:
  `./data/g17-smtp-size-outbound`. Litterkeep client not tested; G17 remains
  RUNNING.

### 2026-09-25: G17 outbound SMTP reply-line bounds

- Outbound SMTP reads greeting, command replies and multiline EHLO lines through
  one bounded reader. It accepts at most 512 octets including CRLF and rejects
  incomplete CRLF or oversized lines without growing its line buffer beyond the
  RFC limit.
- Unit tests cover exact 512, 513 and malformed LF. The independent SMTP peer
  acceptance covers 512-octet EHLO acceptance and pre-MAIL rejection of
  oversized greeting and EHLO responses. Existing 8BITMIME cases reran too.
- PASS: Windows Rust 1.97.1, 461 library + 1 binary test, strict Clippy, fmt,
  Python compile and diff check. Linux Docker Rust 1.97 test target: strict
  Clippy, 502 library + 1 binary test and doc-tests. Independent SMTP acceptance
  passed. Files remain under 300 lines; no numeric direct-index matches in the
  changed protocol/test files. Temporary images and test containers removed;
  only pre-existing `litterkeep-g12-phone` remains. Fixtures are in
  `./data/g17-smtp-reply-limit`. Litterkeep client not tested; G17 remains
  RUNNING.

### 2026-09-25: G17 outbound SMTP 8BITMIME negotiation

- Outbound transport now reads the complete multiline EHLO response into typed
  extension capabilities. A message with high-bit MIME body octets uses
  `MAIL ... BODY=8BITMIME` only when the peer advertised the extension; otherwise
  delivery is a permanent failure before MAIL. High-bit headers are rejected
  because they require SMTPUTF8, which remains unsupported.
- Common ordinary and implicit-TLS paths share this profile. Added unit checks
  for case-insensitive multiline EHLO parsing and body/header octet distinction.
  Independent `tests/blackbox/smtp_outbound_8bitmime.py` verifies exact UTF-8
  MIME 8bit payload bytes and refusal without an advertised extension.
- PASS: Windows Rust 1.97.1 suite, 458 library + 1 binary test, strict Clippy,
  fmt and diff check. Linux Docker Rust 1.97 test target: strict Clippy, 499
  library + 1 binary test and doc-tests. Independent 8BITMIME, DATA line-limit
  and dot-transparency peer acceptance passed. Python compile and line-count
  audit passed. Temporary images removed; only pre-existing
  `litterkeep-g12-phone` remains. Stage fixtures are in
  `./data/g17-smtp-8bitmime-outbound`. Litterkeep client not tested; G17 remains
  RUNNING.

### 2026-09-25: G17 outbound SMTP line profile checkpoint

- RFC 5321 §4.5.3.1.6 requires message text lines at most 1000 octets including
  CRLF, excluding the extra transparency dot. Outbound ordinary and implicit-TLS
  SMTP now validate CRLF framing and line bounds before MAIL; invalid message
  data returns permanent failure without starting an envelope.
- Unit regression covers 1000/1001 octet boundaries and bare CR/LF. New
  `tests/blackbox/smtp_outbound_line_profile.py` independently verifies a valid
  1000-octet line reaches the peer unchanged and a 1001-octet line is rejected
  before MAIL. The separate dot-transparency peer acceptance was rerun too.
- PASS: Linux Docker Rust 1.97 test target, strict Clippy, 494 library + 1
  binary test and doc-tests; both independent SMTP wire tests pass. Windows
  Rust 1.97.1 suite passed with 453 library + 1 binary test, strict Clippy,
  fmt and diff check. Python compile and line-count audit passed. Temporary
  Docker images removed; no stage containers were created and
  `litterkeep-g12-phone` was preserved. Stage fixtures remain under
  `./data/g17-sieve-vacation-qp-encoder-final`. G17 remains RUNNING.

### 2026-09-25: G17 RFC 5321 outbound SMTP transparency checkpoint

- RFC 5321 §4.5.2 требует удваивать точку в начале каждой строки SMTP DATA,
  чтобы содержимое не могло завершить транзакцию раньше времени. Общий
  `outbound::write_data` теперь применяет transparency и передаёт DATA
  terminator отдельно; обычный и TLS transport используют этот путь.
- Добавлены unit regression и независимый
  `tests/blackbox/smtp_outbound_dot_transparency.py`: Linux CLI отправляет
  message fixture на отдельный SMTP peer со строками `.`, `..two` и `.end`;
  peer снимает dot-stuffing и подтверждает точное совпадение octets плюс
  корректный завершающий CRLF.
- PASS: Windows targeted unit test, `cargo fmt --check`, Python compile и diff
  check. Linux Docker Rust 1.97 test target пересобран: strict Clippy, 493
  library + 1 binary test и doc-tests; независимый SMTP peer acceptance PASS.
  Litterkeep-клиент не проверялся. Временные Docker images удалены, контейнеров
  этапа не создавалось; `litterkeep-g12-phone` сохранён. Fixture находится в
  `./data/g17-sieve-vacation-qp-encoder-final`.
- G17 остаётся RUNNING.

### 2026-09-25: G17 outbound quoted-printable vacation wire checkpoint

- Добавлен независимый `tests/blackbox/sieve_vacation_qp_encoder.py`. Через
  ManageSieve задаётся UTF-8 vacation reason с пробелами и TAB; Alice отправляет
  trigger через SMTP STARTTLS, после остановки владельца Store durable queue
  дренируется отдельным Linux процессом на независимый SMTP peer. Peer-пayload
  независимо декодируется и сравнивается byte-for-byte; проверяются `=20`,
  `=09` и строки не длиннее 76 октетов. Litterkeep-клиент не проверялся.
- Сквозной тест обнаружил лишний пустой CRLF на исходящем SMTP DATA. Исправлен
  общий `outbound::write_data`, используемый обычным и implicit-TLS транспортом;
  добавлен regression test на единственный завершающий CRLF.
- PASS: Windows Rust 1.97.1 `cargo test --locked` (450 library + 1 binary),
  strict Clippy, fmt, diff check и Python compile до добавления последнего
  unit regression; затем Docker Linux Rust 1.97 test target пересобран без
  Cargo cache и прошёл Clippy, 492 library + 1 binary и doc-tests. Полный
  independent ManageSieve -> SMTP -> queue -> peer acceptance прошёл на
  runtime image. Stage data сохранена в
  `./data/g17-sieve-vacation-qp-encoder-final`; предыдущий stage после
  неудачных повторов тоже сохранён. Временные Docker containers и оба image
  tags удалены, сохранён ранее существовавший `litterkeep-g12-phone`.
  G17 остаётся RUNNING.

### 2026-09-25: G17 RFC 2045 Content-Transfer-Encoding comments over wire

- Добавлен независимый `tests/blackbox/mime_cte_comments.py`. SMTP STARTTLS
  доставляет Base64 MIME part с вложенным RFC 822 comment перед CTE, escaped
  right parenthesis и trailing comment. IMAP STARTTLS подтверждает
  BODYSTRUCTURE `BASE64`, точные decoded bytes через `BINARY.PEEK[1]` и
  сохранение исходного RFC822 сообщения.
- PASS: Python compile и Linux Docker acceptance на release binary test image
  с bind mount `./data/g17-mime-cte-comments-wire`. Rust source не менялся,
  Docker Cargo layers переиспользованы из cache, Windows suite не
  перезапускался. Проверен независимый клиент, не Litterkeep. Временные
  container/image удалены; остался ранее существовавший
  `litterkeep-g12-phone`. G17 остаётся RUNNING.

### 2026-09-25: G17 RFC 2045 7bit/8bit line-data wire profile

- Добавлен независимый `tests/blackbox/mime_line_data_profile.py`. Через
  IMAP STARTTLS APPEND и BINARY.PEEK проверены 998 против 999 октетов,
  высокие октеты в 8bit и отказ для 7bit, NUL в обоих профилях, bare CR и
  bare LF. Для двух malformed line-ending cases использован raw synchronizing
  literal: выяснилось, что стандартная Python `imaplib.append()` заранее
  канонизирует CR/LF и непригодна для таких fixtures.
- PASS: Python compile и независимый Linux acceptance на release binary из
  Docker test image с bind mount `./data/g17-mime-line-profile-wire`.
  Docker build переиспользовал cached Rust build/test layers; Rust source не
  менялся, Windows Cargo suite не перезапускался. Это IMAP storage/decode
  acceptance, не проверка SMTP DATA для malformed MIME. Временный контейнер и
  image tag удалены; `docker ps -a` оставил только ранее существовавший
  `litterkeep-g12-phone`. G17 остаётся RUNNING.

### 2026-09-25: G17 RFC 2045 quoted-printable padding over wire

- Добавлен независимый `tests/blackbox/mime_quoted_printable_padding.py`.
  SMTP STARTTLS отправляет QP text с буквальными пробелами и TAB на концах
  hard/soft lines, encoded `=20` перед padding и soft break. IMAP STARTTLS
  `BINARY.PEEK[1]` сравнивает все decoded octets с ожидаемым результатом.
  В сетевом тесте подтверждены RFC 2045 §§6.7 padding и soft-break правила;
  encoder whitespace и encoded `=09` остаются unit-only.
- PASS: Python compile и независимый acceptance на Linux release binary из
  Docker test image с bind mount `./data/g17-mime-qp-padding-wire`. Rust
  исходники не менялись, поэтому Rust suite не перезапускался; его последний
  результат относится к неизменённому source. Проверен независимый клиент,
  не Litterkeep. Временный контейнер и image tag удалены;
  `docker ps -a` оставил только ранее существовавший
  `litterkeep-g12-phone`. G17 остаётся RUNNING.

### 2026-09-25: G17 RFC 2045 malformed quoted-printable wire recovery

- Добавлен независимый `tests/blackbox/mime_quoted_printable_recovery.py`.
  SMTP STARTTLS передаёт text/plain QP body с некорректным `=G1` и неполным
  `=A`; IMAP STARTTLS `BINARY.PEEK[1]` подтверждает точные decoded octets,
  сохраняя escape-последовательности. Это проверяет tolerant incoming MIME
  decoder, не строгую Sieve `:mime` validation.
- PASS: Python compile и независимый acceptance на актуальном Linux release
  binary из Docker test image с отдельным bind mount
  `./data/g17-mime-qp-recovery-wire`. Rust исходники не менялись, поэтому
  Windows suite и Linux test-stage не перезапускались; предыдущий Rust suite
  остаётся текущим для неизменённого source. Litterkeep не проверялся.
  Временный контейнер и image tag удалены; `docker ps -a` оставил только
  ранее существовавший `litterkeep-g12-phone`. G17 остаётся RUNNING.

### 2026-09-25: G17 RFC 2045 default Content-Type wire checkpoint

- Добавлен независимый `tests/blackbox/mime_default_content_type.py`: через
  SMTP STARTTLS отправляет headerless RFC 822 сообщение и сообщение с
  синтаксически повреждённым Content-Type. IMAP STARTTLS проверяет
  BODYSTRUCTURE `TEXT/PLAIN`, неизменность исходных байтов и то, что сервер
  не вставил отсутствовавшее поле.
- PASS: Windows Rust 1.97.1 `cargo test --all-targets --locked` (450 library
  + 1 binary), strict Clippy, fmt, diff и Python compile. Linux test image
  собран из текущего checkout; независимый acceptance пройден на актуальном
  release binary с отдельным bind mount
  `./data/g17-mime-default-content-type-byte-proof`.
  Проверен именно локальный независимый клиент, не Litterkeep. Временный
  контейнер и image tag удалены; `docker ps -a` оставил только
  `litterkeep-g12-phone`. Stage data сохранена. Duplicate Content-Type
  rejection и US-ASCII body decoding остаются unit-only. G17 остаётся RUNNING.

---

[GOAL.md](../../GOAL.md) · [Навигация по документации](../README.md)
