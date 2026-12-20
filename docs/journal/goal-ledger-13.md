# Goal ledger, часть 13 из 27

Фрагмент хронологического журнала [GOAL.md](../../GOAL.md): записи 329-359
в исходном порядке файла. Записи отражают состояние на дату записи.

### 2026-09-25: G17 unknown MIME CTE wire behavior

- Независимый SMTP STARTTLS -> IMAP STARTTLS сценарий теперь посылает часть с
  исходным `Content-Type: text/plain` и неизвестным CTE. На wire проверены
  effective `APPLICATION/OCTET-STREAM` в BODYSTRUCTURE, сохранение обоих raw
  MIME-заголовков, исключение уникального body token из `SEARCH BODY` и
  `NO [UNKNOWN-CTE]` для BINARY.
- PASS: `imap_binary_fetch.py` прошёл целиком вместе с существующими BINARY,
  Base64-noise, Seen и partial checks. Python compile, Windows Cargo suite
  (450 library + 1 binary), strict Clippy, fmt и diff checks прошли. Linux
  runtime image собран для независимой acceptance проверки; Rust source не
  менялся, поэтому Linux test-stage отдельно не заявляется. Stage data:
  `./data/g17-mime-unknown-cte-wire`. Временные контейнер/image удалены;
  `docker ps -a` оставил только `litterkeep-g12-phone`. G17 остаётся RUNNING.

### 2026-09-25: G17 RFC 2045 Base64 wire-compatibility checkpoint

- Независимый `imap_binary_fetch.py` расширен SMTP-доставкой multipart fixture,
  где `!#` встроены внутрь Base64 encoded attachment. Проверка сравнит точные
  decoded octets через IMAP `BINARY.PEEK[2]`; strict RFC 2047 decoder остаётся
  отдельным и не меняется.
- PASS: Windows Rust 1.97.1 suite 450 library + 1 binary, strict Clippy,
  format/diff и Python compile. Актуальный Linux runtime image собран; полный
  независимый `imap_binary_fetch.py` прошёл, включая SMTP -> IMAP Base64-noise
  round-trip и существующие BINARY acceptance checks. Rust source в этом
  checkpoint не менялся, поэтому новый Linux test-stage не заявляется.
  Временный контейнер и image tag удалены; `docker ps -a` оставил только
  `litterkeep-g12-phone`. Stage data сохранена в `./data/g17-mime-base64-wire`.
  G17 остаётся RUNNING.

### 2026-09-25: G17 strict MIME-Version comment handling

- Повторная RFC-сверка выявила, что предыдущий MIME-Version parser удалял все
  whitespace и мог ошибочно принять `1 . 0` как `1.0`. Обработка comments
  разделена: MIME-Version удаляет RFC 822 comments, сохраняя исходные
  пробельные символы; разрешён `1.(comment)0`, но не вставленный whitespace.
- Добавлены прямые тесты обоих comment-removal режимов и отрицательные
  MIME-Version cases. Независимый ManageSieve STARTTLS CHECKSCRIPT принимает
  `1.0`, `1.(comment)0` и комментарии вокруг версии; отвергает `1 . 0`, `2.0`
  и повторные поля.
- PASS: Windows Rust 1.97.1 `cargo test --all-targets --locked` (450 library
  + 1 binary), strict Clippy, `cargo fmt --all -- --check`, `git diff --check`
  и Python compile. Linux Docker Rust 1.97 `test` target: 491 library + 1
  binary, doc-tests, strict Clippy и release build. Независимый
  `tests/blackbox/managesieve_vacation_mime.py` прошёл на свежем release image.
  Временный runtime container и оба image tags удалены; `docker ps -a` оставил
  только `litterkeep-g12-phone`. Stage data сохранена в
  `./data/g17-vacation-mime-version-comments`. G17 остаётся RUNNING.

### 2026-09-25: G17 Sieve vacation MIME-Version checkpoint

- `vacation :mime` теперь допускает отсутствующий MIME-Version (сервер
  добавляет `1.0`) или единственное значение версии `1.0`. RFC 822 comments и
  whitespace в значении нормализуются; дубликаты, повреждённые и неизвестные
  версии отвергаются до сохранения script. Имя поля разбирается через
  `HeaderName::MimeVersion`, сгенерированный ответ не может объявить версию
  MIME, которую сервер не поддерживает.
- Unit проверки прошли (23 vacation-related); независимый ManageSieve CHECKSCRIPT,
  принял один MIME-Version 1.0 с вложенными comments, отверг 2.0 и duplicate.
- PASS: Windows Rust 1.97.1 `cargo test --all-targets --locked` (446 library
  + 1 binary), strict Clippy, `cargo fmt --all -- --check`, `git diff --check`
  и Python compile. Linux Docker Rust 1.97 `test` target: 487 library + 1
  binary, doc-tests, strict Clippy и release build. Независимый
  `tests/blackbox/managesieve_vacation_mime.py` прошёл через STARTTLS.
  Временный runtime container и test/runtime image tags удалены;
  `docker ps -a` оставил только `litterkeep-g12-phone`. Stage data сохранена в
  `./data/g17-vacation-mime-version`. G17 остаётся RUNNING.

### 2026-09-25: G17 RFC 2557 Content-Location URI-reference checkpoint

- `Content-Location` теперь проецируется только при единственном непустом
  значении с синтаксисом RFC 3986 URI-reference. Реализованы схема, relative
  reference, path/query/fragment, percent-encoding, authority, IPv6 и IPvFuture.
  Octets сохраняются: ссылки не разрешаются и не загружаются; IRI и policy
  разрешённых схем остаются вне профиля.
- Добавлены положительные RFC-примеры и отрицательные malformed URI случаи,
  включая malformed percent encoding, IPv6 authority и некорректную схему.
  Независимый IMAP STARTTLS `imaplib` acceptance подтвердил валидные absolute
  и relative locations в BODYSTRUCTURE, исключение `%ZZ` и отсутствие
  extension fields в basic BODY.
- PASS: Windows Rust 1.97.1 `cargo test --all-targets --locked` (445 library
  + 1 binary), strict Clippy, `cargo fmt --all -- --check`, `git diff --check`
  и Python compile. Linux Docker `test` target: 486 library + 1 binary,
  doc-tests, strict Clippy и release build. Временный контейнер и оба
  checkpoint image удалены; `docker ps -a` оставил только
  `litterkeep-g12-phone`. Stage data сохранена в `./data/g17-content-location-uri`.
  G17 остаётся RUNNING.

### 2026-09-25: G17 RFC 9051 Content-MD5 extension checkpoint

- MIME parser сохраняет только одно syntactically valid `Content-MD5` значение:
  RFC 822 comments и folding удаляются, strict Base64 должен декодироваться
  ровно в 16 октетов. Header digest передаётся как есть и не пересчитывается;
  соответствие digest телу не утверждается.
- RFC 9051 scalar/message BODYSTRUCTURE выводит digest в body-MD5 extension
  slot до disposition; basic BODY не получает extensions, multipart не
  использует scalar digest slot. Independent Python `imaplib` STARTTLS acceptance
  проверяет исходное значение на wire и отсутствие его в BODY.
- PASS: Windows Rust 1.97.1 `cargo test --all-targets --locked` (443 library +
  1 binary), strict Clippy, format/diff checks и Python compile. Linux Docker
  Rust 1.97 test target: release build, 484 library + 1 binary, doc-tests и
  strict Clippy. Независимый STARTTLS `imaplib` acceptance подтвердил значение
  body-MD5 перед disposition в BODYSTRUCTURE и отсутствие extensions в BODY.
  Временные image/container удалены; `litterkeep-g12-phone` сохранён. G17
  остаётся RUNNING.

### 2026-09-25: G17 RFC 5322/6532 Content-ID forms checkpoint

- Расширен parser единственного Content-ID: кроме dot-atom поддерживаются
  quoted id-left, domain-literal id-right и UTF-8 atext согласно RFC 6532.
  Проверяются единственный `@` вне кавычек/literal, баланс ограничителей и
  отсутствие управляющих символов. Obsolete RFC 5322 id forms остаются вне
  принятого подмножества; malformed и повторные поля не проецируются.
- Независимый Python `imaplib` STARTTLS acceptance проверяет quoted id-left и
  IPv6 domain literal в basic полях `BODY`/`BODYSTRUCTURE`. UTF-8 identifier
  формы подтверждаются unit-тестом.
- PASS: Windows Rust 1.97.1 `cargo test --all-targets --locked` (440 library +
  1 binary), strict Clippy, format/diff checks и Python compile. Linux Docker
  Rust 1.97 test target: release build, 481 library + 1 binary, doc-tests и
  strict Clippy; независимый STARTTLS `imaplib` acceptance прошёл. Временные
  image/container удалены; `litterkeep-g12-phone` сохранён. G17 остаётся
  RUNNING.

### 2026-09-25: G17 MIME BODY basic identity fields checkpoint

- MIME entity извлекает единственное корректное `Content-ID` из поддерживаемого
  подмножества `<dot-atom@dot-atom>` и единственное `Content-Description` с
  RFC 2047 decoding. Неоднозначные повторы и невалидные значения остаются в raw
  headers, но не проецируются в BODYSTRUCTURE. Quoted id-left и domain-literal
  Content-ID syntax пока не поддерживаются.
- `BODY` и `BODYSTRUCTURE` теперь сериализуют Content-ID/Description в базовых
  MIME-позициях. Расширения disposition/language/location остаются только в
  BODYSTRUCTURE. Независимый Python `imaplib` STARTTLS acceptance подтвердил
  оба basic поля в обоих профилях и отсутствие расширений в BODY.
- PASS: Windows Rust 1.97.1 `cargo test --all-targets --locked` (439 library +
  1 binary), strict Clippy, format и diff check. Linux Docker Rust 1.97 test
  target: release build, 480 library + 1 binary, doc-tests и strict Clippy;
  тот же независимый STARTTLS acceptance прошёл. Временные image/container
  удалены; `litterkeep-g12-phone` сохранён. Реальный клиент Litterkeep не
  проверялся. G17 остаётся RUNNING.

### 2026-09-25: G17 UTF-16 byte-order evidence checkpoint

- Generic `UTF-16` now rejects input shorter than the two initial octets needed
  to inspect a BOM, instead of silently assuming big-endian without checking.
  Explicit `UTF-16BE` and `UTF-16LE` retain their known order and accept empty
  payloads. Regression tests cover both policies. This follows RFC 2781 §4.3.
- Windows Rust 1.97.1: `cargo test --locked` (412 library + 1 binary), strict
  Clippy, `cargo fmt --check` и `git diff --check` прошли. Linux Docker test
  stage: release build, strict Clippy, 453 library + 1 binary tests и
  doc-tests прошли. Socket acceptance и stage data не создавались. Временный
  image удалён, `litterkeep-g12-phone` сохранён. G17 RUNNING.

### 2026-09-25: G17 UTF-16 MIME charset checkpoint

- Добавлено декодирование `UTF-16`, `UTF-16BE` и `UTF-16LE` в общем MIME
  charset-профиле: RFC 2047 encoded-word и RFC 2231 extended filename теперь
  преобразуются без внешней codec-зависимости. Проверены BOM/порядок байтов,
  supplementary scalar через корректную surrogate pair и отказ на неполных
  octets, противоположном BOM, некорректных surrogate. Charset зарегистрирован
  RFC 2781 как unsuitable для MIME `text/*`, поэтому текстовый SEARCH
  намеренно не декодирует body с этими метками.
- Windows Rust 1.97.1: `cargo test --locked` (412 library + 1 binary), strict
  Clippy, `cargo fmt --check` и `git diff --check` прошли. Linux Docker test
  stage: release build, strict Clippy, 453 library + 1 binary tests и
  doc-tests прошли. Socket acceptance не запускался; новые зависимости,
  постоянные контейнеры и stage data не создавались. Временный image удалён,
  `litterkeep-g12-phone` сохранён. G17 RUNNING.

### 2026-09-25: G17 RFC 2046 nested outer-boundary recovery checkpoint

- MIME parser propagates typed multipart close policy through nested entities.
  Within a parent multipart, its already-detected outer delimiter may terminate
  a truncated nested multipart at any depth, including through
  `message/rfc822`; the nested final body keeps exact source octets. The root
  multipart still rejects a missing close delimiter. Regression includes two
  unclosed nested levels and a following sibling part. Behavior checked against
  the explicit receiver requirement in RFC 2046 §5.1.2.
- Windows Rust 1.97.1: `cargo test --locked` (406 library + 1 binary), strict
  Clippy, `cargo fmt --check` и `git diff --check` прошли. Linux Docker test
  stage: release build, strict Clippy, 447 library + 1 binary tests и
  doc-tests прошли. Тесты unit-only; SMTP/IMAP sockets и Litterkeep client не
  проверялись. Временный image удалён, оставлен только `litterkeep-g12-phone`;
  отдельная stage data не создавалась. G17 RUNNING.

### 2026-09-25: G17 multipart closing delimiter bounds epilogue checkpoint

- MIME scanning now stops at the first closing delimiter. Boundary-shaped lines
  in the following epilogue remain epilogue text and cannot consume the
  multipart part budget or cause a valid message to be rejected. Regression
  uses a one-part budget and two delimiter-shaped epilogue lines. Behavior was
  checked against RFC 2046 §5.1.1 grammar (`[CRLF epilogue]` after the close).
- Windows Rust 1.97.1: `cargo test --locked` (404 library + 1 binary),
  `cargo clippy --all-targets --locked -- -D warnings`, `cargo fmt --check` и
  `git diff --check` прошли. Linux Docker test stage: release build, strict
  Clippy, 445 library + 1 binary tests и doc-tests прошли. Временный image
  удалён, в контейнерах остался только `litterkeep-g12-phone`; stage data не
  создавались. Проверка unit-only, SMTP/IMAP и клиентская интеграция не
  запускались. G17 RUNNING.

### 2026-09-25: G17 multipart boundary IMAP socket acceptance

- Независимый Python `imaplib` клиент через STARTTLS сделал IMAP APPEND MIME
  fixture с transport-padding на opening/closing delimiters; сервер вернул
  корректный BODYSTRUCTURE, точные octets первой части и исходные байты
  Base64-вложения через BINARY.PEEK. Linux release image собран, test data
  изолированы в `./data/g17-multipart-padding`.
- Windows Rust 1.97.1: `cargo test --locked` (403 library + 1 binary),
  `cargo clippy --all-targets --locked -- -D warnings`, `cargo fmt --check` и
  `git diff --check` прошли. Linux Docker test stage на Rust 1.97.1: release
  build, strict Clippy, 444 library tests, 1 binary test и doc-tests прошли.
  Socket acceptance использовал только опубликованный IMAP host-порт 52143;
  SMTP port mapping 52587 был доступен, но SMTP-сценарий не запускался.
  Временный контейнер и образ удалены; `litterkeep-g12-phone` сохранён.
  Независимая интеграция с клиентом Litterkeep не проверялась. G17 RUNNING.

### 2026-09-25: G17 multipart preamble boundary CRLF checkpoint

- Исправлен диапазон MIME preamble: CRLF непосредственно перед первым boundary
  delimiter больше не включается в preamble, поскольку RFC 2046 §5.1.1
  относит его к delimiter; собственный завершающий CRLF preamble сохраняется.
  Тест также подтверждает transport-padding на opening/closing delimiters и
  сохранение строки `--boundary-suffix` внутри part.
- Windows Rust 1.97.1: 402 library + 1 binary tests, fmt и strict Clippy PASS.
  Docker Linux Rust 1.97.1: release build, strict Clippy, 443 library + 1
  binary + doc-tests PASS. Проверено unit-тестом; socket acceptance не
  запускался. Временный verification image удалён; остался только ранее
  существовавший `litterkeep-g12-phone`. RFC 2046 §5.1.1 сверена с IETF.
  G17 RUNNING.

### 2026-09-25: G17 multipart/digest BODYSTRUCTURE checkpoint

- IMAP BODYSTRUCTURE regression фиксирует сериализацию headerless
  `multipart/digest`: дочерний `MESSAGE/RFC822`, ENVELOPE вложенного сообщения,
  его default `TEXT/PLAIN`, размеры в исходных октетах и тип `DIGEST` родителя.
  Это проверяет применение RFC MIME default на протокольной проекции, а не
  только на внутреннем MIME tree.
- Windows Rust 1.97.1: 400 library + 1 binary tests, fmt и strict Clippy PASS.
  Docker Linux Rust 1.97.1: release build, strict Clippy, 441 library + 1
  binary + doc-tests PASS. Новая регрессия unit-only, socket acceptance не
  запускался. Временный image удалён; в инвентаре контейнеров только ранее
  существовавший `litterkeep-g12-phone`. G17 RUNNING.

### 2026-09-25: G17 empty MIME header area checkpoint

- MIME header parser принимает пустую header area, ограниченную начальной CRLF;
  body начинается сразу после неё. Это позволяет multipart body-part без
  заголовков получить контекстный default Content-Type, включая
  `message/rfc822` в `multipart/digest`; обычный `multipart/mixed` сохраняет
  default `text/plain`.
- Тесты проверяют точный raw body offset, untyped digest message и untyped
  mixed text. Windows Rust 1.97.1: 399 library + 1 binary tests, fmt и strict
  Clippy PASS. Docker Linux Rust 1.97.1: release build, strict Clippy, 440
  library + 1 binary + doc-tests PASS. Unit-only, socket acceptance не
  запускался. Verification image удалён; в Docker оставлен только ранее
  существовавший `litterkeep-g12-phone`. RFC 2046 §5.1 и §5.1.5 сверены с IETF.
  G17 RUNNING.

### 2026-09-25: G17 multipart/digest default media type checkpoint

- RFC 2046 §5.1.5 default для дочерней части `multipart/digest` теперь
  типизированно выбирает `message/rfc822`; обычные multipart subtype сохраняют
  `text/plain`. Вложенное сообщение затем получает свой отдельный default
  `text/plain`. `multipart/digest` распознаётся отдельным вариантом enum.
- Регрессии проверяют digest child, вложенное сообщение и отсутствие изменения
  mixed default. Windows Rust 1.97.1: 398 library + 1 binary tests, fmt и strict
  Clippy PASS. Docker Linux Rust 1.97.1: release build, strict Clippy, 439
  library + 1 binary + doc-tests PASS. Проверка unit-only, socket acceptance не
  запускался. Временный verification image удалён; в Docker остался только
  ранее существовавший `litterkeep-g12-phone`. RFC 2046 §5.1.5 сверена с IETF.
  G17 RUNNING.

### 2026-09-25: G17 tolerant quoted-printable recovery checkpoint

- Входящий MIME quoted-printable decoder по рекомендации RFC 2045 §6.7
  сохраняет повреждённую `=` escape-последовательность буквально вместо потери
  или отказа от всего body. Строгий decoder оставлен отдельной функцией для
  Sieve vacation `:mime`, который не должен сохранять некорректный исходящий
  entity.
- Unit tests покрывают truncated/invalid escape recovery и сохранение strict
  rejection в Sieve. Windows Rust 1.97.1: 396 library + 1 binary tests, fmt и
  strict Clippy PASS. Docker Linux Rust 1.97.1: release build, strict Clippy,
  437 library + 1 binary + doc-tests PASS. Socket acceptance не запускался.
  `docker build --rm` использован; после теста сверяется inventory. RFC 2045
  §6.7 сверена с IETF Datatracker. G17 RUNNING.

### 2026-09-25: G17 MIME 7bit and 8bit line profile checkpoint

- MIME `7bit` и `8bit` transfer decoders теперь проверяют 998-октетную ширину
  строк, CRLF framing и запрет NUL. Только `8bit` разрешает high-bit octets;
  `binary` сохраняет любой поток без преобразования. Проверка линейная и не
  копирует данные до успешной валидации.
- Windows Rust 1.97.1: 396 library + 1 binary tests, fmt и strict Clippy PASS.
  Docker Linux Rust 1.97.1: release build, strict Clippy, 437 library + 1 binary
  + doc-tests PASS. Socket acceptance не запускался. `docker build --rm` stage
  завершён; inventory будет отражён после проверки. RFC 2045 §§2.7-2.8 сверены
  с IETF Datatracker. G17 RUNNING.

### 2026-09-25: G17 quoted-printable soft-break padding checkpoint, SUPERSEDED BY T100

- Предыдущая реализация ошибочно удаляла буквальные SP/TAB перед `=CRLF`;
  T100 исправляет это поведение по RFC 2045 §6.7 и обновляет регрессии.
- Unit tests исходного checkpoint-а проверяли прежнее ошибочное поведение.
  Windows Rust 1.97.1: 395
  library + 1 binary tests, fmt и strict Clippy PASS. Docker Linux Rust 1.97.1:
  release build, strict Clippy, 436 library + 1 binary + doc-tests PASS. Socket
  acceptance не запускался. `docker build --rm` использован; после stage
  проверяется inventory. RFC 2045 §6.7 сверена с IETF Datatracker. G17 RUNNING.

### 2026-09-25: G17 MIME Content-Transfer-Encoding comments checkpoint

- `Content-Transfer-Encoding` теперь пропускает RFC 822 comments до
  типизированного разбора transfer-encoding token; вложенные комментарии и
  quoted-string обрабатываются общим MIME comment scanner. Тест покрывает
  comments перед `base64` и после него.
- Windows Rust 1.97.1: 394 library + 1 binary tests, fmt и strict Clippy PASS.
  Docker Linux Rust 1.97.1: release build, strict Clippy, 435 library + 1 binary
  + doc-tests PASS. Проверка unit-only, socket acceptance не запускался.
  `docker build --rm` тестировал Linux stage; cleanup inventory проверен после
  сборки. RFC 2045 §3 и §4 сверены с IETF Datatracker. G17 RUNNING.

### 2026-09-25: G17 quoted-printable trailing transport padding checkpoint

- MIME quoted-printable decoder удаляет буквальные SP/TAB в конце hard line
  и объекта, как предписывает RFC 2045 §6.7, но сохраняет encoded `=20`/`=09`.
  Собственный encoder кодирует SP/TAB как hex-octets, чтобы generated soft wrap
  и декодирование оставались обратимыми.
- Добавлены тесты line/end padding, encoded spaces и round-trip. Windows Rust
  1.97.1: 393 library + 1 binary tests, fmt и strict Clippy PASS. Docker Linux
  Rust 1.97.1: release build, strict Clippy, 434 library + 1 binary + doc-tests
  PASS. Socket acceptance не запускался. `docker build --rm` использован для
  тестового stage; контейнерная инвентаризация выполняется перед фиксацией.
  RFC 2045 §6.7 сверена с IETF Datatracker. G17 остаётся RUNNING.

### 2026-09-25: G17 MIME Base64 decoder profile checkpoint

- Декодирование разделено на строгий путь RFC 2047 encoded-word и MIME CTE
  путь RFC 2045 §6.8, который игнорирует октеты вне Base64-алфавита.
  Оба пути сохраняют проверку ширины, padding, нулевых pad bits и отсутствия
  данных после padding. Реализация однопроходная, временно хранит один quantum.
- Unit тесты проверяют допустимое игнорирование мусорных октетов и сохранение
  строгого encoded-word профиля. Windows Rust 1.97.1: 390 library + 1 binary
  tests, fmt и strict Clippy PASS. Docker Linux Rust 1.97.1: release build,
  strict Clippy, 431 library + 1 binary + doc-tests PASS. Независимый black-box
  fixture обновлён, но socket acceptance не запускался. После `docker build
  --rm` в инвентаре остался только `litterkeep-g12-phone`; временных контейнеров
  нет. RFC 2045 §6.8 сверена с IETF Datatracker. G17 остаётся RUNNING.

### 2026-09-25: G17 bounded multipart delimiter collection checkpoint

- MIME tree передаёт multipart parser-у остаток общего `MAX_PARTS` бюджета.
  Линейный проход прекращает накопление delimiter range при превышении числа
  допустимых дочерних частей, вместо построения неограниченного `Vec` до
  проверки рекурсивного дерева. Предел включает закрывающий delimiter.
- Unit тест строит entity с 256 дочерними частями при глобальном бюджете 256 и
  проверяет отказ на этапе bounded collection. Windows Rust 1.97.1: 387 library
  + 1 binary tests, fmt и strict Clippy PASS. Docker Linux Rust 1.97.1: release
  build, strict Clippy, 428 library + 1 binary + doc-tests PASS. Это unit-only,
  сетевой parser acceptance не запускался. `docker build --rm` оставил только
  `litterkeep-g12-phone`; временных контейнеров нет. G17 остаётся RUNNING.

### 2026-09-25: G17 multipart boundary grammar checkpoint

- Парсер RFC 2046 multipart delimiter теперь валидирует boundary по §5.1.1:
  от 1 до 70 ASCII-октетов, только `bchars`, конечный пробел запрещён.
  Проверки покрывают разрешённый punctuation-набор, пустое значение, 70/71
  октет, forbidden octet, non-ASCII и путь разбора multipart entity.
- Windows Rust 1.97.1: 386 library + 1 binary tests, fmt и strict Clippy PASS.
  Docker Linux Rust 1.97.1: release build, strict Clippy, 427 library + 1
  binary + doc-tests PASS. Unit-only, socket black-box не запускался.
  `docker build --rm` оставил только `litterkeep-g12-phone`; временных
  контейнеров нет. RFC 2046 §5.1.1 сверена с IETF Datatracker. G17 RUNNING.

### 2026-09-25: G17 malformed MIME Content-Type fallback checkpoint

- MIME parser applies RFC 2045 §5.2 recommended `text/plain` default when
  Content-Type is syntactically invalid; body SEARCH therefore treats the part
  using the US-ASCII default. The original malformed header remains untouched.
  Duplicate Content-Type fields are rejected instead of selecting the first.
- Unit tests cover malformed parameter syntax, preservation of header/body
  bytes, SEARCH fallback and duplicate rejection. Independent black-box script
  now includes the invalid-header case, but was not run over a socket. Windows
  Rust 1.97.1: 384 library + 1 binary tests, fmt and strict Clippy PASS. Docker
  Linux Rust 1.97.1: release build, strict Clippy, 425 library + 1 binary and
  doc-tests PASS. `docker build --rm` left only pre-existing
  `litterkeep-g12-phone`; no temporary containers remain. RFC 2045 §5.2 was
  checked against the IETF Datatracker. G17 remains RUNNING.

### 2026-09-25: G17 MIME composite transfer-encoding checkpoint

- MIME tree parser сверяет CTE каждого multipart/message entity с RFC 2045 §6.4:
  разрешены только 7bit/8bit/binary. Base64, quoted-printable и unknown CTE
  отклоняются до разборки вложенных byte ranges; повторный недопустимый CTE
  нельзя скрыть последующим допустимым полем. Валидный multipart/8bit остаётся
  читаемым.
- Unit tests покрывают multipart и message/partial с запрещёнными значениями,
  duplicate-CTE bypass и допустимый 8bit. Новые проверки unit-only; независимый
  сетевой MIME/FETCH клиент для этой ошибки не запускался. PASS: Windows Rust
  1.97.1 full suite (377 библиотечных тестов, 1 тест бинаря), strict Clippy,
  fmt и diff-check; Docker Linux Rust 1.97.1 release build, strict Clippy,
  418 библиотечных тестов, 1 тест бинаря и doc-tests. После проверки Docker
  оставлен только контейнер `litterkeep-g12-phone`; временных контейнеров нет.
- RFC 2045 §6.4 сверена с IETF Datatracker. G17 остаётся RUNNING.

### 2026-09-25: G17 unknown MIME transfer-encoding checkpoint

- MIME entity с неизвестным CTE теперь получает эффективный тип
  `application/octet-stream` и не сохраняет параметры объявленного типа в
  структурной проекции; исходные заголовки и encoded body остаются неизменными.
  BODYSTRUCTURE сообщает эффективный тип, SEARCH не просматривает такую часть
  как текст, а BINARY сохраняет обязательный RFC 9051 `NO [UNKNOWN-CTE]`.
- Unit tests проверяют тип/параметры/исходные байты, BODYSTRUCTURE и отсутствие
  текста в SEARCH projection. Black-box сценарий обновлён, но сетевой тест в
  этом checkpoint не запускался. Windows Rust 1.97.1: 379 library + 1 binary
  test, fmt и strict Clippy PASS. Docker Linux Rust 1.97.1: release build,
  strict Clippy, 420 library + 1 binary + doc-tests PASS. Test-stage Docker
  build использовал `--rm`; после него подтверждено отсутствие временных
  контейнеров, `litterkeep-g12-phone` сохранён. RFC 2045 §6.4 и RFC 9051
  сверены с IETF Datatracker. G17 остаётся RUNNING.

### 2026-09-25: G17 duplicate MIME transfer-encoding checkpoint

- Разбор CTE вынесен в отдельный `tree_transfer.rs`, сохранив разделение
  ответственности и лимит в 300 строк для `tree.rs`. Отсутствующий CTE
  трактуется как 7bit; единственный CTE разбирается обычным путём; второе
  Content-Transfer-Encoding поле отклоняется как неоднозначная entity, вместо
  выбора последнего значения и потери смысла предыдущего.
- Тест проверяет unknown + 8bit обход; unit покрытие включает допустимое
  отсутствие/одиночный CTE и ограничения composite. Windows Rust 1.97.1:
  381 library + 1 binary test, fmt и strict Clippy PASS. Docker Linux Rust
  1.97.1: release build, strict Clippy, 422 library + 1 binary + doc-tests
  PASS. После `docker build --rm` в inventory остался только ранее существующий
  `litterkeep-g12-phone`; временных контейнеров нет. Спецификации не задают
  алгоритм разрешения повторного CTE, поэтому повтор отклоняется как
  неоднозначный ввод, а не заявляется как буквальное MUST RFC. G17 RUNNING.

### 2026-09-25: G17 RFC 2047 header-token recognition checkpoint

- Unstructured-header projection распознаёт encoded-word только в начале
  field-body или после ASCII SP/HTAB и только как целый токен до конца значения
  либо LWS. Слитные формы `subject=?...?=` и `=?...?=suffix` остаются исходным
  текстом; соседние валидные encoded-word продолжают декодироваться, а
  разделяющий их LWS опускается.
- Новые границы покрыты unit tests. PASS: Windows Rust 1.97.1 полный suite
  (375 библиотечных тестов, 1 тест бинаря), strict Clippy, fmt и diff check;
  Docker Linux Rust 1.97.1 release build, strict Clippy, 416 библиотечных
  тестов, 1 тест бинаря и doc-tests.
- Независимый сетевой acceptance новых unstructured-header границ не выполнялся.
  RFC 2047 §6.1 сверена с IETF Datatracker. G17 остаётся RUNNING.

### 2026-09-25: G17 RFC 2047 phrase-Q profile checkpoint

- Phrase-context decoder применяет отдельный RFC 2047 §5 allowlist для Q:
  ASCII letters/digits и `!*+-/=_`; `=` требует двух hex digits. Например,
  raw точка принимается общим unstructured-header decoder-ом, но не phrase;
  её encoded form `=2E` допустима. B encoding этим Q-ограничением не затронут.
- PASS: Windows Rust 1.97.1 `cargo fmt --check`, `cargo test --all-targets
  --locked` (374 библиотечных теста, 1 тест бинаря), strict Clippy и
  `git diff --check`. Docker Linux Rust 1.97.1 release build, strict Clippy,
  415 библиотечных тестов, 1 тест бинаря и doc-tests. RFC 2047 §5 сверена с
  текстом RFC в IETF Datatracker.
- Litterkeep network client acceptance для новых Q punctuation границ не
  запускался. После Docker build временных контейнеров нет, сохранён только
  `litterkeep-g12-phone`. G17 остаётся RUNNING.

---

[GOAL.md](../../GOAL.md) · [Навигация по документации](../README.md)
