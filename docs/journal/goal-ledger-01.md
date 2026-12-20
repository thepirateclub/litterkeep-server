# Goal ledger, часть 1 из 27

Фрагмент хронологического журнала [GOAL.md](../../GOAL.md): записи 1-24
в исходном порядке файла. Записи отражают состояние на дату записи.

### 2026-09-29: G18 RFC 5228 fileinto/redirect octet AST, PARTIAL T447

- Аргументы `fileinto`, `fileinto :copy`, `redirect` и `redirect :copy` теперь
  сохраняют raw octets через parser и AST. UTF-8 требуется только на
  mailbox/address runtime boundary: корректный `${unicode:...}` доходит до
  delivery plan, а binary target принимается как валидная Sieve string и при
  исполнении даёт typed runtime error вместо parse error.
- Vacation и Variables `set` поля пока текстовые; ManageSieve wire acceptance
  для action octets не запускался. `encoded-character`/`variables` не
  рекламируются.
- Windows Rust 1.97.1: `cargo fmt --check`, `cargo test --all-targets`
  (1154 library + 1 CLI passed, 4 ignored), strict Clippy и diff-check прошли.
  Linux Docker Rust 1.97.1: locked all-target (1280 library + 1 CLI passed,
  4 ignored), strict Clippy прошли. Переиспользованы локальные Cargo cache и
  target под `./data`; тестовые контейнеры `--rm`, новый image не создавался.
  Изменение в `tests/blackbox/smtp_data_line_bound.py` сохранено отдельно.

### 2026-09-29: G18 RFC 5228 encoded-character string decoding, PARTIAL T446

- Добавлено декодирование `${hex:...}` в произвольные октеты и
  `${unicode:...}` в последовательность UTF-8 Unicode scalar только при
  начальном, регистрозависимом `require "encoded-character"`. Обработка идёт
  после quoted escape и
  multiline dot-unstuffing, до построения AST. RFC vectors покрывают malformed
  literal, nested encoding, case-insensitive sequence names, multiple Unicode
  scalars, NUL/octet output, invalid Unicode scalar и unescaping order.
- Это не полная поддержка capability: некоторые action/string AST границы
  требуют UTF-8, поэтому `encoded-character` не рекламируется. Не проверены
  ManageSieve raw-byte wire scripts, полный Unicode conformance corpus и
  сквозные binary action values. Variables также остаётся скрытым.
- Windows Rust 1.97.1: `cargo fmt --check`, `cargo test --all-targets`
  (1150 library + 1 CLI passed, 4 ignored) и strict Clippy прошли. Linux
  `rust:1.97-bookworm`: locked all-target (1276 library + 1 CLI passed,
  4 ignored) и strict Clippy прошли. Использованы `./data/g23-cargo-home` и
  `./data/g18-rfc5229-byte-ast-target`; контейнеры `--rm`, image не создан.
  Независимый пользовательский diff сохранён.

### 2026-09-29: G18 RFC 5229 byte-valued parser, AST and matcher, PARTIAL T445

- `parse_octets(&[u8])` теперь является production API; Sieve `StringMatch` keys
  и `Condition::String.sources` сохраняют октеты. `is`, `contains` и `matches`
  сопоставляют их без преобразования lossy UTF-8; поиск подстроки использует
  линейный KMP. End-to-end unit regressions проходят от parser до runtime для
  литерала с октетами `FF 80`.
- Граница остаётся частичной: byte literals без `${` сохраняются как есть.
  Если interpolation marker есть, Variables path пока требует корректный
  UTF-8 и использует строковый VariableStore. Actions/set/vacation AST остаются
  строковыми, `encoded-character` не декодируется, ManageSieve wire raw octets
  не проверялись. Capability `variables` не рекламируется.
- Windows Rust 1.97.1: `cargo fmt --check`, `cargo test --all-targets`
  (1142 library + 1 CLI passed, 4 ignored) и strict Clippy прошли.
  Linux `rust:1.97-bookworm`: `cargo test --locked --all-targets` (1268 library
  + 1 CLI passed, 4 ignored) и strict Clippy с `CARGO_INCREMENTAL=0` прошли.
  Использованы локальные `./data/g23-cargo-home` и
  `./data/g18-rfc5229-byte-ast-target`; временные контейнеры `--rm`, образ не
  создавался. Изменение `tests/blackbox/smtp_data_line_bound.py` сохранено и
  не включено в этап.

### 2026-09-29: G18 RFC 5228 lexer octet preservation, PARTIAL

- Lexer принимает byte-slice и сохраняет quoted/multiline tokens как
  `Vec<u8>`; регрессия подтверждает байты `FF 80` без lossy conversion. Syntax
  atoms остаются ASCII, NUL и bare CR/LF отвергаются. Parser пока отклоняет
  non-UTF-8 tokens при переходе к текстовому AST, поэтому это только первый
  внутренний этап, а не сквозная RFC реализация.
- `cargo test --lib quoted_string_`: 6 passed, включая две новые lexer byte
  regressions; `cargo test --all-targets`: 1 139 library + 1 CLI passed,
  4 ignored; `cargo clippy --all-targets -- -D warnings` и `cargo fmt --check`
  прошли. Первоначальный ошибочный filter запустил ноль тестов и не засчитан.
  Linux/Docker acceptance пока NOT RUN. Пользовательская правка
  `tests/blackbox/smtp_data_line_bound.py` сохранена; Docker не использовался,
  контейнеров и образов не создавалось.
- RFC 5228 §2.4.2.4 требует сначала обработать quoted-string
  escape/dot-unstuffing, затем `encoded-character`; RFC 5229 expansion следует
  после этого. `docs/sieve-extension-audit.md` уточнён: нужен сквозной
  byte-string тип от parser/AST до сравнения/actions. `variables` остаётся не
  рекламируемым. Первичный источник:
  [RFC 5228 §2.4.2.4](https://www.rfc-editor.org/rfc/rfc5228.html#section-2.4.2.4).
- Следующий кодовый этап: провести байтовое значение через parser и AST,
  затем добавить RFC encoded-character vectors и byte-exact runtime tests;
  capability не подключать до сквозной проверки.

### 2026-09-29: G18 ManageSieve dynamic-selector wire acceptance, PARTIAL T443

- Независимый wire client загружает и активирует Sieve script через
  ManageSieve CHECKSCRIPT/PUTSCRIPT/SETACTIVE, отправляет письмо через SMTP и
  проверяет mailbox через IMAP. Runtime selector-ы `${cmp}` и `${part}` дают
  доставку только в `Invoices`, INBOX остаётся пустым. Greeting проверяется на
  отсутствие Variables: это server-path evidence, не совместимость клиента.
- На том же Linux Rust listener прошёл обновлённый ManageSieve literal -> SMTP
  -> IMAP black-box. Исправлен test-client framing: после literal bytes он
  отправляет завершающий CRLF; greeting и RFC 5804 `DELETESCRIPT active`
  проверяются по фактическому capability list и ответу `NO (ACTIVE)`.
  Серверная логика при этом не менялась.
- Использованы существующий `rust:1.97-bookworm`, `./data/g23-cargo-home`,
  `./data/g18-sieve-dynamic-selector-target` и local fixtures в `./data`.
  Оба listener container остановлены и отсутствуют; образы не создавались.
  Клиент был независимым Python-клиентом, приложение Litterkeep не подключалось.
  G18 остаётся ACTIVE: Variables не рекламируется, RFC 5228
  `encoded-character` и полный профиль остаются незакрытыми.

### 2026-09-29: G18 RFC 5229 dynamic envelope-part selectors, PARTIAL T442

- AST сохраняет envelope-part arguments как static/variable enum, не теряя
  исходную строку. При `require "variables"` selector раскрывается в момент
  `envelope` test-а и разрешается только в `from`/`to`; неизвестное значение
  вызывает typed runtime failure. Dynamic selector без Variables и ссылка на
  неразрешённый namespace отклоняются при загрузке.
- Parser/runtime regressions покрывают capability gating, namespace policy,
  текущее значение переменной и отказ на неподдерживаемом раскрытом значении.
  Windows Rust 1.97.1 all-target: 1 137 library + 1 CLI прошли, 4 ignored;
  strict Clippy, rustfmt и diff-check прошли. Linux Docker Rust 1.97.1
  all-target: 1 263 library + 1 CLI прошли, 4 ignored; переиспользованы
  `rust:1.97-bookworm`, `./data/g23-cargo-home` и
  `./data/g18-rfc5229-envelope-selector-target`; контейнер `--rm`, image не
  создавался.
- T442 закрывает последний известный RFC 5229 dynamic selector из матрицы,
  кроме `encoded-character`; расширение всё ещё не рекламируется до общего
  conformance/ManageSieve acceptance, G18 остаётся ACTIVE.

### 2026-09-29: G18 RFC 5229 dynamic comparator selectors, PARTIAL T441

- `:comparator` сохраняет строку с переменной и раскрывает её в момент оценки
  условия, после чего значение повторно разбирается в поддерживаемый enum.
  Dynamic selector без `require "variables"` отклоняется при загрузке;
  неизвестный раскрытый comparator приводит к typed `VariableRuntime`.
- Регрессии проверяют `string` и `address` comparator-ы, текущее значение
  переменной, compile-time требование Variables/namespace и runtime отказ на
  неподдерживаемом имени. Windows Rust 1.97.1 all-target: 1 134 library +
  1 CLI прошли, 4 ignored; strict Clippy, rustfmt и diff-check прошли. Linux
  Docker Rust 1.97.1 all-target: 1 260 library + 1 CLI прошли, 4 ignored;
  использованы существующий `rust:1.97-bookworm`, `./data/g23-cargo-home` и
  `./data/g18-rfc5229-comparator-target`; одноразовый `--rm`, image не создан.
- RFC 5229 профиль остаётся частичным: comparator завершён для текущих двух
  comparator-ов; envelope-part selector strings, RFC 5228 `encoded-character`,
  полный acceptance и ManageSieve discovery/interoperability открыты. Variables
  не рекламируется, G18 остаётся ACTIVE.

### 2026-09-29: G18 RFC 5229 namespace load-time validation, PARTIAL T440

- Если script требует `variables`, AST namespace pass проверяет string arguments
  у всех actions/conditions до публикации. Namespace без требуемого capability
  отклоняется при загрузке, включая недостижимые ветви; без Variables обычные
  строки остаются literal. Namespace `variables.*` объявлен самим Variables,
  но не содержит модифицируемых значений, поэтому неизвестные имена дают empty.
- Regression покрывает namespace в `set` и test-аргументах, включённое и
  выключенное extension, а также RFC 5229 backslash quoting до expansion,
  `\${foo}`, `\\${foo}` и literal-dollar одно-проходный образец. Windows
  Rust 1.97.1 all-target: 1 130 library + 1 CLI прошли, 4 ignored; strict
  Clippy, rustfmt и diff-check прошли. Linux Docker all-target после одного
  несвязанного transient `NotFound` в Store test, прошедшего изолированно:
  1 256 library + 1 CLI прошли, 4 ignored при полном повторном прогоне; новый
  source assertion по unreachable branch также прошёл targeted тестом.
  Существующий образ/cache, target `./data/g18-rfc5229-namespace-target`,
  одноразовые контейнеры `--rm`, image не создавался.
- Обход namespace вынесен в отдельные `variables/namespace.rs` и
  `validate_namespace.rs`; `validate.rs` остаётся короче 300 строк. RFC 5228
  `encoded-character` expansion и подстановки comparator/envelope-part selector
  ещё остаются; Variables не рекламируется, G18 ACTIVE.

### 2026-09-29: G18 RFC 5229 dynamic `vacation` strings, PARTIAL T439

- Vacation `:subject`, `:from`, `:addresses`, `:handle` и reason раскрываются
  только при `require "variables"`, непосредственно при выполнении action.
  Статическая validation пропускает только аргумент с variable reference;
  после expansion повторно проверяются mailbox-list/single mailbox и MIME
  entity. Ответный renderer сохраняет собственную независимую проверку MIME.
- Три regressions покрывают все string-поля, корректный MIME entity, запрет
  header injection через динамический `:from` и запрещённый MIME `Bcc` field.
  Windows Rust 1.97.1 all-target: 1 127 library + 1 CLI прошли, 4 ignored;
  strict Clippy, rustfmt и diff-check прошли. Linux Docker all-target: 1 253
  library + 1 CLI прошли, 4 ignored; existing image/cache, target
  `./data/g18-rfc5229-vacation-target`, disposable `--rm`, image не создавался.
- RFC 5229 escaping/encoded-character provenance, namespace compile-time
  diagnostics и достоверное ManageSieve capability advertisement ещё не
  завершены; `variables` остаётся скрытой, G18 ACTIVE.

### 2026-09-29: G18 RFC 5229 dynamic `redirect` target, PARTIAL T438

- `redirect` и `redirect :copy` раскрывают строку адреса в точке действия при
  включённом Variables, затем executor требует ровно один допустимый RFC 5322
  mailbox до добавления в DeliveryPlan. Дальнейшая Store allowlist и hop-limit
  policy остаётся неизменной и применяется как прежде; неверная динамическая
  строка приводит к атомарному runtime fallback.
- Регрессия принимает подстановку одного адреса и отклоняет раскрытие в два
  mailbox. Windows Rust 1.97.1 all-target: 1 124 library + 1 CLI прошли,
  4 ignored; strict Clippy, rustfmt и diff-check прошли. Linux Docker all-target:
  1 250 library + 1 CLI прошли, 4 ignored; существующий образ/cache,
  `./data/g18-rfc5229-redirect-target`, disposable `--rm`, новый image не
  создавался.
- Динамические `vacation` строки ещё не подключены; корректность всей RFC 5229
  string provenance и capability discovery остаётся незавершённой. G18 ACTIVE.

### 2026-09-29: G18 RFC 5229 dynamic `fileinto` target, PARTIAL T437

- `fileinto` и `fileinto :copy` раскрывают mailbox string при достижении action
  в script с `require "variables"`. После expansion повторно проверяются
  mailbox path segments, так что переменная не обходит запрет пустых сегментов
  и traversal `.`/`..`. Без Variables сохраняется исходный буквальный target.
- Регрессия проверяет `Invoices/2026` и запрещённый `${folder} -> ../outside`.
  Windows Rust 1.97.1 all-target: 1 123 library + 1 CLI прошли, 4 ignored;
  strict Clippy, rustfmt и diff-check прошли. Linux Docker all-target: 1 249
  library + 1 CLI прошли, 4 ignored; existing image/cache, отдельный target
  `./data/g18-rfc5229-fileinto-target`, container `--rm`, image не создавался.
- Динамические `redirect` и `vacation` строки ещё не подключены; Variables
  capability не рекламируется. G18 остаётся ACTIVE.

### 2026-09-29: G18 RFC 5229 ordinary condition-string expansion, PARTIAL T436

- Подключено раскрытие string arguments в `header`, `address`, `envelope` и
  `exists` непосредственно перед оценкой соответствующего test-а. Источники,
  списки заголовков и comparator keys используют общий ограниченный expansion
  алгоритм и текущие captures. Без `require "variables"` все аргументы
  остаются буквальными строками RFC 5228.
- Интеграционная регрессия задаёт через `set` имена header/address и ключи,
  затем проверяет `header`, `exists`, `address` и SMTP-envelope `to`. Отдельный
  тест подтверждает literal semantics без Variables capability. Windows Rust
  1.97.1 all-target: 1 122 library + 1 CLI прошли, 4 ignored; strict Clippy,
  rustfmt, diff-check прошли. Linux Docker all-target: 1 248 library + 1 CLI
  прошли, 4 ignored; использованы существующие image/cache, target
  `./data/g18-rfc5229-condition-strings-target`, контейнер `--rm`, новый image
  не создавался.
- Не раскрываются динамические аргументы `fileinto`, `redirect`, `vacation`;
  quoting/encoded-character provenance и load-time namespace диагностика всё
  ещё отсутствуют. `variables` не рекламируется, G18 остаётся ACTIVE.

### 2026-09-29: G18 RFC 5229 `string` test, PARTIAL T435

- Добавлен typed test `string` со списками source/key, общими match/comparator
  tags, runtime expansion во время оценки и точным сохранением whitespace.
  Успешный `:matches` обновляет те же byte match-variables; left-to-right
  short-circuit не исполняет пропущенные тесты. `variables` обязателен.
- Добавлены проверки exact whitespace и расширения переменных, list arguments,
  capture extraction, short-circuit и ошибки запрошенного invalid UTF-8 capture.
  Runtime diagnostic `variables-runtime-error` также теперь восстанавливается
  из своего durable code. Windows Rust 1.97.1 all-target: 1 120 library + 1
  CLI прошли, 4 ignored; strict Clippy, rustfmt, diff check прошли. Linux Docker
  all-target: 1 246 library + 1 CLI прошли, 4 ignored; existing
  `rust:1.97-bookworm`/Cargo cache reused, отдельный target
  `./data/g18-rfc5229-string-target`, disposable `--rm`, image не создавался.
  Это частичный RFC 5229 слой, не полный профиль.
- ManageSieve пока не рекламирует `variables`: прочие строковые аргументы
  условий/действий ещё не раскрываются, lexer не сохраняет escaping provenance,
  а namespace errors не выявляются при загрузке script. G18 остаётся ACTIVE.

### 2026-09-29: G18 RFC 5229 Variables `set` parser and runtime, PARTIAL T434

- `set` is now parsed into a typed action only when `variables` is required. The
  parser recognizes all six case-insensitive modifiers, rejects unknown tags,
  invalid constant names and conflicting modifier precedence groups. Runtime
  evaluation uses one execution-local store, expands named and byte-backed match
  captures at the action statement, then applies modifiers and stores the value.
  Non-UTF-8 captures are decoded only when referenced; invalid selected octets
  fail the Sieve action instead of being lossily rewritten.
- Four execution regressions and a parser capability/name/modifier regression
  pass. Windows Rust 1.97.1 `cargo test --all-targets`: 1,115 library + 1 CLI
  passed, 4 ignored. Linux Docker Rust 1.97.1: 1,241 library + 1 CLI passed,
  4 ignored. Strict Clippy, rustfmt, diff check pass on Windows. Reused
  `rust:1.97-bookworm`, `./data/g23-cargo-home` and
  `./data/g18-rfc5229-set-expanded-target`; container used `--rm`, no image was
  created.
- The implementation is partial: RFC 5229 expansion for other string-valued
  arguments and its `string` test remain absent. ManageSieve does not advertise
  `variables`; no full RFC 5229 conformance or application interoperability is
  claimed. G18 remains ACTIVE.

### 2026-09-29: G12 Sieve glob byte captures foundation, PARTIAL T421

- Вынесен glob matcher в отдельную ответственность и добавлен capture API для
  `*`/`?`: byte ranges копируются только после полного match, escaped wildcard не
  захватывает данные, а matcher сохраняет shortest-first поведение ранних `*`.
  Существующий boolean `:matches` использует тот же код, поэтому не создаётся
  второй алгоритм с отличающейся истиной/ложью семантикой.
- Четыре focused tests проверяют wildcard order/minimum, UTF-8 как octets для
  поддерживаемых comparator-ов, escapes и backtracking. Windows Rust 1.97.1
  all-target: 1085 passed, 4 ignored; Linux Docker Rust 1.97.1 all-target:
  1211 passed, 4 ignored. Strict Clippy, rustfmt и diff-check прошли на обеих
  платформах. Linux использовал существующие `rust:1.97-bookworm` и
  `./data/g23-cargo-home`, `./data/g18-relayed-linux-target`; `--rm`, image не
  создавался.
- Capture helper ещё не связан с Sieve variable state. `set`, interpolation,
  modifiers и `${0}`..`${9}` не реализованы; CAPABILITY не изменена. T421 PARTIAL,
  G12 ACTIVE.

### 2026-09-29: G12 unimplemented Sieve extensions fail closed, PARTIAL T420

- Добавлена регрессия для `require` неподдержанных Variables, Body, Reject,
  IMAP4flags, IMAP events, mailboxid, Mailbox metadata и Special-use. Ни одна из
  этих capability не принимается parser/validator-ом молча. Скрипты используют
  корректный базовый `keep`, поэтому исход теста проверяет именно capability.
- Целевой Windows Rust 1.97.1 тест
  `sieve::parser_tests::selected_unimplemented_extension_requirements_fail_closed`
  прошёл (1/1), `git diff --check` прошёл. CAPABILITY и production behavior не
  расширялись; это fail-closed регрессия, не реализация расширений и не PASS.
  T420 PARTIAL, G12 ACTIVE.

### 2026-09-29: G12 modern Sieve extension inventory, PARTIAL T419

- Сверен фактический `SIEVE` capability ManageSieve с текущими источниками:
  `fileinto subaddress envelope copy vacation vacation-seconds`. Создан отдельный
  RFC inventory выбранных современных расширений, которые не рекламируются и
  не должны приниматься за реализованные: Variables, Body, Reject/Ereject,
  IMAP4flags, IMAP events, mailboxid, Mailbox metadata и Special-use delivery.
- Для каждого gap зафиксирована техническая граница следующего этапа; в
  частности `ereject` требует отказа в SMTP до принятия DATA и не может быть
  подменён поздним DSN после доставки в Store.
- Это аудит покрытия документацией, не реализация этих расширений и не PASS.
  RFC Editor подтверждает обновления RFC 5228 документами RFC 5229, 5429, 6785
  и 9042; полный IANA Sieve registry и все сочетания extensions ещё не проверены.
  T419 PARTIAL, G12 ACTIVE.

### 2026-09-29: G18 delayed DSN same-drain SMTP acceptance, PARTIAL T418

- Расширен Linux Store/outbound-service peer test: первый SMTP `421` переводит
  original в retry; после контролируемого due перехода второй `drain` с бюджетом
  2 выполняет retry, сохраняет/publishes delayed DSN и следующей bounded работой
  того же drain доставляет report независимому peer.
- Peer проверяет `MAIL FROM:<>`, original sender в RCPT, DATA completion,
  `Action: delayed`, `Status: 4.0.0`, отсутствие исходного тела и graceful QUIT.
  Drain возвращает один deferred original плюс одну delivered report job;
  после reopen остаётся original с `attempts=2`, report job уже подтверждён.
- Первоначальный T417 GAP был вызван ошибкой диагностического harness: peer
  завершал listener после двух временных отказов и не принимал третий SMTP
  session, который bounded drain правильно использовал для report. T417 помечен
  SUPERSEDED; непрошедший отдельный Worker эксперимент не используется как
  доказательство transport-дефекта.
- Windows Rust 1.97.1 all-target: 1080 library + 1 CLI passed, 4 ignored;
  strict Clippy, rustfmt и diff-check прошли. Linux Docker Rust 1.97.1
  all-target: 1206 library + 1 CLI passed, 4 ignored; strict Clippy и
  rustfmt прошли. Переиспользованы `rust:1.97-bookworm`,
  `./data/g23-cargo-home` и `./data/g18-relayed-linux-target`; контейнер `--rm`,
  образ не создавался.
- Litterkeep client interop и полный RFC 3461 профиль остаются
  непроверенными. T418 PARTIAL, G18 ACTIVE.

### 2026-09-29: G18 delayed DSN report transport diagnostic, SUPERSEDED T417

- Начальная расширенная проверка T416 завершила независимый peer после двух
  временных отказов и не приняла третий SMTP-сеанс, который bounded drain
  использует для отправки delayed report. Из-за неполного test harness попытка
  была записана как GAP; отдельный standalone Worker эксперимент также остался
  без надёжного peer exchange и не давал основания считать серверный transport
  сломанным.
- T418 добавил принимающий третий сеанс и проверил ту же последовательность
  целиком: report доставлен, SMTP поля и MIME проверены, исходная задача осталась
  Deferred. Поэтому T417 SUPERSEDED; прежний эксперимент не считается ни PASS,
  ни доказательством transport-дефекта.

### 2026-09-29: G18 RFC 3461 delayed DSN after retry, PARTIAL T416

- После второй временно неудачной SMTP попытки job, которая остаётся в
  `Deferred`, может сформировать durable `Notice::Delayed`. Политика разрешает
  уведомление при omitted NOTIFY или явном DELAY; FAILURE-only, SUCCESS-only и
  NEVER его не получают. Порог является локальной optional policy, а не
  требованием RFC. Повторная попытка остаётся запланированной; обычный terminal
  failure после исчерпания попыток создаёт отдельный failure notice.
- RFC 3464 сериализует `Action: delayed`, `Status: 4.0.0`; третья MIME часть с
  исходным письмом опущена. Notice имеет отдельный journal tag и восстанавливается
  как due work после перезапуска; idempotency key различает его от последующего
  failure notice. Linux Store/outbound-service integration выполняет два
  последовательных временных 421 ответа, затем проверяет durable null-sender
  report job и retryable исходное сообщение; payload содержит delay DSN поля и
  не содержит исходное тело. Отдельная доставка этого DSN через SMTP peer пока
  не проверена. Unit tests дополнительно проверяют policy, MIME и recovery.
- Windows Rust 1.97.1 all-target: 1080 library + 1 CLI passed, 4 ignored;
  strict Clippy, rustfmt и diff-check прошли. Linux Docker Rust 1.97.1 all-target:
  1205 library + 1 CLI passed, 4 ignored; strict Clippy и rustfmt прошли.
  Переиспользованы `rust:1.97-bookworm`, `./data/g23-cargo-home` и
  `./data/g18-relayed-linux-target`; контейнер `--rm`, образ не создавался.
- SMTP/Store процесс с двумя временными отказами и самостоятельная доставка
  созданного DSN независимому peer-у теперь проверены в T418; клиент Litterkeep
  и полный RFC 3461 lifecycle не проверены. T416 PARTIAL, G18 ACTIVE.

### 2026-09-29: G18 multi-origin relay DSN local strategy, PARTIAL T415

- При route, объединяющем несколько исходных RCPT policy, downstream SMTP
  transaction больше не откладывается. Применяется локальная стратегия RFC
  3461 §5.2.7.3: исходные ENVID/RET/NOTIFY/ORCPT не передаются следующему peer,
  даже если он объявил DSN; исходная политика остаётся durable у Store owner.
  После принятой доставки результат `Relayed` инициирует локальный RFC 3464
  report только для origins с явным `NOTIFY=SUCCESS`; failure policy каждого
  origin по-прежнему используется при отказе downstream RCPT.
- Plain OutboundWorker независимый TCP peer и implicit-TLS pool тест проверяют
  точные команды без downstream DSN параметров, принятие DATA и `Relayed`.
  Unit test отчёта подтверждает включение SUCCESS origin и исключение
  FAILURE-only origin.
- Windows Rust 1.97.1 all-target: 1077 library + 1 CLI passed, 4 ignored;
  strict Clippy и rustfmt прошли. Linux Docker Rust 1.97.1 all-target:
  1202 library + 1 CLI passed, 4 ignored; strict Clippy и rustfmt прошли.
  Переиспользованы `rust:1.97-bookworm`, `./data/g23-cargo-home` и
  `./data/g18-relayed-linux-target`; контейнер запущен с `--rm`, образ не
  создавался, тестировался независимый peer, Litterkeep client interop не
  заявляется.
- Ограничение: DSN-aware downstream-generated SUCCESS/DELAY и расширение
  нескольких исходных адресов в полный RFC 3461 alias/expanded lifecycle ещё
  не реализованы. T415 PARTIAL, G18 остаётся ACTIVE.

### 2026-09-29: G18 single-origin relay SUCCESS notice without downstream DSN, PARTIAL T414

- Исходящий SMTP transport различает принятую relay доставку (`Relayed`) от
  обычного downstream DSN-aware результата. Для peer без `DSN` при явном
  `NOTIFY=SUCCESS` сохраняемый `Notice::Relayed` приводит к RFC 3464
  `Action: relayed`, `Status: 2.0.0`; исходное тело не возвращается. Без явного
  SUCCESS report не создаётся. DSN параметры не отправляются peer без
  capability.
- Queue journal и ключ Store idempotency обобщены до typed `DsnNotice`; старые
  failure tags остаются читаемыми, новый `relayed` tag восстанавливается как
  due work после перезапуска. Linux Store acceptance проходит исходное письмо и
  report через две независимые SMTP session, проверяет MIME поля, отсутствие
  тела source и очистку durable queue. Отдельно проверены worker outcome и
  Store idempotency после reopen.
- Windows Rust 1.97.1 `cargo test --all-targets`: 1075 passed, 4 ignored;
  strict Clippy прошёл. Linux Docker Rust 1.97.1: 1199 library + 1 CLI passed,
  4 ignored; strict Clippy и `cargo fmt --check` прошли. Использован
  существующий `rust:1.97-bookworm`, target `./data/g18-relayed-linux-target`,
  CARGO_HOME `./data/g23-cargo-home`; `--rm` удалил созданный контейнер,
  образ не создавался. Клиент Litterkeep не проверялся.
- T414 закрывает только одно-origin relay SUCCESS при peer без DSN. T415
  добавляет локальную multi-origin стратегию. Delay DSN, downstream DSN-aware
  SUCCESS/DELAY processing и реальная совместимость клиента остаются GAP; G18
  остаётся PARTIAL.

### 2026-09-29: G18 downstream single-origin DSN forwarding, PARTIAL T413

- Outbound `Job` теперь переносит durable typed DSN metadata из Store через
  обычный и TLS pool. EHLO parser распознаёт `DSN` без параметров. Для одного
  source RCPT с одним forwarding destination transport отправляет сохранённые
  MAIL `RET`/`ENVID`, RCPT `NOTIFY`/`ORCPT` только при объявленной peer
  capability. RFC 3461 xtext сохраняет ASCII octets; RFC 6533 UTF-8 ORCPT
  сериализуется 7-bit-safe unitext с проверкой UTF-8 и CR/LF/NUL.
- Два независимых локальных TCP peer теста, подключённых через реальный
  OutboundWorker, проверили точные MAIL/RCPT wire-команды с завершённым DATA и
  deferred multi-origin без MAIL/RCPT. Formatter tests проверяют omission DSN
  параметров без capability, RFC 6533 unitext и отказ malformed UTF-8/CRLF.
  Grouped jobs сейчас переходят в durable Deferred после EHLO и до MAIL/RCPT,
  пока не реализована выбранная политика RFC 3461 §5.2.7.3.
- Windows Rust 1.97.1: 1070 library + 1 CLI tests pass, 4 ignored; строгий
  Clippy и rustfmt pass. Linux Docker Rust 1.97.1: 1194 library + 1 CLI pass,
  4 ignored; rustfmt и strict Clippy pass. Предыдущая flake в Store journal
  прошла отдельно и при повторном full suite.
- Использованы существующий `rust:1.97-bookworm`, `./data/g31-rust-cargo-home`
  и `./data/g36-outbound-dsn-target`; компоненты rustfmt/clippy установлены
  только в одноразовый слой контейнера. `--rm` удалил контейнер, образ не
  создавался. Изменены два существующих Clippy lint-а без suppression.
- Исторический T413 был PARTIAL до T414: одно-origin relay-result для peer без
  DSN теперь реализован. Multi-origin alias strategy, downstream SUCCESS/DELAY,
  независимая forwarding acceptance на implicit TLS и Litterkeep app
  interoperability остаются непроверенными.

### 2026-09-29: G18 RFC 3464 multi-origin failure groups, PARTIAL T412

- Добавлена unit-регрессия сериализатора: для двух исходных RCPT с явным
  `NOTIFY=FAILURE` один failure DSN содержит две отдельные recipient-группы,
  оба `Original-Recipient` и один общий `Original-Envelope-ID`.
- Точечный `cargo test --lib failure_report_keeps_every_origin_recipient_group`
  и группа `cargo test --lib dsn_report` прошли. Полный Windows Rust 1.97.1
  all-target: 1063 library + 1 CLI, 4 ignored. Полный Linux Rust 1.97.1:
  1187 library + 1 CLI, 4 ignored. Строгий Clippy, rustfmt и `git diff --check`
  прошли.
- Исправлена актуальная RFC-сводка: T385/T404 обозначены историческими
  checkpoint-ами; multi-origin report теперь описан как реализованный и
  проверенный unit/Store тестами. Независимая wire acceptance нескольких
  report-групп ещё не проводилась. Delay DSN и downstream SMTP parameter
  propagation остаются GAP; T385/G18 остаётся PARTIAL.
- Linux прогон использовал существующий `rust:1.97-bookworm`, `./data` и
  отдельный `./data/g35-dsn-groups-target`. Одноразовый контейнер с `--rm`
  удалён; новых Docker images не создавалось.

---

[GOAL.md](../../GOAL.md) · [Навигация по документации](../README.md)
