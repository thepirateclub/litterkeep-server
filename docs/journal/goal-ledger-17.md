# Goal ledger, часть 17 из 27

Фрагмент хронологического журнала [GOAL.md](../../GOAL.md): записи 443-465
в исходном порядке файла. Записи отражают состояние на дату записи.

### G13: IMAP FETCH baseline compatibility checkpoint

- `FETCH` is now represented as a typed list of data items across parser,
  pending request and reactor completion. UID FETCH always emits UID, while a
  requested duplicate UID item is not repeated.
- The standard ALL, FAST and FULL macros expand into their protocol-defined
  typed data-item sets. A combined response is bounded by the session output
  limit before publication.
- `tests/blackbox/smtp_imap_attachment.py` now authenticates over STARTTLS,
  verifies grouped FETCH, ALL/FAST/FULL, UID FETCH auto-response semantics, and
  exact decoded attachment bytes.
- PASS: `cargo fmt --check`; `cargo clippy --all-targets --locked -- -D warnings`;
  `cargo test --all-targets --locked` (192 Windows tests); Linux Docker target
  `docker build -f docker/Dockerfile.linux-test --target test -t
  litterkeep-server:g13-test .` (strict Clippy, 222 tests); Python syntax check;
  Linux STARTTLS SMTP -> IMAP black-box attachment verifier returned
  `sha256=3434bddb77229b18aab16f5a2894661d44505548389f84c11bce6d6b50efa4a4`.
- Data is isolated under `./data/g13-protocol-profile`; black-box TLS trust was
  deliberately disabled for the local generated test certificate. Production
  certificate validation is not part of this test.
- G13 does not close IMAP4rev1: BODY header selectors, RFC side effects, the full
  SEARCH key grammar and advertised extensions remain for G14.
- Standards scope was corrected after RFC lookup: the modern IMAP target is
  IMAP4rev2 (RFC 9051), not just the currently advertised IMAP4rev1. SMTP,
  POP3, MIME and Sieve milestones likewise name their base standards and the
  selected current updates/extensions rather than claiming every optional
  extension exists.
- Next: G14, inventory each mandatory IMAP4rev2 command/data grammar against
  executable tests, then implement missing semantics without widening CAPABILITY.

### 2026-09-24: G14 BODY sections and durable Seen checkpoint

- Реализованы RFC BODY section selectors `HEADER`, `TEXT`,
  `HEADER.FIELDS`/`.NOT`, вложенные `message/rfc822` selectors, MIME part bytes
  и partial octet ranges. Field matching не зависит от регистра, повторяющиеся
  поля и исходные folded bytes сохраняются.
- Обычный `BODY[...]` и `RFC822` для writable SELECT теперь сначала записывают
  `\\Seen` через единственный Store owner, затем выдают FETCH. `BODY.PEEK[...]`
  и FETCH в `EXAMINE` не меняют флаг; другие ожидающие IDLE-клиенты получают
  durable FLAGS notification.
- PASS: Windows format/strict Clippy/199 тестов; Linux Docker release build,
  strict Clippy и 231 тест, включая два reactor unit-теста Seen; независимый
  STARTTLS SMTP -> IMAP-клиент сверил `HEADER`, `TEXT`, `HEADER.FIELDS` и
  `.NOT`, подтвердил точные октеты вложения (`sha256=4c7872cd574aabe5cdc9a29678b88b178ef4aac98f051455ff87e207eeea9759`),
  отсутствие `\\Seen` после PEEK и появление после BODY. После остановки и
  повторного запуска сервера отдельное подключение подтвердило сохранение
  `\\Seen`. Данные: `./data/g14-imap-body-sections`.
- G14 остаётся RUNNING: этот checkpoint не подтверждает полный RFC 9051 набор
  команд/расширений и совместимость всего IMAP4rev1 профиля. G15-G18 не начаты.

### 2026-09-24: G14 decoded MIME SEARCH checkpoint

- `BODY`/`TEXT` теперь сравнивают декодированные `text/*` leaf parts: Base64 и
  quoted-printable переводятся в октеты, затем применяется ограниченный charset
  профиль US-ASCII, UTF-8 и ISO-8859-1. RFC 2047 encoded-word декодируется в
  outer headers и MIME-part headers; `HEADER` использует decoded outer values.
  `BODY` не ищет внешние заголовки и не сканирует
  `application/octet-stream` attachment bytes. Projection строится один раз на
  сообщение в пределах одного SEARCH.
- Неизвестная charset и некорректный текст не дают raw-octet совпадений. На
  момент этого checkpoint оставался пробел: неизвестный Content-Transfer-Encoding
  пропускался, а RFC 9051 требует tagged `NO [UNKNOWN-CTE]`. Исправление этого
  поведения зафиксировано отдельным checkpoint ниже. Другие MIME charset пока
  не поддерживаются и не дают совпадений.
- PASS: Windows `cargo fmt --check`, strict Clippy и 209 тестов; Docker Linux
  Rust 1.97 test target прошёл strict Clippy и 241 тест; независимый Python
  STARTTLS-клиент подтвердил Base64 UTF-8, quoted-printable UTF-8,
  RFC 2047 outer/MIME заголовки, различие BODY/TEXT и исключение бинарного
  вложения (`PASS imap-search-mime`). Python syntax и structural audit также
  прошли: 241 Rust-файл, каждый не более 300 строк, `mod.rs` отсутствует.
  Тестовый контейнер `litterkeep-g14-search-mime` удалён после проверки;
  данные сохранены в `./data/g14-search-mime`.
- SEARCH остаётся PARTIAL: неподдерживаемые MIME charset, SAVE/`$`, полный
  mandatory SEARCH key set и полная IMAP4rev2 grammar не закрыты. CAPABILITY
  по-прежнему не объявляет IMAP4rev2.

### 2026-09-24: G14 UNKNOWN-CTE error response checkpoint

- Если BODY/TEXT projection встречает `text/*` часть с неизвестным
  Content-Transfer-Encoding, typed MIME error теперь доходит до SEARCH
  completion. Сервер завершает tagged команду ответом `NO [UNKNOWN-CTE]` и не
  публикует уже вычисляемый или частичный список совпадений. Неизвестная charset
  остаётся отдельным ограничением и не вызывает raw-octet matching.
- PASS: Windows format, strict Clippy, 210 тестов; Docker Rust 1.97 release
  build, strict Clippy и 242 теста. Независимый STARTTLS-клиент повторно
  проверил MIME positive/negative cases и добавил неизвестный CTE в mailbox с
  иным совпадающим сообщением: ответ был `NO [UNKNOWN-CTE]`, без untagged SEARCH
  результата (`PASS imap-search-mime`). Контейнер `litterkeep-g14-search-cte`
  удалён, данные остались в `./data/g14-search-mime`.
- G14/Search остаётся PARTIAL: charset вне текущего профиля, SAVE/`$`, полный
  mandatory SEARCH key set и полная IMAP4rev2 grammar ещё не закрыты.

### 2026-09-24: G14 SEARCH SAVE session-result checkpoint

- SEARCH RETURN принимает SAVE как типизированный ESEARCH option. Успешная
  команда сохраняет UID projection в конкретной IMAP-сессии. Один SAVE подавляет
  ESEARCH response; SAVE вместе с ALL/COUNT сохраняет весь результат, а SAVE
  вместе только с MIN/MAX сохраняет соответствующие крайние сообщения.
  `$` распознаётся как отдельный SearchKey и работает в SEARCH и UID SEARCH,
  независимо от того, каким из этих двух режимов набор был сохранён.
- Обычный SEARCH не изменяет набор. SEARCH RETURN SAVE, завершившийся NO,
  очищает его; BAD grammar не меняет. Успешный SELECT/EXAMINE очищает набор,
  EXPUNGE/MOVE удаляет из него выбывшие UIDs. Независимый STARTTLS тест
  проверяет сохранение, cross-mode UID/sequence projection, отсутствие утечки
  в другую сессию, не-SAVE NO сохранение, SAVE NO очистку и SELECT reset.
- PASS: Windows Rust 1.97 `cargo fmt --check`, strict Clippy и 212 тестов;
  Docker Linux Rust 1.97 release build, strict Clippy и 246 тестов. Независимый
  Python STARTTLS клиент подтвердил MIME SEARCH и SEARCH SAVE сценарии
  (`PASS imap-search-mime`). Python syntax и structural audit прошли: 241
  Rust-файл, все не более 300 строк, `mod.rs` отсутствует. Созданный
  `litterkeep-g14-searchres` удалён; этапные данные сохранены в
  `./data/g14-search-mime`.
- Это не завершённый SEARCHRES профиль: `$` в FETCH/STORE/COPY/UID EXPUNGE
  не принимается, поэтому `SEARCHRES` capability не рекламируется. G14/Search
  остаётся PARTIAL вместе с другими незакрытыми SEARCH keys, MIME charset и
  полным IMAP4rev2 baseline.

### 2026-09-24: G14 ESEARCH empty-result projection checkpoint

- Исправлена сериализация пустого `SEARCH RETURN` результата: ESEARCH остаётся
  в ответе; ALL/MIN/MAX опускаются; COUNT 0 включается только если COUNT был
  запрошен. Пустой `RETURN ()` продолжает означать ALL и не подменяется COUNT.
- PASS: Windows Rust 1.97 format, strict Clippy и 212 тестов; Linux Docker
  Rust 1.97 release build, strict Clippy и 246 тестов. Независимый STARTTLS
  `tests/blackbox/imap_esearch.py` подтвердил непустой ESEARCH и пустые выборки
  ALL, ALL/MIN/MAX/COUNT и `RETURN ()`. Контейнер `litterkeep-g14-esearch-empty`
  удалён после проверки; использованы этапные данные `./data/g14-esearch`.
- G14 остаётся RUNNING: SEARCH/ESEARCH все ещё PARTIAL; ещё требуются `$`
  message sets в других командах, полный mandatory search-key set, charset
  профиль и остальной IMAP4rev2 baseline.

### 2026-09-24: G14 SEARCH key RFC inventory checkpoint

- Сверка с перечнем search keys RFC 9051 отделила реализованные parser/evaluator
  от фактической семантики. `KEYWORD` и `UNKEYWORD` отсутствуют, так как message
  model и durable FLAGS journal поддерживают только системные биты. SUBJECT,
  FROM, TO, CC и BCC пока сканируют decoded RFC 5322 header values, а не
  единую IMAP ENVELOPE projection; на malformed и необычных заголовках это
  оставляет несовместимость. Границы записаны в `docs/imap-profile.md`.
- Этот checkpoint намеренно не помечает SEARCH полным: следующий этап должен
  безопасно добавить durable custom flags и их APPEND/STORE/COPY/MOVE/FETCH/replay
  семантику, а отдельный сетевой этап должен выровнять address criteria с
  ENVELOPE. Источник нормы: RFC 9051, раздел 6.4.4.
- G14 остаётся RUNNING; capability IMAP4rev2/SEARCHRES не расширялась.

### 2026-09-24: G14 envelope-based address SEARCH checkpoint

- SUBJECT/FROM/TO/CC/BCC получили отдельный typed `Envelope` search key и
  сравниваются с decoded ENVELOPE projection, общей с FETCH ENVELOPE. Для
  адреса сопоставляются display name, mailbox, host и канонический
  `mailbox@host`; wire delimiters вроде `<` не создают ложное совпадение.
  Обычный HEADER поиск остаётся привязан к исходным header values.
- PASS: Windows Rust 1.97 strict Clippy и 213 тестов; Linux Docker Rust 1.97
  strict Clippy, release build и 248 тестов, включая Linux-only evaluator test.
  Независимый STARTTLS `tests/blackbox/imap_search_mime.py` проверил пять
  envelope criteria, отрицательный `<alice` match и отдельное положительное
  `HEADER FROM` совпадение. Контейнер `litterkeep-g14-envelope-search` удалён;
  данные этапа `./data/g14-search-mime` сохранены. Structural audit: 241 Rust
  файл, все не длиннее 300 строк, `mod.rs` отсутствует.
- Ограничения общего ENVELOPE address parser-а на группы и malformed syntax
  остаются; `KEYWORD`/`UNKEYWORD` требуют отдельного durable custom-flags этапа.
  G14 остаётся RUNNING и IMAP4rev2 capability не объявляется.

### 2026-09-24: G14 NAMESPACE and UNSELECT checkpoint

- Добавлены typed-команды `NAMESPACE` и `UNSELECT`. Персональный namespace
  сообщает prefix `""` и delimiter `/`, а недоступные other-user/shared классы
  остаются `NIL`. `UNSELECT` возвращает сессию в authenticated state, очищает
  selected projection и не expunge-ит сообщения с `\\Deleted`.
- `CAPABILITY` теперь рекламирует `NAMESPACE` и `UNSELECT` вместе с прежним
  IMAP4rev1 профилем. Это расширение не рекламирует IMAP4rev2 и не меняет
  существующую TLS/authentication политику.
- PASS: Windows typed parser test/strict Clippy; Linux Docker release build,
  strict Clippy и 232 теста; независимый STARTTLS Python `imaplib` тест
  подтвердил advertised capabilities, формат `NAMESPACE`, UNSELECT -> повторный
  SELECT и сохранение помеченного `\\Deleted` сообщения. Тестовая папка:
  `./data/g14-imap-body-sections`.
- G14 остаётся RUNNING: IMAP4rev2 search/ESEARCH, untagged/response grammar и
  остальной RFC 9051 acceptance ещё не закрыты.

### 2026-09-24: G14 ENABLE negotiation checkpoint

- Добавлена типизированная команда `ENABLE`; capability атомы разбираются в
  enum, а неизвестные/неподдерживаемые возможности игнорируются по RFC. Ответ
  содержит пустой `ENABLED`, поскольку включаемых сервером расширений пока нет;
  `IMAP4rev2` и `UTF8=ACCEPT` не активируются и не рекламируются.
- PASS: Windows `cargo fmt --check`, strict Clippy и 201 тест; Linux Rust 1.97
  Docker test target прошёл strict Clippy и 233 теста. Независимый STARTTLS
  клиент проверил ENABLE, NAMESPACE и UNSELECT. Повторная сквозная SMTP -> IMAP
  проверка BODY подтвердила байты вложения SHA256
  `4c7872cd574aabe5cdc9a29678b88b178ef4aac98f051455ff87e207eeea9759`, а после
  restart отдельная IMAP-сессия подтвердила durable `\\Seen`. Данные находятся
  в bind mount `./data/g14-imap-body-sections`.
- G14 остаётся RUNNING: обязательные IMAP4rev2 команды, поисковая и response
  грамматики и полный клиентский профиль ещё не закрыты. G15-G18 не начаты.

### 2026-09-24: G14 IMAP atom and quoted-string distinction checkpoint

- IMAP lexer сохраняет различие между `atom` и `quoted string` в Enum токенов.
  Команды с атомарной grammar могут точно отклонять quoted string, тогда как
  текстовые аргументы сохраняют обработку обоих wire-форматов.
- PASS: Windows `cargo fmt --check`, strict Clippy и 202 теста, structural audit
  (нет `mod.rs`, Rust-файлы не превышают 300 строк); Docker Linux Rust 1.97
  прошёл strict Clippy и 234 теста. STARTTLS blackbox подтвердил BAD для
  `ENABLE "X-LITTERKEEP-UNKNOWN"`, затем успешные ENABLE/NAMESPACE/UNSELECT;
  SMTP -> IMAP вложение совпало по SHA256
  `4c7872cd574aabe5cdc9a29678b88b178ef4aac98f051455ff87e207eeea9759`.
  Временный контейнер удалён после тестов; данные сохранены в
  `./data/g14-imap-body-sections`.
- G14 остаётся RUNNING: полная RFC 9051 команда и response grammar ещё не
  реализована. G15-G18 не начаты.

### 2026-09-24: G14 SEARCH charset checkpoint

- SEARCH типизирует `CHARSET`; без параметра используется UTF-8, явно
  поддерживаются UTF-8 и US-ASCII. Неизвестный charset получает tagged NO с
  `BADCHARSET (US-ASCII UTF-8)`, а не BAD. Unicode-критерий при заявленном
  US-ASCII отвергается отдельным NO до сравнения результатов.
- PASS: Windows format/strict Clippy и 204 теста; Docker Linux Rust 1.97
  strict Clippy и 236 тестов. Независимый STARTTLS клиент APPEND-ил UTF-8 тело,
  нашёл его BODY search с UTF-8 и с неявным charset, проверил US-ASCII, NO для
  unsupported charset и NO для несовместимого US-ASCII criteria. Повторно
  прошли ENABLE/NAMESPACE/UNSELECT, точные байты вложения
  `4c7872cd574aabe5cdc9a29678b88b178ef4aac98f051455ff87e207eeea9759` и Seen
  после restart. Тестовые данные: `./data/g14-imap-body-sections`; созданный
  для сетевого теста контейнер удалён.
- Search остаётся PARTIAL: evaluator ещё не декодирует MIME transfer encodings
  и encoded-word заголовки перед сопоставлением; ESEARCH result options и
  полный mandatory search-key набор также не закрыты. G15-G18 не начаты.

### 2026-09-24: G14 Windows-1251 MIME search checkpoint

- MIME text decoder поддерживает явно названные Windows-1251/CP1251 aliases,
  преобразует кириллические и punctuation octets в Unicode и отвергает
  неопределённый октет `0x98`. Неизвестные charset по-прежнему пропускаются без
  raw-byte search. SEARCH CHARSET остаётся отдельным UTF-8/US-ASCII контрактом.
- Добавлены unit-тест MIME projection и независимая STARTTLS black-box проверка:
  письмо с Windows-1251 body находится Unicode-критерием `BODY "Привет"`.
- PASS: Windows `cargo fmt --check`, `cargo clippy --all-targets --locked --
  -D warnings` и `cargo test --all-targets --locked` (220 тестов); Docker image
  `litterkeep-server:g14-test` на Rust 1.97 прошёл release build, strict
  Clippy и 255 тестов. `tests/blackbox/imap_search_mime.py` после STARTTLS
  подтвердил Windows-1251 MIME body и остальные SEARCH кейсы: `PASS
  imap-search-mime`. Использовался только независимый Python IMAP-клиент,
  подключение из litterkeep не проверялось. Stage data: `./data/g14-charset`.
  Контейнер `litterkeep-g14-charset` остановлен и удалён; в `docker ps -a`
  остался только пользовательский `litterkeep-g12-phone`.
- G14 остаётся RUNNING: поддержка иных MIME charset, все RFC 9051 criteria и
  полный IMAP4rev2 command/response baseline не закрыты.

### 2026-09-24: G14 strict no-argument command grammar checkpoint

- CAPABILITY, LOGOUT, NOOP, IDLE и STARTTLS теперь отвергают любой лишний
  аргумент до dispatch. Reactor возвращает tagged `BAD invalid command syntax`,
  после чего соединение остаётся пригодным для следующей корректной команды.
- RFC 9051 разрешает пустой `resp-text`; добавление текста здесь сделано ради
  совместимости с независимым стандартным `imaplib`, который аварийно завершал
  разбор такого пустого `BAD`. Это interoperability requirement, не MUST RFC.
- PASS: Windows format/strict Clippy/221 тест; Docker Rust 1.97 release build,
  strict Clippy и 256 тестов. Независимый STARTTLS black-box `imaplib`
  проверил лишний аргумент до TLS, в authenticated и selected states, затем
  успешный NOOP в той же сессии (`PASS imap-command-grammar`). MIME SEARCH
  smoke также прошёл (`PASS imap-search-mime`). Litterkeep-подключение не
  проверялось. Данные: `./data/g14-command-grammar`; контейнер удалён, в Docker
  остался только пользовательский `litterkeep-g12-phone`.
- G14 остаётся RUNNING: данный parser checkpoint не закрывает весь mandatory
  IMAP4rev2 grammar или command/response baseline.

### 2026-09-24: G14 basic LIST delimiter discovery checkpoint

- Базовый `LIST "" ""` теперь типизирован как root discovery и возвращает
  `* LIST (\\Noselect) "/" ""`, после чего tagged OK. Extended LIST с пустым
  pattern остаётся обычным пустым совпадением, а не ошибочно выдаёт root.
- PASS: Windows `cargo fmt --check`, strict Clippy и 223 теста; Docker Rust
  1.97 release build, strict Clippy и 258 тестов. Независимый STARTTLS Python
  IMAP-клиент сравнил точный delimiter/root LIST item: `PASS imap-list-root`.
  Данные: `./data/g14-list-root`; контейнер удалён, пользовательский
  `litterkeep-g12-phone` сохранён.
- RFC 9051 LIST остаётся PARTIAL: обязательные SUBSCRIBED selection и другие
  LIST-EXTENDED варианты ещё не реализованы; подключение через litterkeep не
  проверялось, IMAP4rev2 не рекламируется.

### 2026-09-24: G14 ESEARCH result checkpoint

- SEARCH RETURN принимает только типизированные ALL/COUNT/MIN/MAX; пустой
  RETURN трактуется как ALL. Ответ ESEARCH содержит TAG correlator и UID marker
  для UID SEARCH, ALL с точным сжатием полных последовательностей, COUNT,
  MIN/MAX; при пустом результате сохраняется обязательная непустая response
  data. Неизвестный/неподдержанный RETURN option отвергается вместо молчаливого
  успеха. Без RETURN сохраняется legacy SEARCH профиля IMAP4rev1.
- PASS: Windows `cargo test --all-targets --locked` (206 tests), strict Clippy,
  format и structural audit. Docker Rust 1.97 test target: strict Clippy и 238
  tests. Независимый STARTTLS blackbox создал отдельный mailbox, проверил
  correlator, UID marker, ALL/COUNT/MIN/MAX, пустой результат и сохранение
  legacy SEARCH; вывод `PASS imap-esearch`. Временный серверный контейнер
  использует только `./data/g14-esearch` и после тестов удаляется.
- Search остаётся PARTIAL: SAVE и `$`, расширения с параметрами, полный набор
  criteria, MIME transfer decoding и encoded-word decoding не реализованы.
  IMAP4rev2 не рекламируется; G14 остаётся RUNNING.

| Goal | Depends on | Acceptance criterion | Status |
|---|---|---|---|
| G00 | none | build, help, lock, dependency report, saved goal | PASS |
| G01 | G00 | lifecycle/lease/wake tests and Linux poll integration | PASS |
| G02 | G01 | durable store, journal, blob, recovery | PASS |
| G03 | G02 | TLS, AUTH, bounded admission | PASS |
| G04 | G03 | durable SMTP submission and local delivery | PASS |
| G05 | G04 | MIME + IMAP, independently checked attachment | PASS |
| G06 | G05 | IMAP folders, flags, UID, IDLE | PASS |
| G07 | G02 | POP3 backed by the shared store | PASS |
| G08 | G02 | Sieve and ManageSieve delivery effect | PASS |
| G09 | G04 | outbound SMTP, pool, retry/DSN | PASS |
| G10 | G06,G07,G08,G09 | failure matrix, replay, resource plateaus | PASS |
| G11 | G10 | offline check/backup and repeatable seed | PASS |
| G12 | G11 | litterkeep and final acceptance report | PASS |

## Checkpoints

### 2026-09-20: G12 final clean acceptance and report

- На одном чистом container-local `/data` выполнены repeatable init, полный seed,
  независимая manifest-проверка, process restart, повтор seed/manifest, offline
  check и восстановимая backup-копия. Финальное состояние после реальной отправки
  litterkeep: 5 mailboxes, 37 links, 36 referenced blobs, 0 orphan blobs и
  0 pending deliveries; финальная backup содержит 63 файла и 14,381,601 bytes.
- Независимый STARTTLS IMAP-сценарий с полным логином Bob нашёл ровно одно письмо
  с темой `G12-Litterkeep-UI`, которое отправил Android-клиент. Это подтверждает
  server commit отдельно от UI status отправителя.
- Итоговая человеческая матрица находится в `docs/acceptance.md`, машинная в
  `docs/acceptance.tsv`. Из 46 T/R критериев 44 имеют PASS, T23 имеет точный
  NOT RUN, T25 имеет BLOCKED с фактической причиной. Server-protocol,
  client-integration и manual-device evidence разделены.
- Добавлены содержательные документы runtime lifecycle, storage format, protocol
  coverage, client setup и security. G12 PASS означает завершение требуемого
  отчёта и доступной приёмки, а не ложное утверждение о third-party MTA или полном
  attachment-сценарии litterkeep.

### 2026-09-20: G12 real litterkeep connection and full-address login checkpoint

- Локальный исходный код litterkeep проверен без изменения его dirty worktree. Физический
  `TECNO CH6i` был доступен через ADB, установленный package
  `ru.thpt.letterkeep` использован без очистки существующих данных и cache.
- Первый реальный setup доказал TLS policy: неизвестный CA был отклонён, затем
  выбранный пользователем `litterkeep-g12-ca.pem` принят как account trust anchor.
  После этого обнаружена фактическая несовместимость: litterkeep аутентифицируется
  полным адресом `alice@litterkeep.test`, а сервер принимал только короткое имя.
- Добавлена единая typed normalization boundary. Короткий login сохраняется, полный
  адрес разрешается только через тот же enum route-профиль локальных доменов;
  внешний домен отклоняется до credential path. IMAP, SMTP, POP3 и ManageSieve
  получают одно canonical имя владельца.
- После пересборки litterkeep успешно проверил IMAP и SMTP STARTTLS, показал
  «Почта подключена», синхронизировал каталог папок и отправил письмо Alice -> Bob.
  UI подтвердил приём сервером и принятого получателя. Это реальная client-integration
  проверка, а не результат Python-клиента.
- Полный T25 не пройден: текущий compose screen не показывает control выбора
  вложения; повторный setup Bob завершился generic TLS connection error до выбора
  trust anchor. Получение и скачивание вложения именно litterkeep не объявляются
  проверенными. Сырые факты: `data/g12-clean/litterkeep-device-measurements.txt`.
- PASS gates изменения: Windows 190 тестов и strict Clippy; Docker Rust 1.97
  strict Clippy и 220 Linux тестов, images `litterkeep-server:g12-login-test` и
  `litterkeep-server:g12-login`.

### 2026-09-20: G12 repeatable secure init checkpoint

- Команда bootstrap приведена к единственному typed интерфейсу
  `init --data-dir <directory>`. Она создаёт ровно четыре acceptance-аккаунта:
  `alice`, `bob`, `qa`, `pop`, используя CSPRNG установленного Rust/TLS стека.
- Пароли не передаются в argv и не печатаются. Локальный файл
  `test-accounts.tsv` создаётся до PHC-записей, синхронизируется и получает
  права `0600` на Linux. Повторный init валидирует typed набор владельцев и
  существующие PHC, не генерирует новые пароли и не перезаписывает hashes.
- Unit-тест доказал идентичность secret-файла и всех PHC после повтора, а также
  аутентификацию каждого сохранённого пароля. Windows gate: 189 тестов и strict
  Clippy. Docker Rust 1.97 gate: 219 тестов и strict Linux Clippy; release image
  `litterkeep-server:g12-init` успешно собран.
- Linux CLI acceptance на container-local `/data`: первый запуск сообщил
  `created=4 existing=0`, второй `created=0 existing=4`; SHA-256 secret-файла и
  четырёх PHC совпал до байта, mode secret-файла равен `600`. Сырые измерения:
  `data/g12-init/measurements.txt`.
- G12 остаётся RUNNING до чистого полного прогона продукта, фактической проверки
  доступной интеграции litterkeep и итоговой матрицы acceptance без завышения
  статуса непроверенных сценариев.

### 2026-09-20: G11 multi-recipient and bounded maintenance completion

- Fixture `seed-009-bcc` теперь выполняет одну реальную SMTP transaction с двумя
  RCPT, Bob и QA, и одним DATA. Seed проверяет наличие письма отдельными IMAP
  TLS-сессиями обоих владельцев и считает частичное состояние ошибкой, а не
  создаёт слепой дубль.
- Чистый Linux прогон снова дал `created=35 existing=0`, повтор
  `created=0 existing=35`; независимый manifest verifier подтвердил Bob и QA,
  все 35 fixture IDs и восемь attachment payloads. Сырые данные:
  `data/g11-multi-recipient.txt`.
- Явным тестом доказан предел Sieve diagnostic journal в 1 MiB с отказом
  `StorageFull`. Вместе с ранее проверенными frame payload bounds, blob quota,
  bounded scheduler handoff и offline check/backup это закрывает maintenance
  limits без небезопасного удаления журналов.
- Финальный gate G11: Windows 187 тестов и strict Clippy; Docker Rust 1.97
  strict Linux Clippy и 217 тестов в `litterkeep-server:g11-final-test`.
- PASS G11. Следующая активная подцель G12: повторяемый init, чистый запуск,
  интеграция litterkeep при фактической доступности и итоговый acceptance report.

### 2026-09-20: G11 full 35-message seed and independent manifest checkpoint

- Seed расширен до 35 сообщений: русский/английский текст, emoji, ответы,
  message/rfc822 forwarding, HTML/plain alternative, Bcc fixture, Sent, Drafts,
  Archive, флаги и семь attachment-сценариев с восемью файлами.
- Вложения включают TXT, валидный минимальный PNG, binary, пустой файл,
  Unicode filename, два одинаковых имени и точный 10 MiB payload. MIME generator
  разделён по предметным файлам и остаётся bounded полным лимитом сообщения.
- На чистом Linux Store первый запуск дал `created=35 existing=0`, второй
  `created=0 existing=35`. После полного process restart результат снова
  `created=0 existing=35`.
- Независимый Python `imaplib`/`email`/`hashlib` verifier скачал все сообщения и
  подтвердил `fixtures=35 attachments=8` по TSV manifest. Отдельное ручное
  письмо сохранилось после повторного seed и restart в единственном экземпляре.
- Offline checker после наполнения: `message_links=35`, `referenced_blobs=35`,
  `orphan_blobs=0`. Сырые результаты находятся в
  `data/g11-full-seed-acceptance.txt` и `data/g11-full-seed-measurements.txt`.
- PASS gate checkpoint-а: Windows 186 тестов и strict Clippy; Docker Rust 1.97
  strict Linux Clippy и 216 тестов в `litterkeep-server:g11-full-seed-test`.
- G11 остаётся RUNNING до multi-recipient fixture и явной итоговой проверки
  существующих bounded journal/diagnostic contracts.

### 2026-09-20: G11 first five network seed fixtures checkpoint

- Добавлена команда `seed`, которая читает пароли Alice и Bob из файлов, открывает
  проверенные implicit-TLS SMTP/IMAP соединения и не пишет Store напрямую.
- Входящие fixtures доставляются SMTP submission после SASL PLAIN, исторические
  Sent/Drafts создаются IMAP APPEND. Перед созданием и после commit выполняется
  IMAP SEARCH по закрытому `X-Litterkeep-Fixture` в папке настоящего владельца.
- Первый чистый Linux запуск сообщил `created=5 existing=0`; немедленный повтор
  на том же Store сообщил `created=0 existing=5`. Набор содержит English,
  русский UTF-8, multipart/alternative, Sent и Draft с binary attachment.
- Начальный manifest находится в `tests/fixtures/seed-manifest.tsv`, включая
  MIME path, размер и независимо рассчитанный SHA-256 вложения. Сырые результаты:
  `data/g11-seed/measurements.txt`; runtime использовал container-local `/data`.
- PASS gate checkpoint-а: Windows 186 тестов и strict Clippy; Docker Rust 1.97
  strict Linux Clippy и 216 тестов в image `litterkeep-server:g11-seed-test`.
- G11 остаётся RUNNING: набор требуется расширить до 30–50, добавить остальные
  типы fixtures, независимую сверку manifest, ручное письмо и restart-повтор.

### 2026-09-20: G11 consistent offline backup checkpoint

- Добавлена команда `backup --data-dir <source> --output <new-directory>`.
  Она удерживает exclusive Store lock на всём протяжении копирования, заранее
  проверяет ссылки, не копирует `writer.lock`/`runtime.control`, запрещает
  symlink и назначение внутри source, синхронизирует файлы и каталоги на Linux.
- Destination обязан отсутствовать. Частично созданный самой командой каталог
  удаляется при ошибке копирования. Готовая копия автоматически открывается и
  проходит тот же integrity checker.
- Тест восстановления доказал сохранение исходного UID и точных байтов письма.
  Linux CLI создал и проверил `/backup`, а параллельная попытка при работающем
  Store owner-е была отклонена. Сырые результаты: `data/g11-backup/measurements.txt`;
  source и backup находились на container-local filesystem.
- PASS gate checkpoint-а: Windows 185 тестов и strict Clippy; Docker Rust 1.97
  strict Linux Clippy и 215 тестов в image `litterkeep-server:g11-backup-test`.
- G11 остаётся RUNNING до bounded maintenance limits и полного повторяемого seed.

---

[GOAL.md](../../GOAL.md) · [Навигация по документации](../README.md)
