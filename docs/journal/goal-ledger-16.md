# Goal ledger, часть 16 из 27

Фрагмент хронологического журнала [GOAL.md](../../GOAL.md): записи 418-442
в исходном порядке файла. Записи отражают состояние на дату записи.

### 2026-09-25: G15 RFC 1870 SIZE checkpoint

- SMTP-командная грамматика теперь сохраняет `MAIL FROM SIZE=n`, проверяет
  формат RFC 1870 и отвергает неподдерживаемые ESMTP параметры с точным кодом.
  Объявленный предел и фактический лимит DATA используют одно значение.
- PASS: Windows Rust 1.97.1: 247 тестов и строгий Clippy. Linux Docker Rust
  1.97: release-сборка, строгий Clippy, 287 тестов. Независимый STARTTLS
  black-box проверил SIZE advertisement, ранний 552, malformed/duplicate
  параметры (501), unsupported MAIL/RCPT параметры (555) и восстановление
  сессии после отказа.
- Данные этапа: `./data/g15-smtp-size`. G15 остаётся RUNNING: покрыта только
  эта часть SMTP, полный RFC 5321/6409/8314 и SMTPUTF8 ещё не проверены.
  Временный контейнер удалён; `litterkeep-g12-phone` сохранён.

### 2026-09-25: G15 SMTP DATA oversize synchronization checkpoint

- При превышении лимита во время DATA сервер теперь ограничивает память,
  прекращая накопление тела, но остаётся в DATA до `.` и только затем отвечает
  `552`. Это сохраняет SMTP командную синхронизацию и не публикует частичное
  сообщение. Общий буферный предел для остальных протоколов не ослаблен.
- PASS: Windows Rust 1.97.1: 247 тестов. Linux Docker Rust 1.97: release,
  строгий Clippy, 287 тестов. Независимый TLS black-box прислал 25 MiB + 1
  байт без `SIZE`, получил 552 после завершающей точки и 250 на следующий
  NOOP. Временный контейнер удалён, `litterkeep-g12-phone` сохранён.
- Данные: `./data/g15-smtp-size`. G15 остаётся RUNNING: RFC 5321, SMTPUTF8,
  submission-расширения и остальные протоколы ещё требуют инвентаризации.

### 2026-09-25: G14 FETCH BODY item and FULL macro checkpoint

- Добавлен отдельный typed BODY structure item. FULL теперь раскрывается
  строго в FLAGS, INTERNALDATE, RFC822.SIZE, ENVELOPE и BODY; BODYSTRUCTURE
  остаётся доступным как отдельный item. До исправления FULL ошибочно выдавал
  BODYSTRUCTURE.
- PASS: Windows Rust 1.97.1, 247 тестов и строгий Clippy; Linux Docker Rust
  1.97, 287 тестов и строгий Clippy; runtime image и независимый SMTP/IMAP
  STARTTLS attachment black-box прошли. Клиент проверил BODY, BODYSTRUCTURE,
  каждый макрос и совпадение decoded байтов вложения.
- Данные этапа: ./data/g14-fetch-body-item. Временный контейнер удалён,
  litterkeep-g12-phone сохранён. Проверка приложения Litterkeep не выполнялась;
  G14 остаётся RUNNING.

### 2026-09-25: G14 RFC 9051 BINARY checkpoint

- FETCH parser и typed модель принимают BINARY, BINARY.PEEK и BINARY.SIZE.
  Собственный MIME path resolver выбирает leaf part, декодирует transfer
  encoding и применяет partial к decoded octets; текстовые части выдаются с
  CRLF canonicalization, NUL сериализуется literal8, UNKNOWN-CTE сохраняет
  стандартизованный response code. BINARY без PEEK фиксирует Seen, PEEK и SIZE
  его не меняют.
- PASS: Windows Rust 1.97.1, 246 тестов, строгий Clippy; Linux Docker Rust 1.97,
  286 тестов и строгий Clippy; runtime image собран. Независимый STARTTLS
  black-box доставил MIME вложение через SMTP, проверил BINARY.SIZE, каждый
  decoded байт, literal8 с NUL, partial, Seen/PEEK и tagged UNKNOWN-CTE.
  Подключение приложения Litterkeep не проверялось.
- Данные этапа: ./data/g14-binary-fetch. Временный контейнер удалён,
  litterkeep-g12-phone сохранён. G14 остаётся RUNNING: полный IMAP4rev2
  baseline и остальные RFC 9051 команды/расширения ещё не закрыты.

The actually available Goal interface was inspected. It supports creating and
updating one active root goal (`create_goal`, `get_goal`, `update_goal`), but
has no subgoal/dependency operation. The G00-G12 rows below are therefore the
authoritative local subgoal ledger, rather than invented Goal API calls.

## Protocol-completeness extension

Root Goal ID: `01a0ba65-3922-7d21-ac75-0963ef79819a`
Objective: довести стандартизованные профили SMTP, IMAP, POP3, MIME, Sieve и
ManageSieve до заявленного набора современных форм, подтверждая каждую
возможность сетевыми и отрицательными тестами. «Полный» означает перечисленные
в матрицах RFC-команды и расширения, а не неограниченное обещание реализовать
любую спецификацию почты.

| Goal | Depends on | Acceptance criterion | Status |
|---|---|---|---|
| G13 | G12 | IMAP FETCH data-item list, ALL/FAST/FULL, UID response semantics, literal wire and attachment-byte acceptance | PASS |
| G14 | G13 | IMAP4rev2 RFC 9051 baseline plus tested IMAP4rev1 client compatibility, including RFC 9394 PARTIAL SEARCH/FETCH | RUNNING |
| G15 | G12 | SMTP RFC 5321/6409/8314 baseline, including SMTPUTF8 RFC 6531 | NOT RUN |
| G16 | G12 | POP3 RFC 1939 extensions RFC 2449/5034/6856 and secure TLS profile | RUNNING |
| G17 | G12 | MIME RFC 5322/2045-2049 updates and Sieve RFC 5228/ManageSieve RFC 5804 profile | RUNNING |
| G18 | G14,G15,G16,G17 | Cross-protocol Linux acceptance, truthful capabilities and final coverage matrix | NOT RUN |

### 2026-09-25: G14 RFC 5322 address comments checkpoint

- Address projection removes nested RFC 5322 comments and honors quoted-pairs
  outside quoted strings before ENVELOPE serialization and address SEARCH.
  Parentheses inside quoted display names remain literal data. Invalid unclosed
  comments fail instead of leaking partial address data. This closes only the
  comments portion of RFC 5322 §3.2.2, not the obsolete-address grammar.
- PASS: Windows Rust 1.97.1, 290 tests and strict Clippy; Linux Docker Rust
  1.97, strict Clippy and 330 tests. Updated independent STARTTLS IMAP acceptance
  verified nested and escaped comments in From/To, ENVELOPE values without
  comment text, group markers, and shared SEARCH projection. Stage
  `./data/g14-envelope-comments-final2`; temporary container removed,
  `litterkeep-g12-phone` preserved. Litterkeep app integration was not tested.
- G14 remains RUNNING.

### 2026-09-25: G14 quoted addr-spec separator checkpoint

- Address parsing now selects the RFC 5322 addr-spec `@` separator outside
  quoted local-parts and domain literals. A quoted local-part containing `@`
  is retained as one ENVELOPE mailbox component; malformed multiple external
  separators are rejected. SEARCH uses the resulting shared projection.
- PASS: Windows Rust 1.97.1, 292 tests, strict Clippy and fmt check; Linux
  Docker Rust 1.97, strict Clippy and 332 tests. Independent Linux STARTTLS
  IMAP acceptance verified exact ENVELOPE mailbox/hostname components and
  address SEARCH for `"a@b"@example.test`. Litterkeep app integration was not
  tested. Data: `./data/g14-quoted-localpart-final`.
- Temporary container `litterkeep-g14-quoted-localpart-debug` was removed;
  persistent `litterkeep-g12-phone` was preserved. G14 remains RUNNING.

### 2026-09-25: G14 trailing group CFWS checkpoint

- RFC 5322 group terminator `;` may be followed by CFWS. The address scanner
  now accepts a trailing comment there and omits it from ENVELOPE, while
  rejecting actual content after the terminator. The independent STARTTLS
  fixture verifies the comment does not leak in the group/mailbox projection.
- PASS: Windows Rust 1.97.1, 294 tests, strict Clippy and fmt; Linux Docker
  Rust 1.97, strict Clippy and 334 tests; independent Linux IMAP acceptance.
  Data remains under `./data/g14-quoted-localpart-final`; the temporary
  container was removed and `litterkeep-g12-phone` was preserved. The app was
  not tested. G14 remains RUNNING.

### 2026-09-25: G14 obsolete source-route checkpoint

- RFC 5322 obsolete route-list inside angle-addr is validated as nonempty and
  ignored during interpretation; only the destination addr-spec contributes
  to IMAP ENVELOPE and address SEARCH. Malformed route and empty destination
  are rejected. This is the source-route subset only, not full obsolete
  addressing support.
- PASS: Windows Rust 1.97.1, 297 tests, strict Clippy and fmt; Linux Docker
  Rust 1.97 strict Clippy and 337 tests; independent Linux STARTTLS IMAP
  acceptance verifies destination projection and absence of route domains.
  Data: `./data/g14-quoted-localpart-final`. Temporary container removed,
  `litterkeep-g12-phone` preserved. Litterkeep app integration not tested.
- G14 remains RUNNING.

### 2026-09-25: G14 obsolete dotted CFWS checkpoint

- RFC 5322 obsolete local-part/domain may contain CFWS around period-separated
  words. The ENVELOPE parser now removes only that separator-adjacent CFWS;
  whitespace and punctuation inside quoted local-parts and domain-literals
  remain unchanged. Both normalized ENVELOPE fields and address SEARCH are
  tested, including comments on each side of a dot.
- PASS: Windows Rust 1.97.1, 300 tests, strict Clippy and fmt; Linux Docker
  Rust 1.97, strict Clippy and 340 tests; independent STARTTLS IMAP acceptance
  verified the parsed mailbox/hostname and SEARCH. Data:
  `./data/g14-quoted-localpart-final`. Temporary container removed,
  `litterkeep-g12-phone` preserved. Litterkeep app integration not tested.
- G14 remains RUNNING.

### 2026-09-25: G14 quoted display-name pair checkpoint

- RFC 5322 quoted-string display-names now remove the quoting backslash from
  quoted-pairs before ENVELOPE serialization and shared address SEARCH.
  Independent STARTTLS IMAP acceptance checks the exact ENVELOPE octets for
  an escaped DQUOTE in From. Existing quoted local-part handling is unchanged.
- PASS: Windows Rust 1.97.1, 301 tests, strict Clippy and fmt; Linux Docker
  Rust 1.97, strict Clippy and 341 tests; independent IMAP acceptance PASS.
  Data: `./data/g14-quoted-localpart-final`. Temporary container removed,
  `litterkeep-g12-phone` preserved. Litterkeep app integration not tested.
- G14 remains RUNNING.

### 2026-09-25: G14 obsolete null address-list members checkpoint

- RFC 5322 obsolete leading, repeated, and trailing null members in address
  lists are ignored without fabricating addresses or reordering mailboxes.
  The independent STARTTLS fixture exercises those forms through FETCH
  ENVELOPE alongside the group, comment, quoted-pair, and route cases.
- PASS: Windows Rust 1.97.1, 302 tests, strict Clippy and fmt; Linux Docker
  Rust 1.97, strict Clippy and 342 tests; independent IMAP acceptance PASS.
  Data: `./data/g14-quoted-localpart-final`. Temporary container removed,
  `litterkeep-g12-phone` preserved. Litterkeep app integration not tested.
- G14 remains RUNNING.

### 2026-09-25: G14 RFC 5322 address groups checkpoint

- ENVELOPE address parsing now preserves typed mailbox, group-start, and
  group-end entries. FETCH ENVELOPE emits RFC 9051 group markers and an empty
  group remains represented. SEARCH address keys use the same decoded
  projection, including the group phrase and member mailbox components.
- Unit tests cover multiple members, empty groups, and unbalanced boundaries.
  Independent STARTTLS black-box verified FETCH ENVELOPE plus TO/CC/BCC search
  over a three-member group, an empty Cc group, and a Bcc member. Это не тест
  подключения из приложения Litterkeep.
- PASS: Windows Rust 1.97.1 strict Clippy и 237 tests; Linux Docker Rust 1.97
  strict Clippy и 272 tests; runtime image build и сетевой black-box PASS.
  Данные: `./data/g14-envelope-groups`.
- Obsolete address forms and remaining RFC 5322 grammar mismatches are still
  limitations. Контейнер этапа удалён, `litterkeep-g12-phone` сохранён. G14
  остаётся RUNNING.

### 2026-09-25: G14 базовый SEARCH key inventory checkpoint

- Сверка parser-а с базовым перечнем ключей RFC 9051 подтвердила, что все
  стандартные ключи уже представлены в typed модели и evaluator-е. Добавлен
  единый исчерпывающий parser-тест, который отдельно проверяет принятие каждого
  ключа, включая sequence-set, UID и обе формы keyword.
- В матрицах устранено устаревшее заявление, что полный базовый набор ключей
  отсутствует. SEARCH остаётся PARTIAL по другим причинам: ограниченный charset,
  не поддержанные SEARCH string literals и не базовые расширения. RFC 5322
  address groups больше не перечисляются как незакрытый пробел; на дату этого
  checkpoint comments и obsolete forms оставались ограничениями parser-а.
- PASS: Windows Rust 1.97.1 strict Clippy и 238 tests; Linux Docker Rust 1.97
  release build, strict Clippy и 273 tests. Сетевой MIME/SEARCH и UID SEARCH
  acceptance остаются отдельными ранее проверенными сценариями; приложение
  Litterkeep этим этапом не проверялось.
- Данные этапа: `./data/g14-search-key-inventory`. Цель G14 остаётся RUNNING.

### 2026-09-25: G14 SEARCH synchronizing literals checkpoint

- IMAP session reactor принимает bounded synchronizing literals в SEARCH и
  UID SEARCH без blocking wait и передаёт восстановленную quoted UTF-8 команду
  существующему typed parser-у. Лимит одного literal: 64 KiB; octet count
  проверяется до чтения, несколько literals в команде обрабатываются последовательно.
- Rust tests проверяют фрагментацию на каждой границе, экранирование кавычек и
  обратной косой черты, пустой literal, неверный UTF-8 и превышение бюджета.
  Независимый STARTTLS black-box проверил BODY, UID SEARCH, два literals в
  HEADER, Unicode UTF-8 и пустую строку. Это не подключение приложения Litterkeep.
- PASS: Rust 1.97 Windows strict Clippy и 238 tests; Linux Docker release build,
  strict Clippy и 278 tests; runtime black-box PASS. Данные сохранены в
  `./data/g14-search-literal`; временный контейнер удалён, `litterkeep-g12-phone`
  сохранён.
- G14 SEARCH остаётся PARTIAL: LITERAL+ не объявляется, MIME charset и прочие
  IMAP4rev2 пробелы не закрыты. Цель остаётся RUNNING.

### 2026-09-25: G14 SEARCHRES UID EXPUNGE checkpoint

- `UID EXPUNGE $` принимает типизированный saved-result set, снимок результата
  фиксируется при постановке операции в очередь, а удаляются только сообщения
  одновременно с `\\Deleted` и сохранённым UID.
- Независимый STARTTLS black-box проверил два удалённых флага: сохранённый UID
  удалён, несохранённый остался; пустой saved result не изменил mailbox.
- Проверки: Rust 1.97.1, 232 Windows unit tests, строгий Clippy, Linux Docker
  Rust 1.97, 267 tests и Clippy, затем runtime black-box PASS. Это не тест
  подключения из приложения Litterkeep. Данные этапа: `./data/g14-searchres-expunge`.
- SEARCHRES capability остаётся скрытой: `$` в COPY/UID COPY и корректный
  порядок конвейерных зависимостей SEARCH SAVE пока не реализованы.
- Временный контейнер этапа удалён после проверки; сохранённый
  `litterkeep-g12-phone` не затрагивался. G14 остаётся RUNNING.

### 2026-09-25: G14 SEARCHRES COPY checkpoint

- `COPY $` и `UID COPY $` разбираются как `MessageSet::Saved`. Очередь
  фиксирует сохранённый UID set при поступлении команды; единый source snapshot
  сопоставляет его UID независимо от sequence/UID addressing, затем выполняется
  существующий durable COPY/COPYUID путь.
- Независимый STARTTLS сценарий создал отдельные назначения и проверил, что
  каждый вариант скопировал ровно одно выбранное письмо. Это не проверка
  подключения из приложения Litterkeep.
- PASS: Windows Rust 1.97.1 strict Clippy и 233 tests; Linux Docker Rust 1.97
  release build, strict Clippy и 268 tests; независимый сетевой black-box.
  Данные: `./data/g14-searchres-copy`.
- Остаточный пробел SEARCHRES: исполнение pipelined SAVE-зависимостей до
  tagged completion. Capability SEARCHRES по-прежнему не рекламируется.
- Временный контейнер `litterkeep-g14-searchres-copy` удалён;
  `litterkeep-g12-phone` сохранён. G14 остаётся RUNNING.

### 2026-09-25: G14 SEARCHRES pipelining and capability checkpoint

- Текущий reactor удерживает последующие строки одной IMAP session до
  завершения ожидающего store operation, затем повторно разбирает буфер после
  tagged response. Это уже обеспечивает требуемый порядок; сетевой тест теперь
  отправляет SEARCH RETURN (SAVE) и COPY `$` подряд без чтения ответа и проверяет
  копирование ровно одного найденного письма.
- Поскольку SEARCH SAVE, ESEARCH result options, `$` consumers, empty-set
  поведение и ordering проверены, защищённый и plaintext CAPABILITY теперь
  объявляет `ESEARCH SEARCHRES`. Linux runtime acceptance проверяет capability.
- PASS после изменения: Windows Rust 1.97.1 strict Clippy и 233 tests; Linux
  Docker Rust 1.97 strict Clippy и 268 tests; независимый STARTTLS black-box,
  включая pipelining. Данные: `./data/g14-searchres-pipeline`.
- Заявление ограничено SEARCHRES, не означает завершение IMAP4rev1/rev2:
  полный набор SEARCH keys, MIME charset и другие RFC пробелы остаются в матрице.
- Этапный контейнер удалён; `litterkeep-g12-phone` оставлен. G14 остаётся
  RUNNING.

### 2026-09-25: G14 SEARCHRES STORE checkpoint

- `STORE $` и `UID STORE $` теперь используют тот же typed saved-result,
  сохранённый при постановке чтения. Поскольку session result хранит UID,
  sequence STORE преобразует его через текущий snapshot; UID STORE напрямую
  выбирает те же UID. Durable flags mutation остаётся одной batch-операцией.
- Независимый STARTTLS black-box сохранил SEARCH и UID SEARCH results,
  выполнил оба STORE варианта, проверил флаги только на выбранных письмах и
  подтвердил корректный tagged OK для пустого `$`. Это не клиент Litterkeep.
- PASS: Windows Rust 1.97.1 format, strict Clippy и 232 tests; Linux Docker
  Rust 1.97 release build, strict Clippy и 267 tests; независимый Python
  STARTTLS acceptance.
- Изолированные данные сохранены в `./data/g14-searchres-store`; созданный
  black-box контейнер остановлен и удалён, `litterkeep-g12-phone` сохранён.
- SEARCHRES остаётся не рекламируемым: `$` в COPY/UID COPY/UID EXPUNGE и
  последовательное выполнение pipelined SAVE-зависимостей ещё не реализованы.

### 2026-09-24: G14 SEARCHRES FETCH checkpoint

- `FETCH $` и `UID FETCH $` принимают typed saved-result selection из RFC 5182.
  В сессии результат хранится по UID; обычный FETCH разрешает эти UID в текущие
  sequence numbers, поэтому выборка остаётся корректной после EXPUNGE. Снимок
  saved UID set фиксируется при постановке read-запроса и переносится через
  durable `\\Seen` follow-up для BODY/RFC822.
- Независимый STARTTLS black-box создал UID gap, сохранил отдельные SEARCH и
  UID SEARCH результаты, проверил FETCH mapping sequence 2 / UID 3, UID FETCH,
  `\\Seen` для BODY и пустой saved result без untagged FETCH. Это не проверка
  приложения Litterkeep.
- PASS: Windows Rust 1.97.1 format, strict Clippy и 231 test; Linux Docker
  Rust 1.97 release build, strict Clippy и 266 tests; Python STARTTLS black-box.
- Данные этапа сохранены в `./data/g14-searchres-fetch`; тестовый контейнер
  после проверки остановить и удалить, `litterkeep-g12-phone` оставить.
- Это не полная реализация SEARCHRES: `$` в STORE/COPY/UID EXPUNGE,
  pipelined ordering/dependency и capability advertisement остаются
  непроверенными. SEARCHRES не рекламируется, G14 остаётся RUNNING.

### 2026-09-24: G14 LIST reference-name checkpoint

- `LIST reference pattern` разрешает относительный шаблон в контексте папки:
  непустая reference получает `/` separator при необходимости, wildcard `*` и
  `%` применяется к полному каноническому имени. Ответ содержит полное имя.
  Пустой pattern выполняет delimiter/root discovery для заданного reference.
- Независимый STARTTLS-клиент проверил root discovery, `%` без перехода на
  следующий уровень, `*` с переходом на вложенный уровень и комбинацию
  reference с `RETURN (CHILDREN)`. Это не проверка пользовательского клиента.
- PASS: Windows Rust 1.97.1 format/strict Clippy/230 tests; Linux Docker
  Rust 1.97 release image, strict Clippy/265 tests и независимый Python
  STARTTLS black-box.
- Данные этапа сохранены в `./data/g14-list-reference`; black-box контейнер
  остановить и удалить после проверки, `litterkeep-g12-phone` не затрагивать.
- Граница реализации: сервер имеет только personal namespace с delimiter `/`;
  namespace breakout и multi-namespace naming не реализованы. Поэтому G14
  остаётся RUNNING, хотя относительный reference profile проверен.

### 2026-09-24: G14 LIST RETURN STATUS checkpoint

- Добавлен `LIST RETURN (STATUS (...))` для MESSAGES, UIDNEXT, UIDVALIDITY,
  UNSEEN, DELETED и SIZE. Один Store-owner snapshot строит точные счётчики из
  mailbox journal и текущих durable flags; тела сообщений не читаются, а SIZE
  вычисляется только по длинам blob-файлов, если поле запрошено.
- Для каждого реально существующего mailbox, совпавшего с pattern и selection,
  ответ STATUS отправляется сразу после LIST. Синтетические родители от
  RECURSIVEMATCH и отсутствующие подписанные mailbox получают LIST по правилам
  выбора, но не получают STATUS. Обычный LIST исключает отсутствующие имена;
  они выбираются только `SUBSCRIBED` selection. `RETURN (SUBSCRIBED)` лишь
  добавляет точный атрибут уже выбранным именам.
- Принимается пустой initial selection `LIST ()`. `RECENT` намеренно отвергается
  внутри rev2 `RETURN STATUS`, но остаётся доступным в совместимой STATUS
  команде rev1. Неизвестные status items отвергаются.
- Независимый STARTTLS-клиент проверил точные счётчики после APPEND с `\\Deleted`,
  STATUS непосредственно после LIST, отсутствие STATUS для несуществующей
  подписанной папки и пустой selection. Это не тест пользовательского клиента.
- Windows Rust 1.97.1: форматирование, strict Clippy, 228 тестов PASS. Linux
  Docker Rust 1.97: release build, strict Clippy, 263 теста PASS; финальный
  независимый STARTTLS black-box прошёл.
- Данные этапа сохранены в `./data/g14-list-status`; контейнер
  `litterkeep-g14-list-status` остановлен и удалён, `litterkeep-g12-phone`
  оставлен нетронутым.
- STATUS return теперь проверен; полный reference-name pattern, прочие
  LIST-EXTENDED элементы и завершение G14 остаются в работе.

### 2026-09-24: G14 LIST RETURN CHILDREN checkpoint

- Добавлены типизированные `RETURN (CHILDREN)` и `RETURN (SUBSCRIBED)` для
  базового LIST, включая комбинацию опций и устранение дубликатов. CHILDREN
  вычисляется по фактическому каталогу mailbox из одного snapshot, а не по
  подпискам: каждый ответ получает ровно `\\HasChildren` либо
  `\\HasNoChildren`. SUBSCRIBED return отображает durable состояние для всех
  совпавших имён; отсутствующие имена выбираются только initial selection
  `SUBSCRIBED`.
- Независимый STARTTLS-клиент проверяет mailbox с дочерней папкой, лист, имя
  подписки без mailbox и комбинированный CHILDREN+SUBSCRIBED. Это не проверка
  пользовательского litterkeep-клиента.
- Windows: Rust 1.97 `cargo fmt --check`, strict Clippy и 225 тестов PASS.
- Linux Docker release build Rust 1.97, strict Clippy и 261 тест PASS; runtime
  image собран, независимый Python STARTTLS black-box прошёл.
- Финально после отрицательного parser-теста: Windows Rust 1.97 format,
  strict Clippy и 226 тестов PASS. Данные сохранены в
  `./data/g14-list-children`; контейнер `litterkeep-g14-list-children`
  остановлен и удалён. `litterkeep-g12-phone` не затронут.
- LIST теперь покрывает CHILDREN и SUBSCRIBED return; полный reference-name
  pattern profile и прочие расширенные элементы остаются непроверенными.
  G14 остаётся RUNNING.

### 2026-09-24: G14 LIST RECURSIVEMATCH checkpoint

- Parser переводит selection options `SUBSCRIBED`, `SPECIAL-USE`,
  `RECURSIVEMATCH` и `REMOTE` в typed criteria. Дубликаты устраняются;
  `RECURSIVEMATCH` без другого selection option возвращает BAD. `REMOTE`
  принимается как no-op, поскольку сервер не имеет удалённых mailbox.
- Storage owner возвращает одним ответом snapshot каталога и подписок.
  Проекция extended LIST выдаёт подходящих потомков и родителей, только если
  родитель совпадает с LIST pattern, дедуплицирует имена и добавляет точный
  `CHILDINFO` для SUBSCRIBED/SPECIAL-USE. Родитель, которого нет в каталоге,
  получает `\\NonExistent`; `\\Subscribed` комбинируется с ним независимо.
- Независимый STARTTLS-клиент проверил подписанные существующие и отсутствующие
  папки, рекурсивный `%` с CHILDINFO для существующего и отсутствующего
  родителя, `*` без лишнего CHILDINFO, SPECIAL-USE selection и BAD для
  одиночного RECURSIVEMATCH: `PASS imap-list-subscribed`. Это не проверка
  пользовательского litterkeep-клиента.
- PASS: Windows Rust 1.97 форматирование, strict Clippy и 224 теста; Linux
  Docker release build Rust 1.97, strict Clippy и 259 тестов; Python TLS
  black-box. Собственный контейнер `litterkeep-g14-list-subscribed` удалён,
  `litterkeep-g12-phone` оставлен. Данные этапа: `./data/g14-list-subscribed`.
- LIST остаётся PARTIAL: STATUS return, полный reference-name profile и другие
  LIST-EXTENDED return options остаются следующими пробелами.
  G14 остаётся RUNNING.

### 2026-09-24: G14 LIST SUBSCRIBED checkpoint

- `LIST (SUBSCRIBED) "" pattern` теперь проходит как типизированная команда
  LIST, отдельно от legacy LSUB. Фильтрация идёт по durable subscription list,
  имена совпадают по каноническому wildcard pattern, включая папки, которых
  сейчас нет в каталоге. Повтор selection-опции принимается как одна опция.
  Ответ LIST включает `\\Subscribed`; отсутствующая папка также помечается
  `\\NonExistent`, как показывает пример RFC 9051. Стандарт требует точного
  набора подписанных имён, допускает отсутствующие папки и требует поддержку
  этого initial selection option.
- Независимый STARTTLS-клиент создал существующую папку, подписал её и
  отсутствующее имя, затем проверил оба точных атрибута в `LIST` response:
  `PASS imap-list-subscribed`. Это не подключение через пользовательский
  litterkeep-клиент.
- PASS: Windows Rust 1.97 `cargo fmt --check`, strict Clippy и 225 тестов;
  Linux Docker Rust 1.97 release build, strict Clippy и 260 тестов; независимая
  Python TLS-проверка. Свой контейнер `litterkeep-g14-list-subscribed`
  остановлен и удалён; пользовательский `litterkeep-g12-phone` оставлен.
  Stage data: `./data/g14-list-subscribed`.
- LIST остаётся PARTIAL: `RECURSIVEMATCH`, `CHILDREN` и LIST RETURN STATUS не
  покрыты; G14 остаётся RUNNING, полный IMAP4rev2 baseline не заявляется.

### 2026-09-24: G14 durable keyword flags and SEARCH checkpoint

- Реализованы пользовательские IMAP keywords как регистронезависимые typed
  atoms. APPEND записывает начальное состояние в journal v4; durable flags
  journal пишет полный mixed system/keyword batch в v2 frame с checksum и
  commit marker. Восстановление продолжает читать APPEND v1-v3 и flags v1,
  обрезает только неполный v2 tail и отвергает повреждённый завершённый frame.
- STORE FLAGS/+/− применяет оба класса флагов одной durable операцией;
  внутреннее выставление `\\Seen` меняет только системную часть. FETCH FLAGS,
  IDLE notifications, COPY/MOVE и повторное открытие сохраняют keywords.
  SELECT сообщает `\\*` в PERMANENTFLAGS. SEARCH KEYWORD/UNKEYWORD использует
  typed KeywordFlag, неизвестные `\\flag-extension` не принимаются.
- PASS: Windows `cargo fmt --check`, strict Clippy и 219 тестов; независимые
  тесты legacy flags v1 и recovery неполного v2 frame. Linux Docker Rust 1.97
  собрал release binary, strict Clippy и 254 теста прошли. IMAP black-box в
  Linux-контейнере проверил APPEND keyword, mixed STORE add/remove/replace,
  FETCH FLAGS, KEYWORD/UNKEYWORD; `verify-only` после перезапуска на актуальном
  образе подтвердил персистентность после смешанной замены flags. Stage data:
  `./data/g14-keywords-replacement`; все созданные для проверки контейнеры
  удалены, user-owned `litterkeep-g12-phone` сохранён.
- Контракт keyword atom сверён с RFC 9051. Ограничение остаётся честным:
  сервер всё ещё рекламирует IMAP4rev1, G14 не закрыт, полный SEARCH набор и
  полный RFC 9051 response grammar ещё не выполнены.

---

[GOAL.md](../../GOAL.md) · [Навигация по документации](../README.md)
