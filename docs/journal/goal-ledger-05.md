# Goal ledger, часть 5 из 27

Фрагмент хронологического журнала [GOAL.md](../../GOAL.md): записи 98-126
в исходном порядке файла. Записи отражают состояние на дату записи.

### 2026-09-28: G18 SASLprep Unicode 3.2 and verifier integration, scoped PASS T314

- Добавлен собственный RFC 4013 SASLprep профиль: B.1/C.1.2 mapping,
  Unicode 3.2 NFKC, полный RFC prohibited output, bidi и контексты
  StoredValue/Query для A.1 unassigned. `ScramSha1Verifier::derive` нормализует
  UTF-8 secret до PBKDF2. Runtime-зависимости не добавлялись.
- Генератор закрепляет хеши RFC/UCD источников и проверяет 14 таблиц RFC 3454
  на всём диапазоне кодовых точек против опубликованных диапазонов. Rust NFKC
  прошёл полный `NormalizationTest-3.2.0.txt`; RFC 4013 примеры и эквивалентные
  verifier credentials прошли.
- Windows Rust 1.97.1: fmt, strict Clippy `-D warnings`, all-targets:
  871 library + 1 CLI, 4 ignored. Linux Docker Rust 1.97.1: те же gates,
  980 library + 1 CLI, 4 ignored. Полный Unicode 3.2 NFKC corpus отдельно
  прошёл на обеих платформах. Одноразовый container удалён автоматически,
  временный image tag очищен, существующий Rust image сохранён.
- G18 остаётся ACTIVE: account persistence/migration, SCRAM state machine и
  независимое wire acceptance всё ещё отсутствуют; SCRAM не рекламируется.

### 2026-09-28: G18 SCRAM-SHA-1 verifier derivation, scoped PASS T313

- Связала crypto-примитивы в `ScramSha1Verifier`, получающий StoredKey и
  ServerKey из уже SASLprep-normalized password. Параметры ограничены до KDF:
  salt 1..64 octets, iterations 4096..200000.
- Сквозной crypto test воспроизводит опубликованные client proof и server
  signature из RFC 5802 §5.1; пустой salt и iteration вне диапазона отвергаются.
  Windows: 864 library + 1 CLI, 3 ignored, fmt и strict Clippy; Linux Docker:
  973 library + 1 CLI, 3 ignored, doc-tests и strict Clippy. Test image удалён.
- Account storage, SASLprep, миграция Argon2-only записей и протокольный
  SCRAM exchange ещё отсутствуют; mechanism не рекламируется. G18 ACTIVE.

### 2026-09-28: G18 SCRAM-SHA-1 primitive foundation, scoped PASS T312

- Реализованы собственные safe-Rust SHA-1, HMAC-SHA-1 и PBKDF2-HMAC-SHA-1
  без добавления зависимости. RFC known-answer tests покрывают SHA-1, короткий
  и длинный HMAC key, а PBKDF2 итерации 1/2/4096.
- Windows Rust 1.97.1: fmt, strict Clippy, 862 library + 1 CLI тест прошли,
  3 external corpus ignored. Linux Docker: release build, strict Clippy,
  971 library + 1 CLI, 3 ignored, doc-tests прошли. Временный test image удалён.
- Это не SCRAM authentication: долговечный verifier, миграция Argon2-only
  аккаунтов, SASL state machine и wire acceptance отсутствуют. Capability
  остаётся скрытой. G18 остаётся ACTIVE.

### 2026-09-28: G18 SMTP DATA bounded incomplete-line wire acceptance, scoped PASS T311

- Existing DATA receiver bounds an unterminated line fragment before CRLF and
  drains to dot terminator; independent STARTTLS client sent more than 26 MiB,
  observed 552, then successful NOOP in the same session.
- This is bounded-memory/synchronization evidence for SMTP DATA only, not
  general SMTP conformance or Litterkeep app interoperability. Acceptance is
  recorded as T311; the pre-existing user-owned probe was run but not edited.
- G18 remains ACTIVE; continue the cross-protocol RFC gap audit.

### 2026-09-28: G18 registered IANA MIME aliases, scoped PASS T308

- Added explicitly enumerated aliases from the IANA registry for already
  supported ISO-8859-1..8 and ISO-8859-13 profiles, plus Windows-1251/1252/1255/1256
  `cs` aliases and registered Windows-1252 `cp1252`. Unregistered `x-cp1252`
  remains rejected; no decoder families were added.
- Unit tests cover every new alias. IANA's full registry is much broader, so
  this stage claims only names mapped to existing decoders, not registry-wide
  charset support. Linux network matrix coverage remains the 41 canonical labels
  from T307; this alias-only stage has no additional wire acceptance claim.
- G18 remains ACTIVE; broader RFC/registry audit and other protocol gaps remain.

### 2026-09-28: G18 UTF-8 canonical MIME label, scoped PASS T309

- Correction to T309: IANA registers `csUTF8` as the `cs` alias for preferred
  label `UTF-8`; accept that explicit alias and keep unregistered `utf8` rejected.
  Windows and Linux acceptance has now verified `csUTF8` through SMTP MIME body
  delivery and IMAP SEARCH. This supersedes T309's unsupported no-network claim.
- Independent charset matrix now has 42 labels. Rust 1.97.1 Windows and Linux
  Docker gates pass; details and created-resource cleanup are recorded in T310.
- G18 remains ACTIVE; full protocol and charset conformance remain outstanding.

### 2026-09-28: G18 RFC 1556 bidi MIME charset aliases, scoped PASS T307

- Добавлены четыре отдельные typed charset profiles: ISO-8859-6-E/I и
  ISO-8859-8-E/I, их IANA aliases и byte mappings на существующие строгие
  ISO-8859-6/8 таблицы. Неизвестные mappings по-прежнему дают ошибку.
- Unit tests проверяют distinct enum values, арабский/ивритский text,
  сохранение LRM/RLM и отказ undefined octets. Windows Rust 1.97.1 strict
  Clippy и full suite: 856 library + 1 CLI, 3 ignored.
- Linux Docker 1.97 strict Clippy и full suite: 965 library + 1 CLI,
  3 ignored; doctests прошли. Независимый Python SMTP STARTTLS -> IMAP UTF-8
  SEARCH подтвердил все 41 charset labels, включая четыре новые bidi profiles.
- MIME search mapping подтверждён; explicit control presentation и implicit
  bidi layout не реализуются и не заявляются. Acceptance в
  `./data/acceptance-mime-bidi-20260928`; созданный контейнер и оба images
  удалены с проверкой отсутствия. G18 остаётся ACTIVE.

### 2026-09-28: G18 EUC-KR MIME decoder and IMAP SEARCH, scoped PASS T306

- Добавлен собственный strict WHATWG EUC-KR decoder: ASCII, typed WHATWG/IANA
  labels и O(1) mapping через закреплённую таблицу в `charset_euc_kr_table.bin`.
  Invalid, truncated и unmapped последовательности отклоняются.
- Таблица строится `tools/generate_euckr_table.py` из WHATWG `index-euc-kr.txt`
  с SHA-256 validation. Rust unit tests проверяют asset shape; отдельный тест
  сравнивает все 23 940 wire pointer slots с decoder output.
- Windows Rust 1.97.1 strict Clippy и all-target tests прошли: 854 library +
  1 CLI, 3 ignored. Linux Docker Rust 1.97 gate прошёл strict Clippy,
  963 library + 1 CLI, 3 ignored и doc-tests.
- Независимый Python 3.14 `euc_kr` codec и SMTP STARTTLS -> IMAP UTF-8 SEARCH
  acceptance прошли для 37 charset labels, в том числе EUC-KR `안녕하세요`, и
  отдельного RFC 2047 Subject. Это не проверка приложения Litterkeep.
- Индекс сохранён в `./data/g18-euckr-table-20260928`, acceptance данные в
  `./data/acceptance-mime-euckr-20260928`; контейнер и оба созданных image
  удалены, отсутствие проверено. G18 остаётся ACTIVE.

### 2026-09-28: G18 Shift_JIS MIME decoder and IMAP SEARCH, scoped PASS T305

- Добавлен строгий typed Shift_JIS decoder для WHATWG labels и IANA alias:
  однобайтовый ASCII/U+0080, half-width kana, JIS X 0208 и Windows EUDC
  private-use mapping. Malformed, truncated и unmapped пары отвергаются.
- Unit tests сравнили все 11 280 двухбайтовых pointers и все 256 одиночных
  octets. Windows Rust 1.97.1: профильные 5 тестов, strict Clippy и полный
  набор: 848 library + 1 CLI, 3 ignored.
- Linux Docker Rust 1.97: strict Clippy, 957 library + 1 CLI, 3 ignored и
  doc-tests. Независимая SMTP STARTTLS -> IMAP UTF-8 SEARCH matrix прошла для
  всех 36 charset labels, включая Python `shift_jis` японский текст, и
  отдельного RFC 2047 Subject сценария. Это не проверка приложения Litterkeep.
- Acceptance данные находятся в `./data/acceptance-mime-shiftjis-20260928`.
  Созданный контейнер и test/runtime images удалены, отсутствие проверено;
  G18 остаётся ACTIVE, EUC-KR не реализован.

### 2026-09-28: G18 ISO-2022-JP MIME state machine and IMAP SEARCH, scoped PASS T304

- Добавлен typed `ISO-2022-JP` Charset и строгий конечный автомат WHATWG:
  ASCII, Roman, Katakana и JIS X 0208. JIS пары используют pinned таблицу
  EUC-JP; malformed escape/pair sequences, redundant shifts и отсутствие
  финального ASCII reset завершаются ошибкой.
- RFC 2047 unit test проверяет reset внутри encoded-word. Независимый Linux
  SMTP STARTTLS -> IMAP UTF-8 SEARCH wire test проверил 35 MIME charset labels,
  японский ISO-2022-JP body и encoded-word Subject `日本語件名` отдельным SEARCH
  SUBJECT. Это independent client, не проверка приложения Litterkeep.
- Windows Rust 1.97.1 strict Clippy/all-target tests: 843 library + 1 CLI,
  3 ignored. Linux Docker gate: 952 library + 1 CLI, 3 ignored, doc-tests.
  Профиль явно помечает Katakana как WHATWG compatibility ветку, которую
  RFC 1468 исключает из собственного mail profile.
- Acceptance данные сохранены в `./data/acceptance-mime-iso2022jp-20260928`
  и `./data/acceptance-mime-iso2022jp-final-20260928`. Созданные контейнеры и
  test/runtime images удалены и их отсутствие проверено. G18 остаётся ACTIVE.

### 2026-09-28: G18 EUC-JP MIME decoder and IMAP SEARCH, scoped PASS T303

- Добавлен строгий EUC-JP decoder с типизированными WHATWG labels и четырьмя
  wire-формами: ASCII, SS2 half-width kana, JIS X 0208 и SS3/JIS X 0212.
  Malformed, truncated и незаданные index mappings завершаются ошибкой.
- Две таблицы собраны Python stdlib генератором с pinned SHA-256. Исчерпывающая
  проверка сверяет все 8 836 допустимых wire pointers каждой JIS ветки,
  отдельные тесты сверяют японский текст, kana, JIS 0212 и отказные варианты.
- Windows Rust 1.97.1 fmt, strict Clippy и all-target tests прошли (839 library
  + 1 CLI, 3 ignored). Linux Rust 1.97 Docker gate прошёл strict Clippy, 948
  library + 1 CLI, 3 ignored, doc-tests. Независимый Python 3.14 SMTP STARTTLS
  -> IMAP UTF-8 SEARCH прошёл для всех 34 labels, включая EUC-JP `日本語かな`.
- Исходные индексы оставлены в `./data/g18-eucjp-table-20260928`, acceptance
  fixture в `./data/acceptance-mime-eucjp-20260928`. Созданный контейнер и оба
  Docker image удалены и их отсутствие проверено. Litterkeep app,
  ISO-2022-JP, Shift_JIS и EUC-KR не проверялись; G18 остаётся ACTIVE.

### 2026-09-28: G18 Big5/Big5-HKSCS MIME decoder and IMAP SEARCH, scoped PASS T302

- Добавлен строгий собственный Big5 decoder с типизированным Charset и WHATWG
  labels, O(1) generated index lookup и fail-closed ошибками malformed,
  truncated и unmapped sequences. Четыре normative pointer exceptions дают
  ровно две Unicode code points каждая.
- Rust тесты проверяют структуру index asset и сверяют все 19 782 pointer
  positions с результатом decoder-а. Отдельно проверяются четыре expansion
  mappings, aliases, традиционный китайский текст и некорректные последовательности.
- Windows Rust 1.97.1 targeted 6 tests, strict Clippy и all-target tests прошли
  (833 library + 1 CLI, 3 ignored). Linux Rust 1.97 Docker gate прошёл strict
  Clippy, 942 library + 1 CLI, 3 ignored, doc-tests. Независимый Python 3.14
  SMTP STARTTLS -> IMAP UTF-8 SEARCH прошёл для всех 33 MIME labels, включая
  Big5 `繁體中文` и Big5-HKSCS `Ê̄Ê̌ê̄ê̌`.
- Индекс оставлен в `./data/g18-big5-table-20260928`, acceptance fixture в
  `./data/acceptance-mime-big5-20260928`. Созданные контейнер и оба образа
  удалены и проверены. Litterkeep app, EUC-JP, ISO-2022-JP, Shift_JIS и EUC-KR
  не проверялись; G18 остаётся ACTIVE.

### 2026-09-28: G18 GBK/GB18030 MIME decoder and IMAP SEARCH, scoped PASS T301

- Добавлены типизированные labels GBK и GB18030. Собственный строгий decoder
  обрабатывает ASCII, WHATWG euro mapping, двухбайтовые CJK sequences и
  четырёхбайтовые GB18030 scalars; malformed, unmapped и truncated sequences
  возвращают ошибку. Runtime dependencies не изменились.
- Таблицы сгенерированы отдельным Python stdlib tool из WHATWG Encoding index
  файлов с проверкой SHA-256 источников. В тестах перебраны все 23 940
  двухбайтовых указателей и граничные точки four-byte ranges.
- Windows Rust 1.97.1 fmt, strict Clippy и all-target tests прошли (827 library
  + 1 CLI, 3 ignored). Linux Rust 1.97 Docker strict Clippy, 936 library + 1
  CLI, 3 ignored, и doc-tests прошли. Независимая Linux Python SMTP STARTTLS ->
  IMAP UTF-8 SEARCH acceptance прошла для всех 31 MIME charset labels, включая
  GBK `简体中文` и GB18030 `中文𠀀😀`.
- Источники индексов сохранены в `./data/g18-gbk-table-20260928`, acceptance
  fixtures в `./data/acceptance-mime-gbk-20260928` и чистом повторном прогоне
  `./data/acceptance-mime-gbk-final-20260928`. Оба созданных Docker container
  и пары образов удалены и проверены. Big5/EUC-JP/ISO-2022-JP/Shift_JIS/EUC-KR и приложение
  Litterkeep не проверялись; G18 остаётся ACTIVE.

### 2026-09-28: G18 MIME charset inventory reconciled with wire matrix, T300

- Сверила реализацию, `imap-profile.md`, wire matrix и актуальный IANA registry:
  ISO-8859-11 уже принимается как alias TIS-620, но отсутствовал в Search
  allowlist документа. Запись добавлена, число независимых single-byte wire
  кейсов уточнено с 28 до 29 по результату T299.
- Явно перечислены пока неподдерживаемые распространённые multibyte семейства:
  GBK/GB18030, Big5, EUC-JP, ISO-2022-JP, Shift_JIS и EUC-KR. Их упоминание
  фиксирует пробел, а не заявляет реализацию или acceptance.
- Только документационная корректировка; Rust source и runtime не менялись.
  G18 остаётся ACTIVE, полноценная поддержка multibyte charset отсутствует.

### 2026-09-28: G18 ISO-8859-11 MIME SEARCH wire coverage, scoped PASS T299

- Существующий `ISO-8859-11` alias декодера TIS-620 был покрыт unit-тестом,
  но отсутствовал как отдельный label в сетевой проверке MIME. В независимую
  Linux SMTP STARTTLS -> IMAP UTF-8 SEARCH матрицу добавлен codec `iso8859_11`.
- Все 29 однобайтовых charset labels теперь проходят сетевую матрицу, включая
  раздельные `TIS-620` и `ISO-8859-11`. Python 3.14 `py_compile` прошёл.
  Rust source не менялся, поэтому Rust suite повторно не запускался.
- Fixture `./data/acceptance-mime-iso8859-11-20260928` сохранена. Созданный
  Linux runtime image и контейнер удалены и их отсутствие проверено.
- Это расширение wire evidence только для MIME SEARCH: прочие MIME поля,
  charset labels и совместимость с Litterkeep app не подтверждены. G18 ACTIVE.

### 2026-09-28: G18 RFC 2319 KOI8-U MIME charset, scoped PASS T298

- MIME `Charset` поддерживает зарегистрированные `KOI8-U` и alias `csKOI8U`.
  Декодер за один проход переиспользует KOI8-R таблицу и применяет восемь
  украинских позиций RFC 2319; unit-тест сверяет все 256 octets.
- Независимый Linux Python SMTP STARTTLS -> IMAP UTF-8 SEARCH acceptance прошёл
  для 28 однобайтовых charset, включая украинский `Їжак` через встроенный
  `koi8_u` codec. Проверка не использовала Litterkeep app.
- Windows Rust 1.97.1 fmt, strict Clippy и all-target tests прошли (821 library
  + 1 CLI, 3 ignored). Linux Rust 1.97 Docker strict Clippy, 930 library + 1
  CLI, 3 ignored, и doc-tests прошли. Контейнер и оба созданных image удалены;
  fixture `./data/acceptance-mime-koi8-u-20260928` оставлена.
- Проверен этот MIME charset/Search путь, не полный набор charset и не остальные
  RFC profile gaps. Совместимость с приложением Litterkeep не проверялась; G18
  остаётся ACTIVE.

### 2026-09-28: G18 RFC 1489 KOI8-R MIME charset, scoped PASS T297

- MIME `Charset` принимает зарегистрированные IANA имя `KOI8-R` и alias
  `csKOI8R`; однопроходная таблица реализует все 256 octets по RFC 1489.
- Rust unit oracle сравнивает полную таблицу. Независимый Linux SMTP -> IMAP
  acceptance отправил сообщение с русским текстом `charset=KOI8-R`, и IMAP
  SEARCH по UTF-8 нашёл его через общий MIME decoder; проверены все 27
  single-byte body charset в матричном сценарии.
- Windows Rust 1.97.1 fmt, strict Clippy и all-target tests прошли (819 library
  + 1 CLI, 3 ignored). Linux Rust 1.97 Docker strict Clippy, 928 library + 1
  CLI, 3 ignored, и doc-tests прошли. Свежие test/runtime images и контейнер
  удалены; fixture `./data/acceptance-mime-koi8-r-20260928` оставлен.
- Сценарий проверяет MIME charset/IMAP SEARCH только для этого набора и не
  закрывает оставшиеся charset, остальные RFC profile gaps или Litterkeep app
  interoperability. G18 остаётся ACTIVE.

### 2026-09-28: G18 RFC 2045 quoted-printable illegal literal octets, scoped PASS T296

- `quoted-printable` decoder теперь отклоняет незакодированные C0 controls,
  кроме TAB, DEL и high-bit octets; допустимый printable ASCII, TAB, CRLF,
  `=HH` bytes и существующий tolerant malformed-escape recovery сохранены.
- IMAP BINARY projection сохраняет typed `UNKNOWN-CTE` при ошибке декодирования.
  Независимый TLS IMAP peer APPEND-ит письмо с raw NUL/VT/0xFF, проверяет
  `NO [UNKNOWN-CTE]`, успешный NOOP, точные неизменённые bytes через
  `BODY.PEEK[]` и отсутствие `\\Seen`.
- Windows Rust 1.97.1 fmt, strict Clippy, all-target tests и Linux Docker Rust
  1.97 strict Clippy/test/doc-tests пройдены; точные итоги внесены в T296.
  Это malformed MIME APPEND/FETCH acceptance независимым peer, не SMTP
  malformed delivery и не проверка совместимости Litterkeep приложения.
- Fixture хранится в `./data/acceptance-mime-qp-illegal-raw-20260928`.
  Созданные для этапа runtime container и Docker images удалены после проверки;
  G18 остаётся ACTIVE.

### 2026-09-28: G18 POP3 UIDL wire stability across server restart, scoped PASS T295

- Independent Python STARTTLS acceptance delivered two messages through SMTP,
  obtained their POP3 UIDLs and closed without `QUIT`. The Linux server
  container was restarted against the same `./data/acceptance-pop3-uidl-20260928`
  bind mount; the second phase verified byte-derived UIDL values were unchanged.
- The peer then committed `DELE`/`QUIT` for the first entry, delivered a third
  message over SMTP and verified POP3 retained the second message's ID while
  assigning a distinct ID to the new message. Both acceptance phases and Python
  3.14 syntax compilation passed. Runtime used the current Rust release layer
  previously validated by T294; this checkpoint does not claim a fresh Rust
  suite run or Litterkeep app interoperability.
- The created container and runtime image were removed and absence verified.
  The per-stage fixture and its generated UIDL state remain in `./data` for
  reproducibility; unrelated resources were untouched. G18 remains ACTIVE.

### 2026-09-28: G18 RFC 1939 durable UIDL stability, scoped PASS T294

- POP3 UIDL uses the Store mailbox-entry UID. Added a file-backed regression
  that reads the exact multiline UIDL bytes, closes a session without UPDATE,
  reopens the Store, and verifies that a new session still sees the same ID.
  After EXPUNGE, a later append receives a distinct UID and the remaining
  message keeps its previous ID.
- Windows Rust 1.97.1 `cargo fmt --check`, strict Clippy and all-target tests
  passed (815 library + 1 CLI, 3 ignored). Fresh Linux Docker test target passed
  strict Clippy, 924 library + 1 CLI tests (3 ignored), and doc-tests.
- The created image `litterkeep-linux-test:g18-pop3-uidl-20260928` was removed
  and its absence verified; no container was created. Existing images and
  unrelated containers were left untouched. This is file-backed unit evidence,
  not independent POP3 wire or Litterkeep app interoperability. G18 remains
  ACTIVE.

### 2026-09-28: G18 stale SMTPUTF8 acceptance reconciled, scoped PASS T293

- Current source advertises `8BITMIME` and `SMTPUTF8` in each ESMTP EHLO
  response variant. T195 already supplies independent STARTTLS acceptance for
  capability advertisement, the required MAIL flag, U-label routing to the
  allowlisted local A-label, RSET state reset, and byte-identical IMAP
  attachment retrieval.
- The older T84 row still incorrectly claimed SMTPUTF8 was absent and U-label
  domains unsupported despite T204 having documented the superseding evidence.
  T84 is now explicitly `SUPERSEDED`; protocol-coverage text points to T195.
- This is a status/documentation reconciliation based on current source and
  recorded T195 evidence, not a new wire run. External DNS/MX delivery, broad
  RFC 6532 structured-field grammar and Litterkeep app compatibility remain
  unverified; G18 stays ACTIVE.

### 2026-09-28: G18 RFC 5322 obsolete quoted-pair in IMAP ENVELOPE, scoped PASS T292

- Follow-up parser regression covers all representative `obs-NO-WS-CTL` byte
  ranges (1-8, 11-12, 14-31, 127), accepts NUL/CR/LF when protected by
  obsolete quoted-pair, and rejects those three octets unquoted. ENVELOPE
  projection checks exact literal framing and octet count for each of NUL, CR
  and LF. Focused unit test plus Windows 1.97.1 fmt, all-target tests (814 library + 1 CLI, 3
  ignored), and strict Clippy passed. A fresh Linux Docker test stage also
  passed strict Clippy, 923 library + 1 CLI tests (3 ignored), and doc-tests.

- Audit correction: the prior independent wire test covered an address without
  comments only. A parser regression is added for a trailing comment plus an
  escaped domain-literal closer. Wire interoperability for this combined form
  remains unverified, so T292 remains scoped to the isolated wire case.

- RFC 5322 §4.1 obs-qp includes NUL, CR, LF and ASCII control bytes, so
  domain-literal parsing now accepts those octets when protected by a quoted
  pair. Shared IMAP nstring encoding uses a synchronizing literal when data
  contains NUL/CR/LF instead of emitting an invalid quoted-string.
- An independent Python imaplib STARTTLS client APPENDed a message containing
  an escaped NUL in the From domain-literal and successfully fetched ENVELOPE;
  the response carried the 11-octet semantic host as a parsed literal, without
  the semantically invisible quoting backslash. Windows
  Rust 1.97.1 format, all-target tests and strict Clippy passed (814 library +
  1 CLI, 3 ignored). Fresh Linux Rust 1.97 Docker test stage passed strict
  Clippy, 923 library + 1 CLI tests (3 ignored), and doc-tests; the stage's
  runtime container and both created images were removed and absence verified.
- This verifies one obsolete quoted-pair and IMAP string path, not all
  obs-qp/control combinations or full RFC 5322/9051 interoperability; G18
  remains ACTIVE.
- Correction to the initial T292 evidence: its first assertion incorrectly
  counted the quoted-pair backslash as address data. RFC 5322 defines that
  backslash as semantically invisible; the regression now checks decoded data.

### 2026-09-28: G18 RFC 5322/6532 domain-literal dtext validation, scoped PASS T291

- Domain-literal parsing previously preserved arbitrary characters, including
  NUL, despite RFC 5322's `dtext` ranges. Validation now accepts RFC 5322
  visible dtext, whitespace and obsolete control/quoted-pair forms, accepts
  UTF-8 non-ASCII dtext from RFC 6532, and rejects invalid ASCII controls.
- Regression covers a UTF-8 literal (`nœde`) and rejects NUL. Windows Rust
  1.97.1 formatting, strict Clippy and all-target tests passed (812 library +
  1 CLI, 3 ignored). Fresh Linux Rust 1.97 Docker test stage passed strict
  Clippy, 921 library + 1 CLI tests (3 ignored), and doc-tests; image removed
  and absence verified.
- Evidence is parser/unit-only, not complete domain-literal conformance or
  independent IMAP wire/app interoperability; G18 remains ACTIVE.

### 2026-09-28: G18 RFC 5322 escaped domain-literal closer, scoped PASS T290

- `normalize_dot_cfws` tracked quoted-pairs inside quoted local-parts but not
  inside obsolete domain-literals. An escaped `]` therefore ended literal mode
  early and whitespace around a later dot could be rewritten as obsolete CFWS.
  The normalizer now preserves escape state in bracketed literals, then removes
  the quoting backslash during semantic projection.
- A regression verifies decoded `]` and exact following ` . ` dtext, without
  preserving the semantically invisible backslash.
- Follow-up audit found that the initial assertion exercised only the
  no-comment path. A new parser regression also covers a trailing comment;
  both forms assert that the escape protects `]` during scanning and the final
  semantic projection removes its quoting backslash. The new assertion still
  was verified by the focused unit test and full Linux/Windows test gates below.
  Windows Rust 1.97.1 formatting, strict Clippy and all-target tests passed
  (812 library + 1 CLI, 3 ignored). Fresh Linux Rust 1.97 Docker test stage
  passed strict Clippy, 921 library + 1 CLI tests (3 ignored), and doc-tests.
  The created image was removed and absence verified.
- This is focused parser/unit evidence for obsolete domain-literal escaping,
  not full domain-literal syntax or independent wire/app interoperability; G18
  remains ACTIVE.

### 2026-09-28: G18 RFC 5322 dtext inside domain-literal, scoped PASS T289

- The shared address scanner still treated parentheses inside square-bracket
  domain-literals as comment nesting. RFC 5322 §3.4.1 allows these bytes as
  `dtext`, so a lone parenthesis incorrectly made a valid literal appear
  unterminated. Scanner state now treats the complete bracketed body as data;
  it also keeps obsolete quoted-pair escapes from closing the literal early.
- Unit regressions verify balanced and unbalanced parentheses, an escaped `]`,
  and existing `@`/`>` cases through ENVELOPE projection. Windows Rust 1.97.1
  formatting, strict Clippy and all-target tests passed (812 library + 1 CLI,
  3 ignored). Fresh Linux Rust 1.97 Docker test stage passed strict Clippy,
  921 library + 1 CLI tests (3 ignored), and doc-tests. The image was removed
  and absence verified.
- This remains parser/unit evidence, not full dtext conformance or independent
  IMAP wire/app interoperability. G18 stays ACTIVE.

### 2026-09-28: G18 RFC 5322 domain-literal comment data, scoped PASS T288

- `strip_comments` previously treated parentheses inside `[...]` as comment
  syntax and removed their contents from domain-literal data. It now tracks the
  bracketed literal before comment delimiters, preserves its contents, handles
  quoted-pair boundaries, and rejects malformed unmatched/nested brackets.
- The domain-literal unit fixture verifies preservation of parentheses as well
  as `@` and `>`, and rejection of an unmatched `]`. Windows Rust 1.97.1
  formatting, strict Clippy and all-target tests passed (812 library + 1 CLI,
  3 ignored). Fresh Linux Rust 1.97 Docker test stage passed strict Clippy,
  921 library + 1 CLI tests (3 ignored), and doc-tests. The test image was
  removed and absence verified.
- This is parser/unit evidence only. It does not establish complete dtext,
  obsolete domain-literal, independent IMAP wire or app interoperability; G18
  remains ACTIVE.

### 2026-09-28: G18 RFC 5322 domain-literal separators in angle-addr, scoped PASS T287

- The address scanner recognized square-bracket domain literals only outside
  angle addresses. As a result, `@` within dtext could be mistaken for another
  addr-spec separator and `>` could be mistaken for the end of angle-addr.
  Scanner state now protects these delimiters while inside a domain literal.
- Unit coverage exercises both delimiters through address parsing and IMAP
  ENVELOPE projection. Windows Rust 1.97.1 format check, strict Clippy and
  all-target tests passed (812 library + 1 CLI, 3 ignored). Fresh Linux Rust
  1.97 Docker test stage passed strict Clippy, 921 library + 1 CLI tests
  (3 ignored), and doc-tests. The created image was removed and absence verified.
- Evidence is parser/unit-only, not an independent IMAP wire or app test. Other
  domain-literal syntax and broader RFC 5322 forms remain incomplete; G18 stays
  ACTIVE.

### 2026-09-28: G18 RFC 5322 quoted display-name validation, scoped PASS T286

- Quoted display-name decoding removed valid quoted-pairs but previously let an
  unescaped inner DQUOTE pass through as ordinary name data. The decoder now
  rejects an unescaped quote while preserving escaped quotes; unit regressions
  cover rejection and the existing escaped-quote acceptance.
- Windows Rust 1.97.1 formatting, strict Clippy and all-target tests passed
  (811 library + 1 CLI, 3 ignored). Fresh Linux Rust 1.97 Docker test stage
  passed strict Clippy, 920 library + 1 CLI tests (3 ignored), and doc-tests.
  The created test image was removed and absence verified.
- This is quoted-string parser/unit evidence only, not independent IMAP wire or
  app interoperability. Other RFC 5322 phrase forms remain incomplete and G18
  stays ACTIVE.

### 2026-09-28: G18 RFC 5322 obsolete route element validation, scoped PASS T285

- RFC 5322 §4.4 `obs-domain-list` permits empty comma positions after its
  required `@domain`, but each non-empty optional element must also be `@domain`.
  Route parsing previously ignored later non-empty elements without `@` and
  could accept malformed route text. Validation now checks each element while
  retaining the RFC's optional empty positions; route handling has its own
  module to keep source files within the 300-line limit.
- Windows Rust 1.97.1 format check, strict Clippy and all-target tests passed
  (810 library + 1 CLI, 3 ignored). Fresh Linux Rust 1.97 Docker test stage
  passed strict Clippy, 919 library + 1 CLI tests (3 ignored), and doc-tests.
  The created test image was removed and absence verified.
- Evidence is unit/parser-only, with no independent wire client or app
  interoperability claim. Broader RFC 5322 forms remain incomplete and G18
  stays ACTIVE.

---

[GOAL.md](../../GOAL.md) · [Навигация по документации](../README.md)
