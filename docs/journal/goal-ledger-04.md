# Goal ledger, часть 4 из 27

Фрагмент хронологического журнала [GOAL.md](../../GOAL.md): записи 73-97
в исходном порядке файла. Записи отражают состояние на дату записи.

### 2026-09-28: G17 RFC 9755 FETCH ENVELOPE string mode, PARTIAL T351

- FETCH ENVELOPE теперь получает режим quoting из владельца IMAP-сессии. В
  Legacy UTF-8 значения, в том числе decoded RFC 2047 subject/display name,
  сериализуются как RFC 3501 length-counted literals; после ENABLE UTF8=ACCEPT
  они сериализуются quoted UTF-8. Контрольные ASCII строки остаются quoted.
- Новый независимый STARTTLS `imaplib` acceptance APPEND-ит ASCII encoded-word
  message и читает ENVELOPE двумя соединениями: до ENABLE и после него. Проверены
  точный literal/quoted вариант и отсутствие UTF-8 внутри legacy quoted-string.
  PASS: `python tests/blackbox/imap_utf8_envelope_mode.py --port 32143 --ca
  data/pki/ca.pem --credentials data/g22-imap-envelope-runtime/test-accounts.tsv`.
- Windows Rust 1.97.1: 964 library + 1 CLI, 4 ignored; all-target tests,
  fmt и strict Clippy прошли. Linux Rust 1.97.1 в `rust:1.97-bookworm`:
  1075 library + 1 CLI, 4 ignored; fmt, strict Clippy, all-target tests и
  release build прошли. Runtime fixture `./data/g22-imap-envelope-runtime`,
  Linux target `./data/g22-imap-envelope-linux-target`; существующий image
  использован, созданный listener container остановлен и его отсутствие
  подтверждено, image не создавался. Изменённые файлы ниже 300 строк.
- Это derived ENVELOPE string-mode coverage, не downgrade исходных RFC822
  заголовков, не acceptance остальных response paths, не полный RFC 9755 gate
  и не проверка клиента Litterkeep. G17 остаётся PARTIAL/ACTIVE.

### 2026-09-28: G18 RFC 6533 UTF-8 ORCPT unitext parsing, PARTIAL T350

- Typed decoder для utf-8 ORCPT теперь принимает и 7-bit xtext, и unitext с
  буквальными Unicode scalar values и \x{HEXPOINT} escape-ами. Оба варианта
  проходят общую mailbox validation и сохраняются как семантические UTF-8
  octets; исходный способ кодирования намеренно не сохраняется в sidecar.
- Расширенный независимый SMTP socket peer против Linux release listener-а
  подтвердил для xtext и буквального unitext одинаковый отказ 555 5.5.4,
  отсутствие DSN capability и восстановление NOOP/RSET/QUIT. Это отказ
  unsupported extension, не RFC 6533 wire support. Отдельная native
  utf-8-address form policy всё ещё требует SMTPUTF8-specific handling.
- Windows Rust 1.97.1: 964 library + 1 CLI test, 4 ignored; all-target tests,
  strict Clippy и fmt прошли. Linux Rust 1.97.1: 1074 library + 1 CLI test,
  4 ignored; all-target tests, strict Clippy, fmt и release build прошли.
- Wire peer прошёл: python tests/blackbox/smtp_dsn_refusal.py 127.0.0.1 2526.
  Disposable listener container удалён и его отсутствие проверено; Docker
  image не создавался. Linux build оставлен в
  ./data/g18-rfc6533-unitext-linux-target, runtime fixture в
  ./data/g18-rfc6533-unitext-runtime. Изменённые source/test файлы ниже 300
  строк; пользовательский smtp_data_line_bound.py сохранён.
- T350 PARTIAL, G18 ACTIVE.

### 2026-09-28: G18 RFC 6533 ORCPT wire refusal, PARTIAL T349

- Независимый Python socket peer прошёл против Linux release listener-а:
  EHLO не содержит `DSN`, корректный `ORCPT=utf-8;...\x{4F8B}...` распознаётся
  и отвергается как неподдерживаемое расширение ровно `555 5.5.4`, после отказа
  та же SMTP-сессия принимает NOOP, RSET и QUIT.
- Проверены `python tests/blackbox/smtp_dsn_refusal.py 127.0.0.1 2525` и
  `PASS smtp-dsn-refusal`. Сервер собран в Linux Rust 1.97.1 release из
  `./data/g18-rfc6533-linux-target-verify`. Временный контейнер удалён и его
  отсутствие подтверждено; образы не создавались, runtime fixture оставлен в
  `./data/g18-rfc6533-wire-runtime`.
- Это проверка отказа wire-пути, не приём RFC 3461/RFC 6533 и не проверка
  приложения Litterkeep. T349 PARTIAL, G18 ACTIVE.

### 2026-09-28: G18 RFC 6533 UTF-8 ORCPT xtext, PARTIAL T348

- RCPT parser теперь распознаёт address-type `utf-8` и только безопасную
  7-bit форму `utf-8-addr-xtext`: QCHAR плюс `\x{HEXPOINT}`. Проверяются
  ограничения RFC 6533 для HEXPOINT, Unicode scalar и синтаксис UTF-8 mailbox.
  Sidecar version 2 хранит UTF-8 type/octet value; decoder сохраняет чтение
  version 1 RFC822 записей.
- Проверены malformed/native UTF-8 отказ, mailbox grammar, типизированный
  command parsing и Store reopen. Это внутренний parser/storage acceptance:
  сервер по-прежнему не рекламирует DSN и отказывает параметризованным MAIL/
  RCPT кодом `555 5.5.4`. Unitext/native wire support, SMTPUTF8 negotiation для
  них, отчёты и полная RFC 3461 семантика остаются GAP.
- Windows Rust 1.97.1: 962 library + 1 CLI test, 4 ignored; all-target tests,
  strict Clippy, fmt и diff check прошли. Linux Rust 1.97.1: 1072 library + 1
  CLI test, 4 ignored; all-target tests, strict Clippy и fmt прошли.
- Существующий `rust:1.97-bookworm` переиспользован; rustfmt/clippy установлены
  только в disposable `--rm` container, Docker image не создавался. Linux target
  оставлен в `./data/g18-rfc6533-linux-target-verify`. Первый повтор на старом
  bind-mounted incremental target получил missing-object ошибку Cargo; без
  удаления артефактов повтор на отдельном target прошёл полностью. Изменённые
  source/test файлы меньше 300 строк; user-owned blackbox diff сохранён.
- T348 PARTIAL, G18 ACTIVE.

### 2026-09-28: G18 SMTP DSN coverage reconciliation, PARTIAL T347

- Актуальная матрица `docs/protocol-coverage.md` теперь разделяет внутренний
  typed/durable handoff T345/T346 и неподдерживаемый RFC 3461 wire-профиль:
  EHLO не рекламирует DSN, команды остаются отказанными, генерация уведомлений
  не реализована. Исторические T339/T344 записи сохранены, добавлены строки
  приёмки T345/T346.
- RFC 6533 первоисточник проверен: `utf-8` ORCPT имеет xtext, unitext и native
  формы с разными требованиями SMTPUTF8. Не выдаём частичный парсер за
  поддержку; весь формат остаётся GAP до определения строгого typed контракта.
- Документационная сверка проверена `git diff --check`; исходники и тесты не
  менялись. Использован существующий Docker image; контейнеры и образы не
  создавались, пользовательский diff `smtp_data_line_bound.py` сохранён.
- T347 PARTIAL, G18 ACTIVE.

### 2026-09-28: G18 SMTP DSN envelope through transaction and Store owner, PARTIAL T346

- Typed MAIL `RET`/`ENVID` и recipient-scoped `NOTIFY`/`ORCPT` теперь входят в
  SMTP transaction envelope, проходят через DATA/BDAT state, bounded
  `AppendMany` request и single Store owner; Store связывает sidecar с commit ID.
  Обычные письма без DSN параметров не создают sidecar. Сверяются reverse-path,
  количество и порядок адресов до durable delivery.
- Linux integration test отправляет запрос реальному storage owner, получает
  append completion и после reopen находит точный DSN envelope. Отдельный Linux
  SMTP socket peer проверил EHLO без `DSN`, точный `555 5.5.4` отказ MAIL/RCPT и
  восстановление через NOOP/RSET/QUIT. Это независимый peer, не приложение
  Litterkeep.
- Windows Rust 1.97.1: 958 library + 1 CLI test, 4 ignored; strict Clippy,
  fmt и diff check прошли. Linux `rust:1.97-bookworm`: 1068 library + 1 CLI,
  4 ignored; strict Clippy, fmt и release build прошли. Wire refusal peer прошёл.
  Все затронутые исходные/test файлы не превышают 300 строк.
- DSN capability остаётся выключенной и параметризованные команды остаются
  отвергнутыми: сервер ещё не планирует обязательные success/failure/delay
  уведомления и не прошёл DSN report conformance. Новая цепочка проверяет
  внутренний typed handoff, но не является RFC 3461 wire acceptance.
- Linux build artifacts оставлены под `./data/g18-dsn-transport-linux`, runtime
  fixture под `./data/g18-dsn-wire-runtime`. Все созданные контейнеры удалены;
  существующий `rust:1.97-bookworm` образ переиспользован без создания image.
  T346 PARTIAL, G18 ACTIVE.

### 2026-09-28: G18 SMTP DSN durable Store boundary, PARTIAL T345

- Store теперь пишет bounded/versioned/checksummed SMTP DSN sidecar frame рядом
  с append transaction. Sidecar становится видимым только после глобального
  transaction commit; reopen отбрасывает незакоммиченные записи, recovery
  обрезает неполный хвост, старые Store без sidecar продолжают открываться.
- Это пока внутренний Store API: SMTP reactor и storage worker не передают туда
  DSN envelope. Wire команды с корректными параметрами всё ещё получают
  `555 5.5.4`, capability `DSN` не объявляется. Не заявляется выполнение
  success/failure/delay уведомлений.
- Windows Rust 1.97.1: 956 library tests и 1 CLI test прошли, 4 ignored;
  strict all-target Clippy, fmt и diff check прошли. Linux в существующем
  `rust:1.97-bookworm`: 1065 library + 1 CLI tests, 4 ignored, strict Clippy и
  fmt прошли. Все новые DSN-файлы меньше 300 строк.
- Linux артефакты и отдельный Cargo target оставлены в
  `./data/g18-dsn-store-linux`. Два временных контейнера автоматически удалены
  через `--rm`; Docker-образы не создавались. Приложение Litterkeep не проверено.
- Следующий шаг: провести typed envelope через реальный SMTP transaction и
  single-owner storage request, затем проверить фактическую durable доставку.
  T345 PARTIAL, G18 ACTIVE.

### 2026-09-28: G18 RFC 3461 typed SMTP parameter grammar, PARTIAL T344

- Добавлены typed-модели MAIL `RET`/`ENVID`, RCPT `NOTIFY`/`ORCPT` и отдельные
  enum-варианты SMTP команд. `NOTIFY` проверяет регистр, непустой список,
  уникальность условий и эксклюзивность `NEVER`; xtext проверяет uppercase hex,
  printable ASCII и границы RFC для ENVID/ORCPT.
- Синтаксически верные DSN-команды пока отклоняются сервером ответом
  `555 5.5.4`; EHLO capability `DSN` не объявляется. T345 добавил отдельный
  durable Store boundary, но SMTP transaction пока не вызывает его.
- Windows Rust 1.97.1: `cargo test --all-targets` прошёл (950 library tests,
  1 CLI test, 4 ignored), fmt и strict all-target Clippy прошли. Linux release
  сборка прошла в существующем `rust:1.97-bookworm`; независимый wire peer
  проверил отсутствие DSN capability, отказ обеих параметризованных команд и
  recovery обычной MAIL transaction. Новые исходные/test файлы ниже 300 строк.
- Временный runtime container остановлен и отсутствует; образы не создавались.
  Linux build/runtime артефакты оставлены под `./data/g18-dsn-grammar-linux`.
  Независимый peer не является проверкой приложения Litterkeep.
- RFC 3461 остаётся неполным: durable envelope policy, success/failure/delay
  DSN scheduling, MIME report conformance, RFC 6533 UTF-8 ORCPT и end-to-end
  crash recovery ещё не реализованы. G18 ACTIVE.

### 2026-09-28: G18 SMTP DSN refusal wire check, GAP T339

- RFC 3461 is intentionally not advertised because recipient DSN preferences,
  original-recipient identity, MAIL envelope identifiers, and return-content
  policy do not survive the SMTP transaction and durable delivery path. Merely
  accepting `NOTIFY`/`ORCPT` would silently discard a sender's request.
- Added an independent Python wire peer that confirms EHLO omits `DSN`, a
  syntactically valid `NOTIFY=SUCCESS` receives `555 5.5.4`, and the SMTP
  session remains usable for NOOP after refusal. This is behavior verification
  for the unsupported-extension boundary, not RFC 3461 implementation.
- Windows Rust 1.97.1 `cargo fmt --check` passes; `cargo test --all-targets`
  passes (944 library tests and 1 CLI test, 4 ignored). Linux release server
  build passes in the existing `rust:1.97-bookworm` image; the independent
  Linux wire peer passes and its Python syntax compiles.
- The temporary runtime container was stopped and verified absent. No image was
  created; test output remains isolated in `./data/g18-dsn-wire`. Other Docker
  containers and images were left untouched. No Litterkeep client interop is
  claimed.
- G18 remains ACTIVE; T339 remains GAP pending end-to-end durable RFC 3461
  semantics and acceptance.

### 2026-09-28: G18 POP3 SCRAM-SHA-1 TLS wire profile, scoped PASS T343

- POP3 AUTH теперь имеет отдельный SCRAM-SHA-1 state machine: mechanism
  доступен только под TLS, verifier читается через единственный Accounts owner,
  proof и server signature завершаются до maildrop transaction. Server-final
  отправляется отдельным RFC 5034 challenge; success reply не несёт payload.
- Независимый Linux STARTTLS peer подтвердил valid mutual proof, `e=invalid-proof`,
  initial и challenge flows, восстановление после отказа, конфликт двух
  maildrop владельцев (`IN-USE`) и повторный захват после QUIT. CAPA peer
  подтвердил отсутствие SASL до TLS и рекламу PLAIN/SCRAM после TLS по состояниям.
  Это не проверка приложения Litterkeep.
- Windows Rust 1.97.1: 944 library + 1 CLI tests, 4 ignored; fmt и strict
  all-target Clippy пройдены. Linux Docker Rust 1.97.1: 1053 library + 1 CLI
  tests, 4 ignored; fmt и strict all-target Clippy пройдены. Python acceptance
  успешно выполнен против Linux release сервера. Существующий образ
  `rust:1.97-bookworm` переиспользован, временный контейнер очищен; новых образов
  не создавалось. Артефакты этапа сохранены в `./data/g19-pop3-scram-linux`.
- RFC 5034 PLAIN остаётся обязательным базовым механизмом; этот этап расширяет
  современный профиль SCRAM-SHA-1. SCRAM-SHA-256/PLUS, прочие механизмы и
  Litterkeep interoperability остаются открытыми; G18 ACTIVE.

### 2026-09-28: G18 RFC 2231 duplicate-form rejection, scoped PASS T329

- RFC 2231 regular `filename` и extended `filename*`/`filename*0*` теперь
  считаются конфликтующими формами одного attribute и не сливаются при
  сборке MIME tree. Добавлены regression tests на оба порядка и допустимый
  пустой extended payload.
- Независимый Linux STARTTLS IMAP acceptance доставляет multipart письмо с
  конфликтующим attachment filename. BODYSTRUCTURE не публикует ни одно имя;
  RFC822 FETCH подтверждает сохранность исходных байтов. Это не проверка
  приложения Litterkeep.
- Windows Rust 1.97.1: 913 библиотечных и 1 CLI тест прошли, 4 ignored;
  fmt, strict all-target Clippy и `git diff --check` прошли. Тестовые
  контейнеры удалены, существующие образы повторно использованы.
- RFC 2231 ABNF whitespace у `=` остаётся открытой темой: попытка ужесточения
  затронула comment/quoted-value совместимость и не включена. G18 ACTIVE.

### 2026-09-28: G18 ManageSieve SCRAM-SHA-1 TLS wire exchange, scoped PASS T328

- Завершён ManageSieve SCRAM-SHA-1 command/state/reactor путь поверх TLS:
  challengeable AUTHENTICATE, bounded literal/quoted SASL строки, single-owner
  verifier lookup, проверка client proof и выдача server signature. По RFC 5804
  §2.1 механизм рекламируется только после TLS совместно с PLAIN.
- Независимый Python TLS peer подтвердил SCRAM mutual proof/signature,
  `e=invalid-proof` и восстановление соединения через NOOP. Это не проверка
  приложения Litterkeep. Попытка STARTTLS acceptance не состоялась: текущий
  disposable listener был собран только в implicit-TLS режиме; отдельный
  STARTTLS listener в этой среде не поднялся. Не заявляется как пройденный.
- Windows Rust 1.97.1: `cargo fmt --check`, strict all-target Clippy и
  `cargo test --locked --all-targets` прошли (908 библиотечных + 1 CLI,
  4 ignored). Совместимость приложения и STARTTLS wire acceptance не проверены.
  Оба созданных временных контейнера очищены; образы не создавались.
- Цель G18 остаётся ACTIVE: SCRAM-SHA-256/PLUS, полная совместимость RFC 5804,
  приложение Litterkeep и прочие открытые этапы не закрыты. Исполняемый `goal`
  CLI не найден; фиктивные вызовы не выполнялись.

### 2026-09-28: G18 single-owner SCRAM verifier lookup, scoped PASS T327

- Добавлена типизированная пара request/response для чтения SCRAM verifier
  через единственного владельца Accounts. Ошибки I/O и отсутствующий verifier
  различаются; Debug completion намеренно не раскрывает credential. Worker-тест
  создаёт аккаунт и подтверждает получение записи через bounded канал.
- Windows Rust 1.97.1: `cargo fmt --check`, strict all-target Clippy и
  `cargo test --locked --all-targets` прошли (904 library + 1 CLI, 4 ignored).
  Linux Rust 1.97.1 в существующем `rust:1.97-bookworm`: те же gates прошли
  (1013 library + 1 CLI, 4 ignored). `rustfmt`/`clippy` установлены лишь внутри
  одноразового контейнера; `--rm` удалил контейнер. Новый image не создавался.
- Подтверждён только путь безопасной загрузки verifier. SCRAM всё ещё не
  подключён к ManageSieve command/state machine, client/server exchange и
  wire-acceptance отсутствуют; capability не рекламируется. G18 ACTIVE.
- В этой среде не найден исполняемый `goal` CLI или repository-инструкция его
  вызовов; никаких фиктивных goal-вызовов не делалось. Фактический журнал
  `GOAL.md` обновлён вручную.

### 2026-09-28: G18 SCRAM server-final and mutual proof completion, scoped PASS T326

- `ServerFinal::complete` связывает client-final transcript с verifier:
  некорректный proof даёт `e=invalid-proof`, корректный выдаёт `v=` с
  Base64 ServerSignature. Все RFC 5802 §7 server-error tokens представлены
  закрытым enum, не открытыми строковыми исходами.
- RFC 5802 §5.1 published client proof завершается точной опубликованной
  server signature. Отрицательный тест заменяет proof и получает только
  typed invalid-proof outcome; десять прочих error-вариантов проверены на
  wire encoding.
- Windows Rust 1.97.1: 907 библиотечных и 1 CLI тест прошли, 4 игнорированы;
  fmt/strict Clippy прошли. Linux Docker Rust 1.97.1: 1012 библиотечных и
  1 CLI тест прошли, 4 игнорированы; fmt/strict Clippy прошли. Контейнер
  использовал `--rm`.
- Это формирует только SCRAM final SASL attribute, не ManageSieve outcome,
  session transitions или capability. G18 ACTIVE.

### 2026-09-28: G18 SCRAM client-final proof and transcript, scoped PASS T325

- Добавлен client-final validator fixed order `c,r,extensions,p`. Он проверяет
  exact `biws` GS2 channel binding для `n,,`, совпадение полного server nonce,
  optional extension область и canonical Base64 proof ровно 20 байт.
- `AuthMessage` строится из оригинальных client-first-bare, server-first и
  client-final-without-proof строк без нормализации. Published RFC 5802 §5.1
  transcript принят текущим production verifier; server signature совпала с
  опубликованной `rmF9...` величиной. Отказы nonce/cbind/order/encoding
  проверяются focused тестами.
- Windows Rust 1.97.1: 904 библиотечных и 1 CLI тест прошли, 4 игнорированы;
  fmt/strict Clippy прошли. Linux Docker Rust 1.97.1: 1009 библиотечных и
  1 CLI тест прошли, 4 игнорированы; fmt/strict Clippy прошли. Контейнер
  временный (`--rm`).
- Отдельный server-final wire outcome и SASL state machine всё ещё не
  подключены к ManageSieve. Capability остаётся выключенной. G18 ACTIVE.

### 2026-09-28: G18 cryptographic SCRAM server-first challenge, scoped PASS T324

- Добавлен builder RFC 5802 `r,s,i`: объединяет client nonce с 18 случайными
  октетами, полученными у secure random provider Rustls, и включает salt/
  iteration count из сохранённой SCRAM-записи. Base64 suffix printable ASCII,
  поэтому comma-разделитель nonce исключён.
- Три focused-теста проверяют формат/параметры, различие двух случайных
  challenge и отказ на пустом/непечатном suffix. Windows Rust 1.97.1: 900
  библиотечных и 1 CLI тест прошли, 4 игнорированы; fmt/strict Clippy прошли.
  Linux Docker Rust 1.97.1: 1005 библиотечных и 1 CLI тест прошли, 4
  игнорированы; fmt/strict Clippy прошли. Контейнер удалён через `--rm`.
- Challenge builder пока не подключён к ManageSieve SASL state machine;
  client-final проверки и capability advertisement отсутствуют. G18 ACTIVE.

### 2026-09-28: G18 SCRAM client-first message semantics, scoped PASS T323

- `scram_client_first` принимает профиль GS2 `n,,`, требует ordered `n` then
  `r`, проверяет RFC saslname `=2C`/`=3D`, применяет SASLprep query к username,
  проверяет printable nonce и сохраняет exact `client-first-bare` transcript.
  Unknown optional extensions игнорируются, как предписывает RFC; mandatory
  `m=` отклоняется нижележащим parser-ом.
- RFC 5802 §7 аудит выявил чрезмерное ASCII-only ограничение T322. Общий
  attribute `value-char` теперь принимает UTF-8 и пробелы/control за
  исключением NUL/comma delimiter; printable ASCII проверяется только для
  nonce. Это исправление зафиксировано в coverage, а не скрыто как новый PASS.
- Одиннадцать focused SCRAM parser тестов прошли. Windows Rust 1.97.1:
  897 библиотечных и 1 CLI тест прошли, 4 игнорированы; fmt и strict Clippy
  прошли. Linux Docker Rust 1.97.1: 1002 библиотечных и 1 CLI тест прошли,
  4 игнорированы; fmt и strict Clippy прошли. Контейнер удалён через `--rm`.
- Это не server-first/client-final/server-final parser, SASL state machine
  или ManageSieve wire exchange; capability не рекламируется. G18 ACTIVE.

### 2026-09-28: G18 bounded SCRAM attribute syntax, scoped PASS T322

- Добавлен типизированный парсер SCRAM attribute list: односимвольные ASCII
  имена, уникальность, opaque значения, явные ошибки и отказ на неподдержанное
  mandatory `m=`. Вход ограничен 16 KiB, а список - 26 элементами до создания
  полного вектора. Значения с padding `=` сохраняются без изменения.
- Пять focused-тестов проверяют известные поля, дубликаты, malformed/empty
  формы, mandatory extension, Unicode/whitespace, padding и обе границы.
  Windows Rust 1.97.1: 891 библиотечный и 1 CLI тест прошли, 4 игнорированы;
  fmt и strict Clippy прошли. Linux Docker Rust 1.97.1: 996 библиотечных и
  1 CLI тест прошли, 4 игнорированы; fmt и strict Clippy прошли. Контейнер
  удалён автоматически через `--rm`.
- Это только syntax parser, не проверка обязательных/взаимозависимых полей,
  transcript, server nonce или SASL state machine. Capability выключена, G18
  ACTIVE.

### 2026-09-28: G18 SCRAM verifier backfill after password login, scoped PASS T321

- Успешная проверка существующего `.phc2` теперь создаёт недостающий SCRAM
  sidecar; неверный пароль не изменяет каталог. Legacy `.phc` переход сперва
  записывает sidecar, затем публикует `.phc2`, сохраняя прежний hash.
- Sidecar создаётся через fsync временного файла и hard-link публикацию.
  Параллельный backfill допускает одного победителя, а остальные используют
  уже опубликованную запись. Тест проверяет backfill, неверный пароль,
  повторный вход и legacy migration.
- Windows Rust 1.97.1: 882 библиотечных и 1 CLI тест прошли, 4 игнорированы;
  fmt и strict Clippy прошли. Linux Docker Rust 1.97.1: 991 библиотечный и
  1 CLI тест прошли, 4 игнорированы; fmt и strict Clippy прошли. Контейнер
  временный (`--rm`), других контейнеров данного test image не осталось.
- SCRAM не рекламируется: SASL exchange и ManageSieve wire acceptance
  отсутствуют. G18 ACTIVE.

### 2026-09-28: G18 versioned SCRAM account sidecar, scoped PASS T320

- Новые аккаунты получают отдельную `litterkeep-scram-sha1-v1` запись с
  криптографически случайной солью, 4096 итерациями, StoredKey и ServerKey.
  Формат строго проверяет версию, границы, hex и длины ключей; тест после
  сериализации/reload проверяет SCRAM proof. Sidecar публикуется после durable
  Argon2 PHC. Если SCRAM публикация не удалась, новый PHC удаляется и ошибка
  возвращается вызывающему коду.
- Windows Rust 1.97.1: 881 библиотечный и 1 CLI тест прошли, 4 игнорированы;
  fmt, strict Clippy и diff check прошли. Linux Docker Rust 1.97.1: 990
  библиотечных и 1 CLI тест прошли, 4 игнорированы; fmt и strict Clippy прошли.
  Временный контейнер использовал `--rm`.
- Это не миграция существующих аккаунтов и не SASL exchange. Для уже
  сохранённых `.phc`/`.phc2` sidecar отсутствует до следующего этапа; SCRAM
  capability остаётся выключенной. G18 ACTIVE.

### 2026-09-28: G18 SCRAM-SHA-1 server proof primitive, scoped PASS T319

- `ScramSha1Verifier` теперь восстанавливает ClientKey из proof/AuthMessage,
  сверяет StoredKey циклом без раннего выхода по байтам и строит server
  signature. Можно создавать verifier из двух фиксированных 20-октетных ключей
  для следующего этапа хранения.
- RFC 5802 §5.1 тест применяет production server verifier к известному client
  proof и сравнивает server signature. Отдельные regressions отвергают
  изменённый и усечённый proof. На Windows Rust 1.97.1 прошли 878 библиотечных
  и 1 CLI-тест, 4 теста пропущены; fmt, strict Clippy и diff checks прошли.
  В Linux-контейнере на Rust 1.97.1 прошли 987 библиотечных и 1 CLI-тест,
  4 теста пропущены; fmt и strict Clippy прошли. Контейнер был временным
  (`--rm`) и удалился после команды.
- Это только proof primitive: SCRAM credential serialization/lookup, SASL
  attribute parser, client/server nonce lifecycle, ManageSieve exchange и wire
  acceptance отсутствуют. Никакие capability strings не изменялись.
- G18 остаётся активной; следующий технический шаг - версионированный verifier
  format с криптографической солью и контролируемой миграцией аккаунтов.

### 2026-09-28: G18 ManageSieve SCRAM gap inventory reconciliation, scoped PASS T318

- Сверила текущее состояние кода с `docs/dependencies.md`,
  `docs/sieve-coverage.md`, `docs/protocol-coverage.md`, `docs/unicode-data.md`
  и RFC 5804/5802/7677. Устаревшие формулировки, будто SASLprep и Argon2
  migration отсутствуют, заменены на точный статус T314-T317.
- Подтвердила по RFC 5804 §2.1 обязательность SCRAM-SHA-1 для ManageSieve.
  Существующие SHA-1/PBKDF2 verifier primitives не являются SCRAM protocol;
  credential persistence, ManageSieve state machine и wire acceptance ещё
  отсутствуют. RFC 7677 SCRAM-SHA-256 записан как более сильный, но тоже
  неподдерживаемый дополнительный механизм. Ни один SCRAM mechanism не объявлен.
- T263 в `docs/acceptance.tsv` помечен SUPERSEDED как исторический audit;
  актуальный пробел не закрыт. Это документационная сверка, код и тесты не
  менялись. Источники: [RFC 5804 §2.1](https://www.rfc-editor.org/rfc/rfc5804.html#section-2.1),
  [RFC 7677](https://www.rfc-editor.org/rfc/rfc7677.html).
- G18 остаётся активной; следующий этап требует verifier format и полного
  ManageSieve SASL exchange, не преждевременной рекламы capability.

### 2026-09-28: G18 independent SMTP wire acceptance for legacy PHC, scoped PASS T317

- Новый `tests/blackbox/smtp_legacy_phc_migration.py` использует Python
  `smtplib` как независимый клиент. На одноразовом Linux сервере стандартный
  bootstrap `.phc2` перенесён в legacy `.phc`; SMTP TLS AUTH PLAIN прошёл,
  новая запись опубликована, оригинальные байты `.phc` сохранились.
- Повторный wire-вход был выполнен с временно переименованным `.phc`, поэтому
  подтверждено чтение нового формата, а не fallback. Исходный legacy файл
  восстановлен тестом. Это закрывает wire-пробел T316 только для SMTP; другие
  протоколы и Litterkeep app не проверялись.
- Linux использовал уже существующий `rust:1.97-bookworm`; новый image не
  создавался. Одноразовый сервис остановлен, контейнер исчез,
  `./data/g18-legacy-phc-20260928` оставлен как acceptance fixture.
  `smtp_data_line_bound.py`
  пользователя не менялся.
- G18 остаётся активной. В следующем этапе продолжить RFC-gap аудит других
  протоколов; SCRAM-SHA-1 обмен ManageSieve пока отсутствует и не рекламируется.

### 2026-09-28: G18 безопасная миграция legacy PHC, scoped PASS T316

- Успешная аутентификация старого `.phc` теперь создаёт отдельную Argon2
  запись `.phc2` с SASLprep StoredValue во временный файл, затем публикует
  готовый inode атомарной жёсткой ссылкой. Старый файл не удаляется; новая
  запись получает приоритет. Конкурентная миграция проверяет уже готовую
  запись, а не читает частично записанный файл.
- Ошибки чтения/записи проходят отдельным `io::Result<bool>` до протокола:
  IMAP, SMTP, POP3 и ManageSieve возвращают временный отказ, а не маскируют
  проблему диска под неверный пароль. Юнит-тест подтверждает переход к
  нормализованному варианту после миграции. Это scoped PASS, не завершение G18.
- Windows Rust 1.97.1: `cargo fmt --check`, последовательные
  `cargo test --all-targets` (877 library + 1 CLI, 4 ignored) и strict Clippy
  прошли. Один параллельный общий прогон поймал несвязанный конфликт имён
  временного файла Windows; повторный последовательный suite прошёл.
- Linux Docker Rust 1.97.1: те же fmt, тесты (986 library + 1 CLI, 4 ignored)
  и strict Clippy прошли. Использован существующий `rust:1.97-bookworm`,
  одноразовые контейнеры запускались с `--rm`, новых образов не создавалось.
  Одновременная миграция проверена unit-тестом на обеих платформах.
- Оставленный пользователем `smtp_data_line_bound.py` не менялся. Остаток G18:
  независимая protocol wire-проверка legacy-перехода и SCRAM state machine.

### 2026-09-28: G18 SASLprep Argon2 credential storage, scoped PASS T315

- Подключила RFC 4013 к общей границе `Accounts`: новые Argon2 записи
  нормализуются в StoredValue-контексте и сохраняются под отдельным
  `SaslPrepCredentials` file kind (`.phc2`); query passwords подготавливаются
  перед проверкой. SMTP/IMAP/POP3/ManageSieve используют общий owner auth path.
- Старые `.phc` не объявляются SASLprep credentials: совместимость сохраняет
  проверку и подготовленного query, и прежних exact raw bytes. Автоматической
  перезаписи нет; raw fallback для legacy credentials остаётся явным пробелом.
- Windows Rust 1.97.1: fmt, strict Clippy `-D warnings`, all-targets:
  880 library + 1 CLI прошли. Linux Docker Rust 1.97.1: fmt, strict Clippy,
  985 library + 1 CLI прошли. Одноразовый container удалён через `--rm`,
  отдельный image не создавался. G18 ACTIVE; независимая protocol wire-проверка
  Unicode password login и безопасная миграция старых PHC ещё нужны.

---

[GOAL.md](../../GOAL.md) · [Навигация по документации](../README.md)
