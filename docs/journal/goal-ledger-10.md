# Goal ledger, часть 10 из 27

Фрагмент хронологического журнала [GOAL.md](../../GOAL.md): записи 246-270
в исходном порядке файла. Записи отражают состояние на дату записи.

### 2026-09-27: G17 POP3 and Sieve source responsibility split

- Свойства POP3 сообщения вынесены в отдельный `message_profile.rs`; maildrop
  теперь отвечает за snapshot, команды и отложенные удаления. UTF8/maildrop
  проверки вынесены из общего тестового файла в `message_tests.rs`, а Sieve
  grammar regressions отделены в `parser_tests.rs`.
- Поведение не менялось. Windows Rust 1.97.1: 629 library tests + 1 CLI test
  прошли, 1 внешний UCD test ignored; strict Clippy, rustfmt и diff-check прошли.
  Linux Docker Rust 1.97 test-stage: strict Clippy, 695 library tests + 1 CLI
  test прошли, 1 UCD test ignored, doc-tests прошли. Все Rust-файлы в `src`
  не превышают 300 строк; `mod.rs` отсутствует. Точный тестовый Docker image
  удалён, контейнер для этапа не создавался. Это структурная работа, она не
  добавляет RFC-покрытие; G17 и корневая цель остаются ACTIVE.

### 2026-09-27: G17 RFC 6856 USERAccepted is still AUTHORIZATION, correction

- Повторная сверка RFC 1939 §§3-4 и RFC 6856 §§2.1, 3.1 показала, что успешный
  `USER` не переводит POP3-сессию в новое протокольное состояние: до успешного
  PASS/AUTH она остаётся в AUTHORIZATION. Внутренняя фаза `UserAccepted` не
  является дополнительным RFC state. Прежние T160/T161 ошибочно исключали в ней
  `UTF8` и `LANG`; код и их acceptance были скорректированы.
- `UTF8` теперь разрешена в AUTHORIZATION до/после USER, а `LANG` в
  AUTHORIZATION до/после USER и в TRANSACTION. `NOOP` не меняется, поскольку
  RFC 1939 §5 ограничивает именно эту команду состоянием TRANSACTION.
- Unit regressions и независимые Linux STARTTLS peers проверяют обе команды
  после USER, credential-backend отказ от синтаксически корректного PASS,
  разрешённый SASL retry после неудачного PASS и завершение POP3-сеанса.
- Windows Rust 1.97.1: 629 library tests + 1 CLI test прошли, 1 внешний UCD
  test ignored без корпуса; strict Clippy, rustfmt, Python `py_compile` и
  `git diff --check` прошли. Linux Docker Rust 1.97 test-stage: strict Clippy,
  695 library tests + 1 CLI test прошли, 1 UCD test ignored, doc-tests прошли.
  Два независимых Linux STARTTLS peer acceptance-сценария прошли. Fixture
  `./data/acceptance-pop3-rfc6856-useraccepted-20260927` сохранена; точные
  временные Docker container/image удалены и их отсутствие проверено. Только
  независимый peer, не приложение Litterkeep. G17 остаётся ACTIVE.

### 2026-09-27: G17 RFC 1939 POP3 NOOP transaction-only state, PASS checkpoint

- RFC 1939 §5 разрешает `NOOP` только в TRANSACTION. POP3 FSM ошибочно
  возвращала `+OK` также в AUTHORIZATION и USERAccepted; теперь обе ранние
  попытки получают state error, а в TRANSACTION команда продолжает отвечать
  положительно.
- Unit regression и независимый Linux STARTTLS peer проверяют NOOP до USER,
  после USER, ответ credential backend на корректный PASS после второго NOOP,
  затем SASL PLAIN retry после отказа PASS, успешный NOOP после входа и QUIT.
- Windows Rust 1.97.1: 630 library tests (629 passed, 1 внешний UCD test
  ignored без корпуса) и 1 CLI test прошли; strict Clippy, rustfmt и
  `git diff --check` и Python `py_compile` прошли. Linux Docker test stage: 696 library tests
  (695 passed, 1 UCD test ignored), 1 CLI test, doc-tests и strict Clippy
  прошли. Независимый TLS acceptance прошёл. Fixture
  `./data/acceptance-pop3-noop-state-20260927` сохранена; временные Docker
  container и image удалены, отсутствие проверено. Litterkeep app не проверялось; полный
  POP3 профиль и G17 остаются ACTIVE.

### 2026-09-27: G17 RFC 1939 POP3 USER/PASS argument bounds, PASS checkpoint

- RFC 1939 §3 ограничивает каждый аргумент 40 символами, тогда как сервер до
  исправления ограничивал только общую строку в 255 октетов по RFC 2449 и
  принимал username длиной 248. Parser теперь отклоняет USER и PASS длиннее
  40 ASCII octетов, включая PASS с пробелами; предел 255 для прочих команд
  сохранён.
- Unit tests проверяют значения 40/41 и общий размер команды 255/256. Новый
  независимый Linux POP3 STARTTLS acceptance дополнительно проверяет отказ
  больших USER/PASS, успешную аутентификацию следующим корректным обменом и
  STAT/QUIT.
- Windows Rust 1.97.1: 629 library tests (628 passed, 1 внешний UCD test
  ignored без корпуса) и 1 CLI test прошли; strict Clippy, rustfmt, Python
  `py_compile` и `git diff --check` прошли. Linux Docker test stage: 695
  library tests (694 passed, 1 UCD test ignored), 1 CLI test, doc-tests и strict
  Clippy прошли. Независимый TLS acceptance прошёл. Fixture
  `./data/acceptance-pop3-credential-limit-20260927` сохранена; точные runtime
  container и test image удалены, отсутствие проверено. Проверялся независимый
  peer, не Litterkeep app; общий POP3 профиль и G17 остаются ACTIVE.

### 2026-09-27: G17 RFC 6856 LANG authorization and transaction states, SUPERSEDED BY T164

- Первоначальный вывод считал USERAccepted отдельным wire-state и ошибочно
  применял RFC6856 таблицу LANG без учёта состояний RFC1939. T164 исправляет
  разбор: USERAccepted остаётся частью AUTHORIZATION.
- Ранее выполненные тесты точно фиксируют прежнее поведение, но не являются
  подтверждением актуального RFC-поведения; исправленный unit/wire acceptance
  приведён в T164.
- Windows Rust 1.97.1: 626 library tests и 1 CLI test прошли, 1 внешний UCD
  test ignored без корпуса; strict Clippy, rustfmt, Python `py_compile` и
  `git diff --check` прошли. Linux Docker test stage: strict Clippy, 692 library
  tests и 1 CLI test прошли, 1 UCD test ignored, doc-tests прошли. Fixture
  `./data/acceptance-pop3-lang-state-20260927` сохранён. Точный временный Docker
  container/image удалён, отсутствие проверено. Независимый peer, не приложение
  Litterkeep; полный POP3 профиль и G17 остаются ACTIVE.

### 2026-09-27: G17 RFC 6856 UTF8 command authorization state, SUPERSEDED BY T164

- Первоначальный вывод ошибочно трактовал внутреннюю фазу USERAccepted как
  отдельное состояние протокола. RFC 1939 оставляет сессию в AUTHORIZATION до
  завершения authentication; T164 разрешает UTF8 во всей этой фазе.
- Ранее собранное доказательство отражает старое поведение и не подтверждает
  RFC-конформность; исправленные state/unit/wire проверки перечислены в T164.
- Windows Rust 1.97.1: 625 library tests и 1 CLI test прошли, 1 внешний UCD
  test ignored без корпуса; strict Clippy, rustfmt, Python `py_compile` и
  `git diff --check` прошли. Linux Docker test stage: strict Clippy, 691 library
  tests и 1 CLI test прошли, 1 UCD test ignored, doc-tests прошли. Fixture
  `./data/acceptance-pop3-utf8-auth-state-20260927` сохранён. Проверочные Docker
  container/image удалены, отсутствие проверено.

### 2026-09-27: G17 RFC 5321 RSET before SMTP authentication, PASS checkpoint

- RFC 5321 §4.1.4 разрешает RSET в любой момент и рекомендует отвечать на
  session-control commands до EHLO. После STARTTLS `RSET` ошибочно проходил
  через guard, который требует authentication для DATA, и получал `530`.
  Guard теперь защищает только DATA; RSET сбрасывает транзакцию и до AUTH.
- Независимый Linux TCP/TLS acceptance проверил STARTTLS, затем RSET до нового
  EHLO и AUTH с ответом `250`; последующие EHLO, NOOP и QUIT подтвердили
  корректное состояние session. Сценарий не подменяет проверку клиента
  Litterkeep.
- Windows Rust 1.97.1: 624 library tests и 1 CLI test прошли, 1 внешний UCD
  test ignored без корпуса; strict Clippy, rustfmt, Python `py_compile` и
  `git diff --check` прошли. Linux Docker test stage: strict Clippy, 690 library
  tests и 1 CLI test прошли, 1 UCD test ignored, doc-tests прошли. Fixture
  `./data/acceptance-smtp-rset-before-auth-20260927` сохранён. Временный Docker
  container/image удалён, отсутствие проверено.

### 2026-09-27: G17 RFC 6531 VRFY/EXPN request syntax, PARTIAL

- RFC 6531 §3.7.4.2 задаёт optional valueless `SMTPUTF8` для VRFY/EXPN и
  разрешает UTF-8 query; marker относится к формату возможного ответа, а не к
  параметрам MAIL. Parser теперь сохраняет query и enum `ReplyEncoding`,
  проверяет controls и отвергает `SMTPUTF8=value`.
- SMTP capability остаётся не объявленной. Независимый Linux TCP peer проверил
  ASCII/UTF-8 query с marker и без него, неправильное значение marker, коды
  ответов и восстановление через NOOP. Ответы не раскрывают mailbox: VRFY
  остаётся `252`, EXPN `502`, весь ответ ASCII. Первоначальная проверка ошибочно
  связывала UTF-8 query с marker-ом; это исправлено в T158. Это parser/fallback
  checkpoint, не SMTPUTF8 interoperability.
- Windows Rust 1.97.1: 623 library и 1 CLI test прошли, один внешний UCD test
  ignored из-за отсутствующего корпуса; strict Clippy и rustfmt прошли.
  Linux Docker: strict Clippy, 689 library и 1 CLI test прошли, один UCD test
  ignored; doc-tests прошли. Python `py_compile` и независимый wire acceptance
  прошли. Fixture `./data/acceptance-smtp-smtputf8-verify-query-20260927`
  сохранён; временные Docker image и контейнер удалены.

### 2026-09-27: G17 RFC 6531 VRFY/EXPN query semantics correction, PASS

- Повторная сверка RFC 6531 §3.7.4.2 выявила ошибочную связь между UTF-8
  символами в query и valueless `SMTPUTF8`: marker сообщает о способности
  клиента читать UTF-8 в ответе, но не является разрешением UTF-8 в запросе.
  Парсер теперь независимо валидирует query и сохраняет reply capability.
- Независимый Linux raw-TCP сценарий прошёл для ASCII VRFY, Unicode VRFY без
  marker-а, Unicode VRFY/EXPN с marker-ом, ASCII-only ответов, отсутствующей
  SMTPUTF8 advertisement, отказа от `SMTPUTF8=YES` и восстановления через
  NOOP. При этом сервер намеренно не возвращает UTF-8 identity в ответе.
- Windows Rust 1.97.1: 624 library tests и 1 CLI test прошли, 1 внешний UCD
  test ignored без корпуса; strict Clippy, rustfmt и diff-check прошли. Linux
  Docker test stage: strict Clippy, 690 library tests и 1 CLI test прошли,
  1 UCD test ignored, doc-tests прошли. Python wire acceptance прошёл.
  Fixture `./data/acceptance-smtp-smtputf8-vrfy-query-semantics-20260927`
  сохранён. Созданный контейнер и image удалены, отсутствие проверено.
- Это независимый parser/wire test; capability остаётся не объявленной и
  подключение клиента Litterkeep не проверялось.

### 2026-09-27: G17 RFC 6531 sender/recipient enhanced-status wire evidence, PASS

- RFC 6531 §3.5 требует `550` для отказа по MAIL reverse-path и `553` для
  отказа по RCPT forward-path; при поддержке enhanced status оба используют
  `5.6.7`. Независимый TCP acceptance теперь проверяет не только трехзначные
  ответы, но и контекстные typed значения enhanced status для обеих команд.
- Linux raw-TCP сценарий прошёл на server image, собранном из текущего source:
  RCPT без активного SMTPUTF8 получил `553 5.6.7`, MAIL без флага получил
  `550 5.6.7`, после отказов та же сессия приняла RSET и корректный помеченный
  MAIL/RCPT flow. Capability по-прежнему не объявляется; это не SMTPUTF8 full
  conformance и не проверка клиента Litterkeep.
- Rust source не менялся после полного Windows/Linux suites из T155; в этом
  checkpoint повторно проверены только Python `py_compile`, формат diff и
  независимый Linux wire path. Fixture
  `./data/acceptance-smtp-smtputf8-enhanced-status-20260927` сохранён; точные
  временные image и контейнер удалены, отсутствие проверено.

### 2026-09-27: G17 RFC 6531 MAIL SMTPUTF8 refusal status, PASS checkpoint

- Повторная сверка RFC 6531 §3.5 обнаружила, что UTF-8 reverse-path без
  `SMTPUTF8` классифицировался как синтаксическая ошибка `501`, хотя отказ
  отправителю из-за ASCII-only ограничений должен иметь SMTP код `550` и
  enhanced status `5.6.7`.
- Ошибка разбора теперь типизирована как `SmtpUtf8Required`; SMTP reactor
  сериализует `550 5.6.7`. Parser regression и независимый raw-TCP клиент
  проверяют код ответа, последующее восстановление сессии и успешный MAIL с
  явным флагом. EHLO capability по-прежнему скрыта: IDNA и остальные условия
  полной SMTPUTF8 реализации не выполнены.
- Windows Rust 1.97.1: 620 library tests прошли, 1 внешний Unicode corpus
  ignored из-за отсутствующего файла; 1 CLI test, doc-tests, strict Clippy,
  rustfmt и `git diff --check` прошли. Linux Docker: strict Clippy, 686 library
  tests и 1 CLI test прошли, 1 такой же corpus test ignored, doc-tests прошли.
  Independent Linux raw-TCP policy test прошёл; это не проверка Litterkeep.
- Fixture `./data/acceptance-smtp-smtputf8-mail-reply-20260927` сохранён.
  Проверочный контейнер и image удалены, отсутствие обоих проверено.

### 2026-09-27: G17 IMAP LIST extension capability advertisement, PASS checkpoint

- Аудит RFC 5258/5819 обнаружил, что сервер исполнял extended LIST и
  `LIST RETURN STATUS`, но не объявлял `LIST-EXTENDED` и `LIST-STATUS`.
  Capability builder теперь объявляет обе поддерживаемые возможности во всех
  TLS/STARTTLS/plaintext ответах.
- Независимый Python IMAP client проверяет оба capability до TLS и после
  STARTTLS, затем включает `UTF8=ACCEPT`, создаёт mailbox с `é` и проверяет
  соседние LIST/STATUS responses с UTF-8 именем и запрошенными полями.
  `RECENT` разрешён в typed `LIST RETURN STATUS`: неполученные сообщения
  учитываются до SELECT, а после SELECT используется session-owned набор
  recent UID. Отдельный STATUS и LIST RETURN STATUS согласованы с этим набором.
  Существующая recursive SUBSCRIBED/CHILDINFO acceptance тоже проходит.
- Windows Rust 1.97.1 fmt, strict Clippy, 605 library tests, 1 CLI test и
  doc-tests pass. Linux Docker Rust 1.97 release, strict Clippy, 668 library
  tests, 1 CLI test и doc-tests pass; один внешний Unicode corpus test ignored
  из-за отсутствующего файла. Python syntax check pass; black-box script 297 строк.
- Fixture остаётся в `./data/acceptance-imap-utf8-list-status-20260927`.
  Временные Docker container/image удалены, имена проверены; контейнеры других
  проектов не изменялись. Это закрывает только capability advertisement,
  RECENT в LIST STATUS и проверенные extended-LIST wire paths, не весь RFC
  9755/IMAP профиль.

### 2026-09-27: G17 POP3 UTF-8 mode rejects unconvertible high-bit content, PASS checkpoint

- Второй аудит RFC 6856 §2.1 выявил, что предыдущий ASCII guard исправил
  утечку high-bit octets до UTF8, но пропускал opaque `0xFF` после команды
  UTF8. Режим должен передавать корректное UTF-8 содержимое; неподдержанную
  legacy-кодировку следует преобразовать либо отклонить, а не объявлять UTF-8.
- Maildrop profile теперь классифицируется типизированными вариантами ASCII,
  UTF-8, opaque и mixed. UTF8 mode передаёт ASCII/валидный UTF-8; opaque и
  смешанные повреждённые последовательности получают `-ERR`. Валидный UTF-8
  сохраняется побайтно. Обнаружение и проверка профиля выполняются при создании
  snapshot и используют кэш на LIST/TOP/RETR.
- Windows Rust 1.97.1 fmt, strict Clippy, 605 library tests, 1 CLI test и
  doc-tests pass. Linux Docker Rust 1.97 release, strict Clippy, 668 library
  tests, 1 CLI test и doc-tests pass; один внешний Unicode corpus test ignored,
  потому что файл корпуса отсутствует.
- Independent Linux STARTTLS acceptance доставляет валидное UTF-8 письмо через
  SMTP и добавляет opaque-octet сообщение через IMAP APPEND. Проверены `[UTF8]`
  в ASCII mode, отказ opaque bytes до и после UTF8 и byte-exact retrieval
  валидного UTF-8 сообщения. Litterkeep клиент не входит в сценарий.
- Stage data остаётся в `./data/acceptance-pop3-utf8-validation-20260927`.
  Временные контейнер и image удалены; точные имена проверены и отсутствуют.
  Остальные контейнеры других проектов не изменялись.

### 2026-09-27: G17 POP3 ASCII-mode high-bit guard, PASS checkpoint

- RFC 6856 §2.1 forbids sending non-ASCII character strings unchanged when
  UTF8 mode is disabled. Maildrop detection previously searched only for valid
  non-ASCII UTF-8 scalars, so an opaque `0xFF` with no other UTF-8 sequence could
  pass the ASCII-mode retrieval guard.
- Maildrop now caches both high-bit presence and valid UTF-8 presence. LIST n,
  TOP and RETR fail closed for opaque high-bit content in ASCII mode; `[UTF8]`
  is reserved for content containing a valid non-ASCII UTF-8 scalar. Explicit
  UTF8 mode still permits the exact opaque octets when the MIME binary-CTE
  policy allows retrieval.
- Windows Rust 1.97.1 fmt, strict Clippy, 605 library tests, 1 CLI test and
  doc-tests pass. Linux Docker Rust 1.97 release build, strict Clippy, 668
  library tests, 1 CLI test and doc-tests pass; one external Unicode corpus test
  is ignored because its data file is absent.
- Independent Linux POP3 STARTTLS wire acceptance delivered a normal 8BITMIME
  UTF-8 message via SMTP and appended a separate `application/octet-stream`
  fixture containing only `0xFF` via IMAP. LIST/TOP/RETR reject the first with
  `[UTF8]` and the second with generic `-ERR`; prior capability, STLS ordering,
  and binary-CTE cases also pass. No Litterkeep client was tested.
- Fixture `./data/acceptance-pop3-opaque-octets-20260927` is retained. The
  disposable Docker container and test image are removed and checked after
  acceptance; unrelated containers are not part of this test.
- Этот checkpoint фиксировал промежуточное поведение: последующая сверка
  RFC 6856 уточнила, что opaque octets нельзя выдавать и после UTF8 без
  charset conversion. Исправление и отдельная проверка записаны выше.

### 2026-09-27: G17 preserve opaque octets in IMAP LOGIN password literals, PASS checkpoint

- RFC synchronizing literal framing is octet-based. After CRLF framing was
  corrected, a second loss point remained: the receiver and tokenizer forced
  every literal through `String::from_utf8`, despite the auth owner already
  accepting password `Vec<u8>`.
- IMAP lexer now represents received literals as `Token::Literal(Vec<u8>)`;
  LOGIN password parsing preserves those octets and routes them to the existing
  credential owner without UTF-8 conversion. Username, mailbox, and SEARCH
  literals remain text-valued and are validated by their command parser.
  Embedded NUL is still rejected as binary string data.
- Windows Rust 1.97.1 formatting, strict Clippy, 604 library tests, 1 CLI test
  and doc-tests pass. Linux Rust 1.97 Docker test stage passes release build,
  strict Clippy, 667 library tests, 1 CLI test and doc-tests; one external
  Unicode corpus test is ignored because the file is absent.
- Independent raw STARTTLS client sent password literal byte `0xFF` and observed
  ordinary authentication failure, sent a separate CRLF-containing bad password
  and recovered, then authenticated with the correct literal password. It also
  created, listed and selected a literal mailbox before successful NOOP. This
  verifies byte preservation through lexer, typed LOGIN command and auth owner.
- Fixture `./data/acceptance-imap-login-octets-20260927` is retained. The
  disposable runtime container and image were removed and absence verified.
  Invalid UTF-8 remains unsupported for text-valued username/mailbox/search
  arguments, so the checkpoint does not claim arbitrary-octet support throughout
  IMAP or complete IMAP4rev2 conformance.

### 2026-09-27: G17 IMAP synchronizing literal CRLF payload, PASS checkpoint

- RFC 9051 §4.3 explicitly includes CR and LF among synchronizing literal
  octets. The receiver previously rejected either byte after consuming the
  advertised count, so valid payload bytes were treated as a framing error.
- Receiver now frames by octet count and preserves embedded CRLF in the typed
  literal value. Raw NUL and invalid UTF-8 remain rejected by the current text
  token model; this checkpoint does not claim arbitrary-octet string support.
- Windows Rust 1.97.1 strict Clippy, fmt, 604 library tests, 1 CLI test and
  doc-tests pass. The black-box LOGIN scenario first sends a password literal
  containing CRLF, expects authentication failure, then retries valid literal
  LOGIN and exercises mailbox CREATE/LIST/SELECT.
- Linux Docker Rust 1.97 test stage passes strict Clippy, 666 library tests,
  1 CLI test and doc-tests; one external Unicode corpus test is ignored because
  its data file is absent. Independent STARTTLS client received a normal NO for
  a password literal containing CRLF, then authenticated with the right literal
  password and completed CREATE/LIST/SELECT. This confirms CRLF octets did not
  desynchronize the command or session.
- Fixture `./data/acceptance-imap-literal-crlf-20260927` is retained; its
  disposable runtime container and image were removed, and absence was verified.
  Invalid UTF-8 literal octets remain unsupported; this is not a full arbitrary
  octet or complete IMAP4rev2 claim.

### 2026-09-27: G17 broader IMAP mailbox synchronizing literals, PASS checkpoint

- RFC 9051 mailbox command arguments are `astring`, and literals are a general
  string form. Reactor admission now recognizes mailbox arguments for CREATE,
  DELETE, RENAME, SUBSCRIBE, UNSUBSCRIBE, LIST, LSUB, STATUS, COPY, MOVE,
  SELECT and EXAMINE, plus UID COPY/MOVE. Existing LOGIN and SEARCH paths remain.
- Added independent STARTTLS raw client coverage for CREATE, LIST and SELECT
  using literal mailbox names. The first fixture name collided with bootstrap's
  pre-existing Invoices folder and correctly received ALREADYEXISTS; it was not
  counted as acceptance, and the scenario was changed to a unique LiteralStage.
- Windows Rust 1.97.1 fmt, strict Clippy and full suite pass: 604 library tests,
  1 CLI test and doc-tests; Python compile passed. Linux Docker Rust 1.97 test
  stage passes strict Clippy, 666 library tests, 1 CLI test and doc-tests; one
  external Unicode corpus test remains ignored without its corpus file.
- Independent raw STARTTLS client created LiteralStage, found it with LIST using
  a literal pattern, selected it by literal and continued with NOOP. Fixture
  `./data/acceptance-imap-mailbox-literal-20260927` is retained. Its disposable
  runtime container and image were removed and absence verified. Other user
  containers were left running. This does not establish literals for every
  IMAP argument or compatibility with the Litterkeep app.

### 2026-09-27: G17 IMAP LOGIN synchronizing literals, scoped PASS

- RFC 9051 §4.3 допускает synchronizing literal как общую форму IMAP string;
  LOGIN передаёт username/password как `astring`. Ранее reactor принимал
  command literals только для SEARCH, поэтому корректный literal LOGIN
  отклонялся до типизированного LOGIN parser-а.
- Существующий bounded receiver теперь распознаёт LOGIN и сохраняет общую
  проверку размера (64 KiB на literal, общий лимит команды), CRLF framing,
  последовательные continuation и синхронизацию pipelined ввода. APPEND остаётся
  отдельным receiver-ом. Parser/tokenizer entry points переименованы в общие
  literal terms. LITERAL+ не рекламируется и поддержка literal другими IMAP
  командами не подразумевается.
- Windows Rust 1.97.1: fmt, strict Clippy и полный тестовый набор (604 library,
  1 CLI, doc-tests) прошли; Python `py_compile` прошёл. Первый фильтр reactor
  тестов на Windows не выбрал platform-gated Linux tests, что не засчитывалось
  как receiver-проверка.
- Linux Docker Rust 1.97: release build, strict Clippy, 667 library tests,
  1 CLI test и doc-tests прошли; один Unicode corpus test остаётся ignored без
  внешнего файла. Независимый raw STARTTLS acceptance выполнил два
  synchronizing literals с ожиданием обоих `+`, получил успешный LOGIN и
  authenticated NOOP. Это не проверка приложения Litterkeep.
- Fixture сохранён в `./data/acceptance-imap-login-literal-20260927`; созданные
  container и test image удалены, отсутствие проверено. Остальные контейнеры не
  затронуты. Полный IMAP4rev2 профиль и общий G17 остаются ACTIVE.

### 2026-09-27: G17 POP3 PASS password spaces, PASS

- POP3 command parser теперь трактует весь остаток `PASS` после первого SP как
  единственный password, сохраняя внутренние, начальные и конечные пробелы.
  `USER` остаётся ровно одним непустым токеном; пустой USER/PASS отвергается.
- RFC 1939 §7.3 разрешает включать пробелы в парольный аргумент. Unit проверяет
  точные password bytes на выходе session к authentication owner. Независимый
  Linux STARTTLS peer получил ожидаемый backend `authentication failed` на
  неверный пароль с пробелами, затем успешно повторил USER.
- Windows Rust 1.97.1: полный library suite 604 passed, 1 ignored; strict
  Clippy, fmt и Python `py_compile` прошли. Linux Docker Rust 1.97: release,
  strict Clippy, 665 library + 1 binary test, doc-tests; 1 внешний Unicode
  corpus test ignored.
- Runtime container и временный test image удалены; тестовые credentials
  сохранены в `./data/acceptance-pop3-pass-spaces-20260927` без вывода секрета.
  Acceptance не утверждает успешную проверку действующего пароля с пробелами.

### 2026-09-26: G17 POP3 сохранение CR вне CRLF, PASS

- POP3 ранее удалял любой `CR` из размера `LIST` и тела `RETR/TOP`. Теперь
  нормализация удаляет только `CR`, непосредственно составляющий пару с `LF`;
  отдельный CR сохраняется как октет и входит в размер CRLF-представления.
- Регрессия проверяет CR перед обычным символом и в конце последней строки:
  проверены точные `RETR` и `TOP` bytes, а также `LIST` size.
- Windows Rust 1.97.1: полный library suite 603 passed, 1 ignored; strict
  Clippy и fmt прошли. Linux Docker test-stage Rust 1.97: release build,
  strict Clippy, 664 library + 1 binary test, doc-tests; 1 внешний Unicode
  corpus test ignored.
- Временный test image `litterkeep-pop3-cr-preservation-test:work` удалён;
  созданный для acceptance контейнер не требовался. Заодно выявленный после
  прошлого acceptance временный `litterkeep-nfc-legacy-compat` остановлен и
  удалён вместе с его двумя проверенными test/runtime images; каталог
  `./data/g23-nfc-legacy-folder-list-wire` сохранён. Посторонний `devana-v2`
  контейнер не затронут. Изменение не заявляет поддержку malformed bare-CR
  RFC822 клиентами.

### 2026-09-26: G17 RFC 5322 WSP in MIME structured values, PASS

- MIME media type, параметр и Content-Disposition больше не используют
  Unicode-aware `trim()`: внешняя обрезка принимает только RFC WSP (SP/HTAB).
  NBSP остаётся допустимым значением внутри quoted-string и не исчезает.
- Новая regression сначала упала на NBSP перед `text/plain`; после изменения
  MIME parameter tests (19), disposition tests (5) и полный Windows library
  suite (569 + 1 binary test) прошли. `cargo fmt --all -- --check`, strict
  Clippy и `git diff --check` прошли. Все изменённые Rust-файлы меньше 300
  строк.
- Linux Docker PASS: Rust 1.97 release build, strict Clippy, 620 library + 1
  binary test и doc-tests. Созданный test image удалён; отдельная проверка
  подтвердила отсутствие image и container с именем этапа. Данные этапа
  сохранены в `./data/g17-mime-ascii-wsp`.
- PASS: новый независимый `tests/blackbox/mime_structured_wsp.py` выполнил
  IMAP STARTTLS LOGIN/CREATE/APPEND/FETCH через Python `imaplib`. Проверены
  fallback malformed Content-Type, literal parameter с quoted NBSP,
  отбрасывание malformed Content-Disposition и точное совпадение исходных
  RFC822 bytes. Временные runtime container и image удалены и отсутствие
  повторно подтверждено. Litterkeep client не проверялся.

### 2026-09-26: G17 RFC 2045 Content-Transfer-Encoding token checkpoint

- Устранено принятие невалидного CTE `base64` с Unicode NBSP: parser теперь
  ограничивает value одним ASCII token, допускает внешние SP/HTAB, отвергает
  tspecials и не ломает typed UNKNOWN-CTE для будущих корректных ASCII tokens.
  Sieve vacation `:mime` удаляет RFC comments перед общим token parser-ом.
- До исправления новая регрессия падала именно на NBSP. После исправления
  Windows Rust 1.97.1: 566 библиотечных и 1 бинарный тест, strict Clippy,
  `cargo fmt --check`; Linux Docker Rust 1.97: 617 библиотечных и 1 бинарный
  тест, doc-tests и strict Clippy. Независимый ManageSieve TLS CHECKSCRIPT
  принял comments и отверг NBSP. Временные test/runtime images и container
  удалены; данные этапа сохранены в `./data/g18-mime-cte-token`. G17 остаётся
  ACTIVE.

### 2026-09-26: G17 RFC 6532 message/global independent IMAP wire checkpoint

- Добавлен самостоятельный `tests/blackbox/imap_message_global.py`: через
  независимый `imaplib` клиент он загружает Base64 `message/global` с UTF-8
  вложенными заголовками и проверяет BODYSTRUCTURE, сохранение encoded
  `BODY[1]`, decoded `BODY[1.1]` и `BODY[1.HEADER]`, decoded `BINARY[1.1]` и
  точное сохранение исходного RFC822 literal.
- PASS: Python `py_compile`; Linux Rust 1.97 release runtime image собран;
  независимый STARTTLS socket acceptance прошёл в отдельном
  `./data/g18-message-global-wire`. Временные контейнер и образ после теста
  удалены и отсутствие проверено; acceptance data сохранена. Litterkeep app,
  полный MIME профиль и IMAP4rev2 не проверялись. G17 остаётся ACTIVE.

### 2026-09-26: G17 RFC 6532 UTF-8 quoted MIME parameters, PARTIAL

- RFC 6532 quoted-string extension подтверждён для MIME parameter values:
  общий parser сохраняет прямой UTF-8 в quoted `name`, отдельно от RFC 2231
  `filename*`. Добавлены unit и независимая IMAP `imaplib` wire-проверки;
  BODYSTRUCTURE вернул оба Unicode значения и оригинальный RFC822 literal
  совпал побайтно. Это не проверяет SMTPUTF8 transfer.
- PASS: Windows Rust 1.97.1 fmt, 564 библиотечных и 1 бинарный тест, strict
  Clippy; Linux Docker Rust 1.97 release build, strict Clippy, 615 библиотечных
  и 1 бинарный тест, doc-tests. Независимый implicit-TLS IMAP acceptance
  прошёл. Временные test/runtime images и container удалены, отсутствие
  проверено; существующий `./data/g17-rfc2231-lowercase-wire` сохранён. G17
  остаётся ACTIVE.

### 2026-09-26: G17 RFC 2231 Sieve coverage consistency, PARTIAL

- `vacation_mime` использует общий MIME parameter decoder, поэтому lowercase
  `%HH` escapes уже поддерживались после предыдущего исправления. Устаревшее
  утверждение в Sieve-матрице о требовании uppercase удалено; добавлен unit
  regression для Sieve vacation `:mime` с lowercase и mixed-case UTF-8 filename.
- PASS: Windows Rust 1.97.1 fmt, 563 библиотечных и 1 бинарный тест, strict
  Clippy; Linux Docker Rust 1.97 release build, strict Clippy, 614 библиотечных
  и 1 бинарный тест, doc-tests. Временный image удалён и проверен на
  отсутствие; контейнер не создавался. Sieve-specific wire acceptance не
  выполнялся. G17 остаётся ACTIVE.

---

[GOAL.md](../../GOAL.md) · [Навигация по документации](../README.md)
