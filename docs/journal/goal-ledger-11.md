# Goal ledger, часть 11 из 27

Фрагмент хронологического журнала [GOAL.md](../../GOAL.md): записи 271-301
в исходном порядке файла. Записи отражают состояние на дату записи.

### 2026-09-26: G17 RFC 2231 case-insensitive percent escapes, PARTIAL

- MIME extended parameters теперь принимают lowercase и mixed-case
  hexadecimal digits в `%HH`. RFC 2231 использует ABNF HEXDIG, где буквенные
  terminals нечувствительны к регистру. Удалено прежнее неверное ожидание,
  запрещавшее `%2a`; malformed non-hex escapes всё ещё отвергаются.
- PASS: Windows Rust 1.97.1 fmt, 562 библиотечных и 1 бинарный тест, strict
  Clippy; Linux Docker Rust 1.97 release build, strict Clippy, 613 библиотечных
  и 1 бинарный тест, doc-tests. Временный test image удалён и проверен на
  отсутствие. Отдельный Linux runtime-контейнер принял IMAP implicit TLS,
  LOGIN, APPEND и BODYSTRUCTURE FETCH от независимого `imaplib`; смешанные
  lowercase/uppercase escapes декодированы в filename, исходные RFC822 октеты
  совпали. Runtime-контейнер и оба временных образа удалены и проверены на
  отсутствие; `./data/g17-rfc2231-lowercase-wire` с acceptance состоянием
  сохранён. Litterkeep app interoperability не проверялась. G17 остаётся ACTIVE.

### 2026-09-26: G17 RFC 6532 encoded message/global ranges, PARTIAL

- `message/global` теперь декодирует Base64 и quoted-printable до разбора
  вложенного сообщения. Decoded bytes принадлежат отдельному `Arc` source;
  offsets узлов разрешаются относительно владельца и не смешиваются с
  исходными encoded offsets. Unknown CTE остаётся opaque
  `application/octet-stream` согласно MIME fallback.
- IMAP part resolver различает сам part и embedded message: `BODY[1]`
  возвращает сохранённое encoded body, `BODY[1.1]` выбирает decoded nested
  part, `BODY[1.HEADER]` читает заголовки embedded message. Проверены также
  nested BINARY и part numbering для multipart-вложения. Это unit evidence;
  независимый network black-box и Litterkeep acceptance ещё не выполнялись.
- Целевые IMAP/MIME тесты и strict Clippy прошли на Windows Rust 1.97.1.
  Полный Windows набор: 561 библиотечный и 1 бинарный тест, fmt и strict
  Clippy прошли. Linux Docker Rust 1.97: release build, strict Clippy,
  612 библиотечных и 1 бинарный тест и doc-tests прошли. Временный test image
  удалён; контейнер не создавался. Независимый сетевой black-box и Litterkeep
  acceptance не выполнялись. Goal остаётся ACTIVE.

### 2026-09-26: G17 RFC 6532 message/global MIME и IMAP BODYSTRUCTURE, PARTIAL

- MIME media type теперь различает `message/global` enum-вариантом. Для
  identity CTE (`7bit`, `8bit`, `binary`) сохраняется вложенное сообщение с
  UTF-8 полями заголовка; IMAP `BODYSTRUCTURE` выдаёт тип `MESSAGE/GLOBAL`, а
  BODY HEADER selection принимает путь к его внутреннему сообщению.
- Изначальный срез поддерживал только identity CTE и не имел модели ranges
  для отдельно декодированного сообщения. Реализация расширена в checkpoint-е
  выше: Base64 и quoted-printable теперь разбираются через отдельный Arc
  source, а неизвестный CTE остаётся непрозрачным fallback. IMAP4rev2 всё ещё
  не рекламируется. Сетевой клиент и Litterkeep acceptance не выполнялись.
- Предыдущая проверка identity-only superseded тестами и gate-ами checkpoint-а
  выше. G17 остаётся активной.

### 2026-09-26: G17 RFC 2045 quoted-printable soft-break whitespace, PASS

- Исправлена ошибочная потеря буквальных SP/TAB перед `=CRLF`: по RFC 2045
  §6.7 эти octets входят в `qp-segment` и являются содержимым, не transport
  padding. Padding после последнего символа hard line продолжает удаляться.
  Тот же корректный случай теперь проходит строгий Sieve `:mime` validator.
  Этим исправлены неверные ожидания двух checkpoint-ов от 2026-09-25 ниже.
- Unit-векторы проверяют пример RFC, safe/hex octets, hard-line padding и
  77-октетный malformed input без усечения. Независимые SMTP STARTTLS -> IMAP
  STARTTLS BINARY.PEEK сравнил весь decoded body; ManageSieve CHECKSCRIPT
  подтвердил принятие soft break с предшествующим SP. Клиент Litterkeep не
  проверялся.
- PASS: Windows Rust 1.97.1 `cargo fmt --check`, 552 библиотечных и 1
  бинарный тест, strict Clippy. Linux Docker Rust 1.97 strict Clippy, release
  build, 603 библиотечных и 1 бинарный тест, doc-tests. Временные container и
  test image удалены; acceptance данные сохранены в
  `./data/g17-mime-qp-soft-break-wire`. G17 остаётся активной.

### 2026-09-26: G17 RFC 5321 SMTP reply без текста, PASS

- Исходящий SMTP-клиент принимает финальные ответы из трёх цифр с CRLF и
  ответы с пустым текстом после пробела; multiline separator и strict CRLF
  сохранены. Он также сохраняет обработку будущих числовых кодов по первому
  разряду, не ограничивая диапазон только известной таблицей ответов.
- Приёмка: `outbound_bare_reply_tests::delivers_when_peer_omits_reply_text`
  использует независимый TCP peer и проверяет коды 220, 250, 354 и 221 по
  всему пути доставки. Unit-тесты покрывают bare code, пустой текст,
  continuation, нецифровой code и LF-only framing, а отдельная регрессия
  сохраняет поддержку будущего положительного кода 299 по первому разряду.
  PASS: Windows Rust 1.97.1 fmt, strict Clippy, 548 библиотечных и 1 бинарный
  тест; Linux Docker Rust 1.97 strict Clippy, 599 библиотечных и 1 бинарный
  тест, doc-tests. Тестовый образ удалён; Litterkeep interoperability не
  проверялась. G17 остаётся активной.

### 2026-09-26: G17 RFC 5321 неизвестная SMTP-команда и разделение 500/501, PASS

- Парсер отличает неизвестный verb от неверного синтаксиса аргумента
  распознанной команды. Неизвестная команда получает 500, а неверные
  аргументы DATA и некорректное разделение TAB получают 501. Обработка
  продолжается в том же соединении.
- PASS: Windows Rust 1.97.1: 545 библиотечных и 1 бинарный тест. Linux Docker
  Rust 1.97: strict Clippy, 596 библиотечных и 1 бинарный тест и doc-tests.
  Повторяемый `tests/blackbox/smtp_unknown_command.py` на Linux raw-TCP проверил
  приветствие, WUT/500, DATA с аргументом и TAB/501, NOOP/250 и QUIT/221 в
  одной сессии. Litterkeep-клиент не проверялся.
  Тестовый контейнер и оба уникальных образа удалены; данные и TLS fixture
  оставлены в `./data/g18-smtp-unknown-command`. G17 остаётся активной.

### 2026-09-26: G17 RFC 5321 server command and DATA block timeouts, PASS

- RFC 5321 §4.5.3.2.7 command idle keeps its five-minute interval; §4.5.3.2.5
  DATA inactivity now uses a separate three-minute deadline. The DATA clock is
  tied to socket reads, not parsing of buffered lines, preventing stale buffered
  content from refreshing an incomplete block. Worker ownership and pending
  replies remain outside these timeouts.
- PASS: Windows Rust 1.97.1 fmt, 544 library + 1 binary tests and strict
  Clippy. Linux Docker Rust 1.97 strict Clippy, 595 library + 1 binary tests,
  and doc-tests. New Linux lifecycle tests verify command and DATA boundaries,
  cancellation of the lease at deadline, pending-worker retention, and that
  parsing stale complete lines does not refresh the timer for a partial block.
  Independent STARTTLS runtime authenticated Alice and verified 235 AUTH, MAIL
  250, RCPT 250, DATA 354, then disconnected with an unfinished DATA body.
  Wall-clock 180-second expiry was not observed; litterkeep interoperability
  was not tested. Test container and both image tags removed; PKI/accounts stay
  under `./data/g17-smtp-data-timeouts`. G17 remains active.

### 2026-09-26: G15 RFC 4954 AUTH continuation semantics correction, PASS

- Superseded the preceding checkpoint after RFC review: §4 defines Base64 client
  responses and `*` cancellation, not arbitrary SMTP command interruption.
  During AUTH continuation, `NOOP` and nested `AUTH` are therefore rejected as
  invalid Base64 responses with 501; the following separate NOOP is processed
  normally. Earlier T94 is marked SUPERSEDED; T95 replaces it.
- PASS: Windows Rust 1.97.1 fmt, 544 library + 1 binary tests and strict
  Clippy. Linux Docker Rust 1.97 strict Clippy, 595 library + 1 binary tests
  and doc-tests. Independent STARTTLS black-box verifies both invalid response
  lines, 501 replies, command recovery, explicit cancellation, oversized line,
  and a later successful continuation login. Test container and unique image
  tags removed; generated PKI and accounts remain under `./data/g15-auth-interrupt`.
  Litterkeep app interoperability was not tested; G15 remains active.

### 2026-09-26: G15 RFC 4954 continuation line limit, PASS

- SMTP SASL PLAIN continuation now shares the 512-octet RFC 5321 command-line
  bound. Overlong response returns 500 and terminates only the pending auth
  exchange; the following NOOP is parsed normally.
- PASS: Windows Rust 1.97.1 fmt, 544 library + 1 binary tests and strict Clippy;
  Linux Docker Rust 1.97 strict Clippy, 591 library + 1 binary tests and
  doc-tests. Independent Python smtplib over STARTTLS sent a 513-octet
  continuation, received 500, and confirmed NOOP 250 plus successful subsequent
  AUTH flows. Temporary container and unique image tags removed; shared stage
  fixture under `./data/g15-auth-plain-continuation` retained. G15 remains active.

### 2026-09-26: G15 RFC 4954 AUTH PLAIN continuation, PASS

- AUTH PLAIN now accepts optional initial response. Without it the connection
  owner records a typed continuation state and sends the required empty
  `334 ` challenge. A single client response continues SASL; `*` cancellation
  and invalid Base64 receive 501 and return the session to command mode.
  Existing async storage-owner credential verification remains unchanged.
- PASS: Windows Rust 1.97.1 fmt, 544 library + 1 binary tests, strict Clippy;
  Linux Docker Rust 1.97 strict Clippy, 591 library + 1 binary tests and
  doc-tests. Independent Python `smtplib` over STARTTLS verified empty
  challenge, cancel, invalid response and NOOP recovery, successful continuation
  login, repeat-auth 503, and successful initial-response login. Stage container
  and unique image tags are removed; generated PKI and randomized credential
  fixture remain under `./data/g15-auth-plain-continuation`. App/Litterkeep
  interoperability was not tested. G15 remains active.

### 2026-09-26: G15 RFC 5321 EHLO and HELO argument grammar, PASS

- Greeting argument validation is separated into `smtp/greeting.rs`:
  HELO requires one DNS Domain; EHLO accepts one DNS Domain or address-literal.
  Multiple words, malformed DNS labels, missing values, repeated/trailing SP,
  and HTAB are rejected. Unit tests cover IPv4 and IPv6 literal distinction.
- PASS: Windows Rust 1.97.1 fmt, 542 library + 1 binary tests, strict Clippy;
  Linux Docker Rust 1.97 strict Clippy, 589 library + 1 binary tests and
  doc-tests; independent raw-TCP acceptance rejected seven malformed greetings
  and accepted DNS HELO/EHLO plus IPv6 EHLO. Temporary container removed and
  `./data/g15-smtp-greeting` retained. A pre-existing image-tag collision was
  detected after the test build: `litterkeep-server:g15-smtp-greeting` now points
  to the verified runtime from this source; its previous image digest was not
  available for restoration. The separate `litterkeep-linux-test:g15-smtp-greeting`
  image remains untouched. Litterkeep app interoperability was not tested.
  G15 remains active.

### 2026-09-26: G15 RFC 5321 ESMTP parameter separators, PASS

- После reverse/forward path парсер принимает только RFC separator `SP`;
  отклоняет HTAB, повторный SP и завершающий SP. Корректные несколько MAIL
  параметров с одиночным SP сохранены. Регрессии разделены по parser- и
  raw-TCP уровням.
- PASS: Windows Rust 1.97.1 fmt, 539 library + 1 binary tests и strict Clippy;
  Linux Docker Rust 1.97 strict Clippy, 586 library + 1 binary tests и
  doc-tests. Независимый Linux raw-TCP клиент получил 501 для пяти неверных
  вариантов и 250 для валидного MAIL/RCPT, затем завершил сессию. Временные
  контейнер и образы удалены; fixture `./data/g15-smtp-path-colon-whitespace`
  сохранён. Совместимость приложения Litterkeep не проверялась. G15 активна.

### 2026-09-26: G15 RFC 5321 path delimiter whitespace, PASS

- SMTP parser no longer trims whitespace after `MAIL FROM:` or `RCPT TO:`;
  path must immediately follow the command colon. Unit coverage checks SP and
  HTAB for both commands and retains valid paths with MAIL parameters.
- PASS: Windows Rust 1.97.1 fmt, 538 library + 1 binary tests, strict Clippy;
  Linux Docker Rust 1.97 release build, strict Clippy, 585 library + 1 binary
  tests and doc-tests. Independent raw-TCP blackbox rejected all four malformed
  commands with 501, then accepted valid MAIL/RCPT and completed RSET/QUIT in
  the same session. Temporary container and stage image tags are removed;
  `./data/g15-smtp-path-colon-whitespace` is retained. Litterkeep client
  interoperability was not tested. G15 remains active.

### 2026-09-26: G17 STORE and APPEND flag-list boundaries, PASS

- STORE no longer discards parentheses while collecting flags; it validates the
  exact parenthesized or unparenthesized form, requires atom flags, and rejects
  unbalanced or nested lists. APPEND reuses the same strict parenthesized parser
  and rejects quoted flag atoms.
- PASS: Windows Rust 1.97.1 strict Clippy, 530 library + 1 binary tests, fmt,
  Python syntax and diff checks. Linux Docker Rust 1.97 strict Clippy, 577
  library + 1 binary tests and doc-tests; independent STARTTLS acceptance
  received tagged BAD for malformed STORE forms and quoted APPEND flag before
  literal continuation. Temporary image and container removed; existing
  containers untouched and `./data/g17-imap-malformed-utf8` preserved. G17
  remains ACTIVE.

### 2026-09-26: G17 LIST pattern production, PASS

- Basic LIST validates reference as astring and pattern as RFC list-mailbox:
  bare `%`, `*`, and `]` remain valid; other atom-specials need quoted form.
- PASS: Windows Rust 1.97.1 strict Clippy, 527 library + 1 binary tests, fmt,
  Python syntax and diff checks. Linux Docker Rust 1.97 strict Clippy, 574
  library + 1 binary tests and doc-tests; independent STARTTLS acceptance
  rejected bare `{` and accepted a bare `*` pattern with normal completion.
  Temporary container and image removed; existing containers untouched, and
  `./data/g17-imap-malformed-utf8` preserved. G17 remains ACTIVE.

### 2026-09-26: G17 LOGIN and mailbox astring validation, PASS

- LOGIN username/password and SELECT/EXAMINE mailbox require either a valid
  `ASTRING-CHAR` atom or a lexer-validated quoted string. LOGIN rejects extra
  arguments. `]` remains valid; `%`, `*`, braces, quote, and backslash require
  quoted form in these astring contexts.
- PASS: Windows Rust 1.97.1 strict Clippy, 525 library + 1 binary tests, fmt,
  Python syntax and diff checks. Linux Docker Rust 1.97 strict Clippy, 572
  library + 1 binary tests and doc-tests; independent STARTTLS acceptance
  rejected an unquoted `%` in LOGIN, then completed the remaining grammar suite
  and authentication. Temporary image and container removed, pre-existing
  containers untouched, fixture `./data/g17-imap-malformed-utf8` preserved.
  G17 remains ACTIVE; not every astring argument production is migrated yet.

### 2026-09-26: G17 command verb token boundaries, PASS

- Top-level IMAP argument extraction no longer skips list delimiters; command
  verbs and UID subcommands require atom tokens instead of quoted strings.
  Added parser regressions and independent wire cases for both invalid forms.
- PASS: Windows Rust 1.97.1 strict Clippy, 523 library + 1 binary tests, fmt,
  Python syntax and diff checks. Linux Docker Rust 1.97 strict Clippy, 570
  library + 1 binary tests and doc-tests; independent STARTTLS acceptance
  rejected parenthesized and quoted NOOP verbs with tagged BAD and continued
  the session successfully. Temporary image and container removed; fixture
  `./data/g17-imap-malformed-utf8` preserved. G17 remains ACTIVE.

### 2026-09-26: G17 корректная грамматика command tag, PASS

- Предыдущее исключение `]` из command tag было ошибочным: RFC 9051 tag
  использует `ASTRING-CHAR`, где `]` разрешён, и исключает `+`. Parser и
  malformed-UTF-8 sanitizer теперь используют ту же production.
- PASS: Windows Rust 1.97.1 strict Clippy, 520 library + 1 binary tests,
  fmt, Python syntax и diff checks. Linux Docker Rust 1.97 strict Clippy, 567
  library + 1 binary tests и doc-tests; independent STARTTLS wire acceptance
  прошёл valid `A]8` NOOP, tagged malformed-UTF8 error для `A]7`, и untagged
  BAD для запрещённого `A+8`. Временный image и контейнер удалены, остальные
  контейнеры не затронуты, fixture `./data/g17-imap-malformed-utf8` сохранена.
  G17 остаётся ACTIVE.

### 2026-09-26: G17 embedded quote in atom, PASS

- Tokenizer rejects a double quote embedded in an unquoted atom. Quoted strings
  remain a separate token form. Unit test and independent STARTTLS wire test
  require tagged BAD and a usable session afterwards. This is a narrow RFC 9051
  grammar correction, not full atom-special handling.
- PASS: Windows Rust 1.97.1 strict Clippy, 517 library + 1 binary tests,
  format check, and Python syntax compilation. Linux Rust 1.97 Docker strict
  Clippy and 564 library + 1 binary tests plus doc-tests pass. Independent
  STARTTLS black-box grammar acceptance passed, including BAD for the embedded
  quote followed by a successful NOOP in the same session. Both stage image
  tags and the acceptance container were removed; inventory contains only
  pre-existing containers. Fixture `./data/g17-imap-malformed-utf8` remains.
  G17 remains ACTIVE; this does not implement full IMAP4rev2 atom contexts.

### 2026-09-26: G17 IMAP command SP and CTL grammar, PASS

- IMAP command lexer больше не нормализует HTAB и другие whitespace octets в
  разделитель: между command components принимается только SP. Управляющие
  octets отвергаются в atom и quoted-string, кроме разрешённого HTAB внутри
  quoted-string; CR/LF/NUL там недопустимы. UTF-8 literals остаются отдельным
  сохранённым путём.
- PASS: Windows Rust 1.97.1 strict Clippy, 516 library + 1 binary tests,
  fmt, Python compile и diff check. Linux Docker Rust 1.97 strict Clippy,
  563 library + 1 binary tests и doc-tests; independent STARTTLS wire test
  подтвердил BAD для TAB между tag/NOOP и успешную следующую команду.
  Контейнер и образы удалены; `./data/g17-imap-malformed-utf8` сохранена.

### 2026-09-26: G17 IMAP4rev1 high-bit atom rejection, PASS

- IMAP4rev1 lexer теперь отвергает UTF-8 high-bit characters внутри atom;
  прежнее принятие незакавыченного username противоречило заявленному профилю.
  UTF-8 synchronizing SEARCH literals остаются отдельной разрешённой формой.
  Unit и независимый STARTTLS acceptance подтвердили tagged BAD и сохранение
  последующей сессии.
- PASS: Windows Rust 1.97.1 strict Clippy, 514 library + 1 binary tests,
  fmt, Python compile и diff check. Linux Docker Rust 1.97 strict Clippy,
  561 library + 1 binary tests и doc-tests; independent runtime black-box
  PASS. Этапные образы и контейнер удалены; `./data/g17-imap-malformed-utf8`
  сохранена. UTF8=ACCEPT и IMAP4rev2 всё ещё не заявлены.

### 2026-09-25: G17 IMAP resp-special tag sanitization, SUPERSEDED

- Исторический тест проверял неверное утверждение, будто `]` запрещён в tag.
  Последующая RFC-сверка показала отличие `tag` от `atom`; production исправлена
  отдельным checkpoint-ом от 2026-09-26 выше.
- PASS: Windows Rust 1.97.1 strict Clippy, 513 library + 1 binary tests,
  fmt, Python compile и diff check. Linux Docker Rust 1.97 strict Clippy,
  560 library + 1 binary tests и doc-tests; независимый runtime black-box
  PASS. Временные образы и контейнер удалены, `./data/g17-imap-malformed-utf8`
  сохранена. Это узкая корректировка error path, не реализация UTF8=ACCEPT.

### 2026-09-25: G17 IMAP malformed UTF-8 tagged error checkpoint, PASS

- IMAP сохраняет безопасный ASCII command tag, если строка содержит
  некорректную UTF-8 последовательность; invalid tag сам не отражается в ответе
  и использует звездочный untagged fallback. Независимый STARTTLS клиент
  отправил malformed UTF-8 в quoted LOGIN, получил tagged BAD, затем передал
  повреждённый tag и получил untagged BAD без отражения байтов; NOOP после
  обоих случаев подтвердил сохранение сессии.
- PASS: Windows Rust 1.97.1 cargo test --all-targets --locked (512 library +
  1 binary), strict Clippy, fmt, Python compile и diff check. Linux Docker Rust
  1.97 test target: strict Clippy, 559 library + 1 binary tests и doc-tests;
  независимый Linux runtime black-box прошёл. Созданные контейнер и оба image
  tags удалены, fixture ./data/g17-imap-malformed-utf8 сохранена. G17 остаётся
  ACTIVE; UTF8=ACCEPT и IMAP4rev2 не объявлены.

### 2026-09-25: G17 SMTP PIPELINING RFC 2920 checkpoint, PASS

- EHLO теперь рекламирует PIPELINING в plaintext, STARTTLS и TLS профилях.
  Независимая проверка в tests/blackbox/smtp_pipelining.py отправляет одним
  write MAIL, несуществующий RCPT, корректный RCPT и DATA, затем сверяет ответы
  по порядку (250/550/250/354), передаёт тело после 354 и находит сохранённое
  сообщение Bob независимым IMAP STARTTLS клиентом.
- PASS: Windows Rust 1.97.1 cargo test --all-targets --locked (510 library +
  1 binary), strict Clippy, fmt, py_compile и diff check. Linux Rust 1.97
  Docker test target прошёл strict Clippy, 557 library + 1 binary tests и
  doc-tests. Независимый runtime black-box прошёл на Docker Linux через
  STARTTLS/AUTH PLAIN. Временный контейнер и оба этапных image tags удалены;
  fixture data/g17-smtp-pipelining сохранена. Остальной G17 остаётся ACTIVE.

### 2026-09-25: G17 IMAP APPENDLIMIT checkpoint, PASS

- IMAP CAPABILITY now publishes the server-wide upload maximum as
  `APPENDLIMIT=26214400` octets. STATUS and LIST RETURN STATUS expose the same
  fixed limit; APPEND above it receives tagged `NO [TOOBIG]` before body bytes
  are accepted.
- PASS: Windows Rust 1.97.1 full suite (510 library + 1 binary), strict Clippy
  and formatting; Linux Rust 1.97 Docker target strict Clippy and 557 library +
  1 binary tests plus doc-tests. Independent STARTTLS checks verified CAPABILITY,
  over-limit APPEND rejection without uploading payload, STATUS APPENDLIMIT and
  LIST STATUS APPENDLIMIT. Test image/container removed; fixture
  `./data/g17-managesieve-capabilities` preserved. G17 remains ACTIVE.

### 2026-09-25: G17 IMAP quoted-pair syntax and tagged lexer errors, PARTIAL

- IMAP quoted strings now unescape only `\"` and `\\` as permitted by RFC 3501;
  other escaped characters are syntax errors. On tokenizer failure the parser
  preserves the command tag so BAD remains correlated rather than becoming
  `* BAD`.
- Independent STARTTLS `imaplib` acceptance sent an invalid quoted-pair in
  LOGIN, received tagged BAD, then completed NOOP and valid LOGIN on the same
  connection. Fixture: `./data/g17-managesieve-capabilities`. UTF8=ACCEPT and
  IMAP4rev2 remain unsupported and are not advertised.
- Follow-up closes that tokenizer defect: legacy IMAP4rev1 quoted strings reject
  raw high-bit characters, while a separately received UTF-8 SEARCH literal is
  injected as a typed value and does not pass through the quoted-string grammar.
  UTF8=ACCEPT and IMAP4rev2 remain unsupported and are not advertised.
- PASS: Windows Rust 1.97 full suite (510 library + 1 binary), strict Clippy and
  fmt. Linux Rust 1.97 Docker target passed strict Clippy and 557 library + 1
  binary tests plus doc-tests. Independent STARTTLS tests verified tagged BAD
  and session recovery for raw UTF-8 quoted LOGIN, ASCII BODY/UID literals,
  UTF-8 BODY literal and empty literal. Follow-up also parses multiple literals
  in one SEARCH command and preserves the subsequent pipelined command. Created
  container and image are removed after acceptance; fixture
  `./data/g17-managesieve-capabilities` is preserved. G17 remains ACTIVE.

### 2026-09-25: G17 Sieve vacation MIME quoted-printable network checks, SUPERSEDED BY T100

- Этот исторический прогон ошибочно считал SP перед soft break нарушением
  RFC 2045. Проверка исправлена и повторена в T100.
- PASS: Linux Rust 1.97 test-stage image использовал закэшированные успешные
  release build, strict Clippy и 552 library + 1 binary tests; независимый
  CHECKSCRIPT прошёл с credentials fixture `./data/g17-managesieve-capabilities`.
  Image tag и созданный контейнер удалены, данные оставлены. Это проверяет
  собственный сервер, не клиент Litterkeep и не полный MIME interoperability.
  G17 остаётся ACTIVE.

### 2026-09-25: G17 ManageSieve RFC 5804 TLS capability transitions, PARTIAL

- ManageSieve capabilities now reflect the security state: before STARTTLS
  the SASL list is empty; after TLS the server advertises PLAIN and removes
  STARTTLS. It reissues capabilities after TLS and successful AUTHENTICATE,
  adds escaped OWNER for the authenticated account, and rejects repeat
  STARTTLS with an explicit response in authenticated and unauthenticated
  sessions.
- Independent Linux socket acceptance passed plaintext greeting/CAPABILITY,
  STARTTLS, post-TLS greeting/CAPABILITY, PLAIN AUTHENTICATE, OWNER, post-auth
  CAPABILITY and repeated STARTTLS rejection. Fixture:
  `./data/g17-managesieve-capabilities`. This does not establish implicit-TLS
  network interoperability or compatibility with Litterkeep.
- PASS: Windows Rust 1.97.1 full suite and strict Clippy, fmt, Python syntax and
  diff checks; Linux Rust 1.97 Docker test target and independent ManageSieve
  socket acceptance. The test container and temporary image tag are removed
  after verification; fixture data is preserved. G17 remains ACTIVE.

### 2026-09-25: G17 IMAP SASL-IR grammar and TLS acceptance, PARTIAL

- IMAP `AUTHENTICATE PLAIN` now parses mechanism and initial response as
  `astring` forms, accepts atom and quoted values, and distinguishes absent
  response from SASL-IR `=` (present but empty). Empty PLAIN credentials return
  authentication failure without wedging the session. No new SASL mechanism or
  capability was added.
- Independent `imaplib` STARTTLS acceptance confirmed pre/post-TLS capability,
  continuation, atom SASL-IR, quoted mechanism/response, empty marker rejection,
  and continued NOOP after denial. Fixture: `./data/g17-imap-sasl-ir`.
- PASS: Windows Rust 1.97.1 full suite (507 library + 1 binary), strict Clippy,
  fmt and diff checks. Docker Linux Rust 1.97 test target passed strict Clippy,
  552 library + 1 binary tests and doc-tests. Docker wire acceptance passed.
  Test container and temporary image were removed; fixture data is retained.
  Other SASL mechanisms/channel binding and Litterkeep compatibility
  remain unverified. G17 remains ACTIVE.

### 2026-09-25: G17 forced SMTPUTF8-to-IMAP durable delivery, PARTIAL

- The opt-in `init-smtputf8-test` command creates a separate random-password
  acceptance account named `пользователь`; ordinary `init`, existing four
  accounts and their `test-accounts.tsv` bytes remain unchanged. The independent
  `smtp_smtputf8_delivery.py` client authenticated Alice over SMTP STARTTLS,
  forced a raw `MAIL ... SMTPUTF8` and UTF-8 RCPT despite SMTPUTF8 being absent
  from EHLO, then sent a base64 MIME attachment. IMAP STARTTLS authenticated
  the Unicode authcid using SASL PLAIN and fetched the committed message.
- The attachment octets matched exactly, SHA-256
  `7f4e114fb71bb6cf784bda9f0d77d06e3ccb15cfdc667bbad322dcef81da20f8`.
  After stopping and restarting the server against the same
  `./data/g17-smtputf8-delivery-optin`, a read-only IMAP pass recovered the same
  bytes.
- This proves the current internal Unicode local-part routing, durable Store
  key, SASL authcid, and MIME octet path together. It is deliberately not called
  standards-conforming SMTPUTF8 client interoperability: the test forces an
  extension that EHLO does not offer. SMTPUTF8 must remain unadvertised until
  complete RFC 6531 support, including IDNA domain handling. IMAP4rev2/UTF8
  capability conformance, Litterkeep compatibility, and other EAI cases remain
  unverified.
- PASS: Windows Rust 1.97.1 full suite (506 library + 1 binary), strict Clippy,
  fmt and diff checks; Python 3.14 byte-client syntax check. Linux Rust 1.97
  runtime built and passed initial plus post-restart SMTP-to-IMAP acceptance.
  Linux test target passed release build, strict Clippy, 551 library + 1 binary
  test and doc-tests. Python 3.14 syntax check and `git diff --check` passed.
  Temporary container and image tags were removed; `litterkeep-g12-phone` is
  preserved. G17 remains ACTIVE.

### 2026-09-25: G17 SMTPUTF8 independent recipient-policy socket checkpoint, PARTIAL

- Added `tests/blackbox/smtp_smtputf8_recipient_policy.py` as an independent
  byte-oriented TCP client. On a Linux runtime initialized under
  `./data/g17-smtputf8-recipient-policy`, it verified SMTPUTF8 is absent from
  EHLO, an unmarked UTF-8 RCPT receives 553, an unmarked UTF-8 reverse-path
  receives 501, and marked UTF-8 MAIL/RCPT reaches account lookup (550 for the
  deliberately nonexistent Unicode recipient). The expected response sequence
  confirms the MAIL/RCPT gates and UTF-8 path parsing on the actual listener.
- This is not a delivery proof: there is no Unicode test account in bootstrap,
  no accepted Unicode recipient, and no SMTP-to-IMAP message-byte assertion.
  IDNA and SMTPUTF8 EHLO remain unsupported; no Litterkeep client test.
- PASS: Python 3.14 `py_compile`; the independent socket test passed against a
  freshly initialized Linux Rust 1.97 runtime image. The exact test container was
  stopped and auto-removed, its temporary image tag was removed, and
  `litterkeep-g12-phone` was preserved. G17 remains ACTIVE.

---

[GOAL.md](../../GOAL.md) · [Навигация по документации](../README.md)
