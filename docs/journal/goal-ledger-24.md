# Goal ledger, часть 24 из 27

Фрагмент хронологического журнала [GOAL.md](../../GOAL.md): записи 636-658
в исходном порядке файла. Записи отражают состояние на дату записи.

### 2026-09-26: G17 RFC 9755 mailbox command parser foundation

- Явный `StringMode` передаётся во все parser paths с mailbox input: SELECT,
  EXAMINE, CREATE, DELETE, RENAME, SUBSCRIBE, UNSUBSCRIBE, APPEND, STATUS,
  COPY/MOVE, UID COPY/MOVE, LIST и LSUB reference/pattern. Legacy production
  parser сохраняет modified UTF-7 default. Три focused tests проверяют выбранные
  команды, включая wildcard hierarchy и запрещённый scalar.
- Session ENABLE, reactor mode transition и UTF-8 response encoding не включены;
  APPEND header policy и SEARCH charset requirements не закрыты. T110 PARTIAL,
  `UTF8=ACCEPT` остаётся скрытым, wire acceptance отсутствует.
- Windows: 587 library + 1 binary tests, doc-tests, fmt и strict Clippy прошли.
  Linux Docker Rust 1.97 release build, strict Clippy, 638 library + 1 binary
  tests и doc-tests прошли. Временный image удалён; matching containers не было.

### 2026-09-26: G17 RFC 9755 session mailbox codec foundation

- `Session` хранит typed `StringMode` с default Legacy. Reactor передаёт его
  обычному parser и SEARCH-literal parser; LIST, LSUB, STATUS и root LIST output
  выбирают serializer: modified UTF-7 для Legacy или UTF-8 quoted-string для
  Utf8Accept. ENABLE перехода не делает, поэтому фактический wire mode остаётся
  Legacy и CAPABILITY не меняется.
- Два Linux-only теста проверяют кодирование Unicode и quoted escapes. Первая
  Linux попытка выявила dead SEARCH wrappers; они удалены, тестовый caller
  переведён на typed mode API. Итоговые gates: Windows 587 library + 1 binary,
  fmt, tests, doc-tests и strict Clippy; Linux Docker Rust 1.97 release build,
  strict Clippy, 640 library + 1 binary и doc-tests. Временный image удалён,
  matching containers не было. T111 остаётся PARTIAL: wire acceptance отсутствует.

### 2026-09-26: G17 RFC 9755 APPEND UTF-8 header guard

- После RFC-проверки UTF8=ACCEPT не активировался отдельно, поскольку сервер
  должен отклонять APPEND с 8-bit header octets до ENABLE и принимать его после.
  Добавлен guard на завершении literal до отправки storage request. Проверяется
  только header region; тело с произвольными octets и пустой header block
  пропускаются. При отсутствующем разделителе проверка консервативно считает
  весь literal заголовками.
- Четыре Linux-only unit tests покрывают UTF-8 заголовок, бинарное тело,
  пустой header block и отсутствие separator. Linux Docker Rust 1.97: release
  build, strict Clippy, 644 library + 1 binary tests и doc-tests прошли. T112
  PARTIAL: независимый wire тест ещё не доказывает ответ NO и отсутствие записи;
  ENABLE, SEARCH charset behavior и capability остаются неподключёнными. На
  Windows platform-specific reactor tests не компилируются, поэтому gate там
  служит только проверкой portable library.

### 2026-09-26: G17 RFC 9755 ENABLE and SEARCH charset transition

- `ENABLE UTF8=ACCEPT` теперь переключает `Session.imap_string_mode` только
  после аутентификации и включает extension в соответствующий `ENABLED`
  response; ENABLE без этой capability сохраняет прежнее поведение. Строка
  режима сбрасывается при TLS lifecycle reset.
- SEARCH parser различает отсутствующий и явно переданный CHARSET. В UTF8
  session явный CHARSET приводит к BAD до Store lookup; если mailbox не выбран,
  сохраняется первичный NO `select mailbox first`. Новые проверки закрепляют
  parser distinction и успешный/неуспешный ENABLE state transition.
- CAPABILITY намеренно не рекламирует UTF8=ACCEPT: независимое wire acceptance,
  проверка durable APPEND отказа до ENABLE и полного приёма после него ещё нужны.
  T113 PARTIAL; поведение текущего клиента не проверялось. После добавления
  reactor-проверки BAD при `RETURN (SAVE)` Windows gate дал 588 library + 1
  binary test, fmt и strict Clippy; Linux Docker Rust 1.97 дал release build,
  strict Clippy, 648 library + 1 binary tests и doc-tests. Временный image
  удалён, matching containers отсутствовали.

### 2026-09-26: G17 RFC 9755 independent APPEND wire acceptance

- Добавлен `tests/blackbox/imap_utf8_accept_append.py`, независимый Python
  `imaplib` STARTTLS клиент. На живом Rust 1.97 Linux runtime он подтвердил:
  UTF-8 header APPEND до ENABLE получает NO; SELECT в отдельной сессии видит
  пустой INBOX; ENABLE в AUTH state возвращает `* ENABLED UTF8=ACCEPT`; затем
  APPEND получает APPENDUID, а FETCH RFC822 возвращает исходные 55 octets,
  включая NUL в body. Пароль Bob скрипт прочитал из локального
  `test-accounts.tsv`, не печатая его. Для актуальной RFC 9755 framing тест
  намеренно не включает legacy imaplib `_mode_utf8()`, который добавляет старый
  APPEND `UTF8` data item из RFC 6855.
- T112 теперь PASS только для этого проверенного APPEND transition, не для
  полного RFC 9755. CAPABILITY остаётся скрытым; проверка generic клиента не
  является проверкой Android/Litterkeep клиента. Данные сохранены в
  `./data/g19-rfc9755-append-wire`. Одноразовый runtime container и image
  остановлены/удалены, отсутствие проверено; ранее существовавшие контейнеры
  не изменялись. Скрипт `--help` проверен, wire acceptance прошёл.

### 2026-09-26: G17 RFC 9755 mailbox command wire acceptance

- Тот же независимый STARTTLS `imaplib` сценарий расширен session matrix:
  legacy UTF-8 CREATE получает BAD, затем после ENABLE проходят UTF-8 CREATE,
  SUBSCRIBE, LIST, LSUB, STATUS и SELECT. APPEND UTF-8 headers в отдельной
  Unicode mailbox сохраняет точные исходные bytes при FETCH.
- T114 PASS ограничен перечисленными командами. RFC 5198 NFC/assigned-version
  проверки, malformed UTF-8 wire cases, остальные response paths и CAPABILITY
  readiness остаются незакрытыми; T111/T113 остаются PARTIAL. Данные сохранены
  в `./data/g19-rfc9755-mailbox-wire`. Созданные runtime container/image
  удалены и отсутствие проверено.
- При финальной перепроверке выяснилось, что реализация этого чекпойнта уже
  была в HEAD `d75fc71`; краткий статус показал лишь отдельное незакоммиченное
  разбиение `Session`. TLS lifecycle методы перенесены в
  `session_transport_methods.rs`, чтобы оба файла соблюдали лимит 300 строк.
  После переноса повторно прошли fmt, Windows 587 + 1 тест, strict Clippy и
  Linux Docker Rust 1.97 release build, strict Clippy, 640 + 1 тест и
  doc-tests. Временный image удалён, matching containers отсутствовали.

### 2026-09-26: G17 RFC 9755 invalid UTF-8 mailbox wire rejection, PASS

- Независимый TLS acceptance расширен отрицательными CREATE-командами в
  включённом `UTF8=ACCEPT` session: malformed UTF-8 внутри quoted-string,
  запрещённые RFC 9755 C1 и C0 scalars, а также UTF-8 atom. Каждый случай
  получает tagged BAD, после чего тот же клиент успешно выполняет NOOP.
- Linux Rust 1.97 image собран отдельным временным тегом. `init` создал свежие
  данные в `./data/g19-rfc9755-invalid-quoted-wire`; полный независимый
  STARTTLS сценарий прошёл, включая прежние positive CREATE/LIST/LSUB/STATUS/
  SELECT и байтовую APPEND/FETCH проверку. Container остановлен и удалён,
  image удалён, отсутствие обоих подтверждено; этапные данные сохранены.
- Обзор `docs/imap-profile.md` исправлен: ENABLE уже включает локальный режим,
  хотя capability остаётся скрытой до полного RFC 9755 профиля. Таблица теперь
  отражает live-проверки malformed UTF-8, controls и UTF-8 atom. RFC 5198
  assigned-version/NFC policy, оставшиеся команды/ответы и клиент Litterkeep
  не проверялись; полный RFC профиль по-прежнему PARTIAL. Скрипт имеет 121
  строку, `--help` и `git diff --check` прошли.

### 2026-09-26: G17 RFC 9755 explicit SEARCH CHARSET wire acceptance, PASS

- Независимый STARTTLS сценарий после ENABLE и SELECT подтвердил tagged BAD
  как для `SEARCH CHARSET UTF-8 ALL`, так и для смешанного регистра
  `SEARCH cHaRsEt uTf-8 ALL`. После обеих ошибок NOOP проходит, затем обычный
  implicit UTF-8 `SEARCH ALL` успешно возвращает пустой результат. Существующий
  unit test проверяет, что extension отказ происходит до store routing.
- Linux Docker runtime использовал только новый каталог
  `./data/g19-rfc9755-search-charset-wire`; полный APPEND/mailbox/invalid-input
  сценарий вместе с новыми SEARCH checks прошёл. Временные container и image
  удалены, отсутствие подтверждено; данные сохранены. `py_compile` и
  `git diff --check` прошли.
- T113 закрывает только эту RFC 9755 SHOULD границу. Остальные SEARCH criteria,
  Unicode assigned-version policy, response paths, capability readiness и
  Litterkeep interoperability остаются непроверенными; G17 остаётся ACTIVE.

### 2026-09-26: G17 RFC 9755 Unicode mailbox mutation and transfer acceptance, PASS

- Независимый STARTTLS `imaplib` acceptance после ENABLE провёл письмо с
  исходными UTF-8 headers через Unicode mailbox: CREATE, SUBSCRIBE, COPY,
  UNSUBSCRIBE, MOVE, RENAME и DELETE. STATUS/LSUB проверили mailbox и
  subscription state; после COPY и MOVE FETCH RFC822 совпал с исходными 55
  octets, включая NUL в body. `UNSELECT` завершил выбор до RENAME/DELETE.
- Проверка воспроизводилась командой
  `python tests/blackbox/imap_utf8_accept_append.py --port 32143 --ca data/pki/ca.pem --credentials data/g19-rfc9755-mailbox-ops-retry/test-accounts.tsv`.
  Первый запуск теста обнаружил только harness mistake: исходный mailbox был
  выбран readonly, поэтому сервер правильно ответил `[READ-ONLY] COPY denied`.
  Тест исправлен явным writable SELECT и полностью повторён на новом каталоге.
- Linux Docker runtime image `litterkeep-rfc9755-ops:work` успешно прошёл; все
  созданные для этапа container/image остановлены/удалены и отсутствие
  подтверждено. Данные сохранены в `./data/g19-rfc9755-mailbox-ops-retry`.
  `python -m py_compile`, `git diff --check` прошли; acceptance script 182
  строк, Rust production code не менялся.
- Обновлены `docs/imap-profile.md` и `docs/protocol-coverage.md`, включая
  исправление устаревшего утверждения, что reactor ещё не включает ENABLE
  session mode. RFC 5198 assigned-version/NFC policy, остальные UTF8 response
  paths, Litterkeep interoperability и полная RFC 9755 CAPABILITY readiness
  не проверены; T114 расширяет только перечисленные команды, профиль остаётся
  PARTIAL, G17 ACTIVE.

### 2026-09-26: G17 RFC 9755 message/global interoperability, PASS

- Независимый STARTTLS `imaplib` test теперь выполняет ENABLE UTF8=ACCEPT до
  создания mailbox, APPEND `message/global` и MIME FETCH. BODYSTRUCTURE сохранил
  допустимое IMAP4rev1 `MESSAGE/GLOBAL`; encoded BODY[1], decoded BODY[1.1],
  вложенные UTF-8 headers, BINARY[1.1] и полный RFC822 literal совпали с
  ожидаемыми octets.
- PASS в Linux Docker Rust 1.97 runtime, данные этапа в
  `./data/g19-rfc9755-message-global-enabled`. Команда клиента:
  `python tests/blackbox/imap_message_global.py --port 32143 --ca data/pki/ca.pem`;
  пароль Bob передан через ожидаемую переменную окружения из локального fixture,
  не выведен. Временные image/container удалены и отсутствие подтверждено.
  `python -m py_compile` и `git diff --check` прошли; скрипт 134 строки.
- Матрицы теперь подтверждают сохранение `message/global` при UTF8 mode.
  RFC 9755 §6 разрешает оба BODYSTRUCTURE представления для IMAP4rev1; это
  acceptance одного media type, не полного MIME/IMAP профиля. Litterkeep,
  оставшиеся RFC 5198 Unicode constraints, CAPABILITY readiness и другие
  response paths не проверены; G17 остаётся ACTIVE.

### 2026-09-26: G17 RFC 9755 UTF-8 SEARCH subject acceptance, PASS

- После ENABLE и APPEND независимый `imaplib` выполняет implicit
  `SEARCH SUBJECT "café"` и получает ровно UID/sequence `1`; это проверяет
  передачу UTF-8 quoted-string через parser и поиск по реальному Subject, а не
  только успешный разбор либо пустой `SEARCH ALL`.
- PASS в Linux Rust 1.97 Docker runtime с новым хранилищем
  `./data/g19-rfc9755-search-subject-wire`. Повторённый общий RFC9755 сценарий
  также прошёл explicit CHARSET BAD, case-insensitive keyword, invalid UTF-8/
  C0/C1/atom rejection, mailbox mutations, COPY/MOVE exact bytes и APPEND.
  Одноразовые image/container удалены; stage data сохранены.
- `python -m py_compile tests/blackbox/imap_utf8_accept_append.py` и
  `python -m py_compile tests/blackbox/imap_message_global.py`,
  `cargo fmt --all -- --check`, `cargo test --locked imap::mailbox_utf8::tests`
  (3 passed), `cargo test --locked imap::mailbox_mode_tests` (3 passed) и
  `git diff --check` прошли. `docs/acceptance.tsv` синхронизирована с живым
  состоянием UTF8 negotiation: больше не утверждает, что ENABLE и validator
  не подключены; добавлены scoped wire rows T115-T117. Комментарий в
  `src/imap/mailbox_utf8.rs` исправлен: validator подключён, но assigned-version
  и NFC handling по-прежнему отсутствуют. T108 и полный RFC9755 профиль остаются
  PARTIAL; Litterkeep не проверялся.

### 2026-09-26: G17 Unicode 17.0 assigned-code-point enforcement, scoped PASS

- Добавлены встроенные таблицы unassigned scalar values из официального UCD
  Unicode 17.0.0. Генератор закрепляет SHA-256 исходного UnicodeData.txt,
  исчерпывающе сверяет все 1,114,112 code points и делит результат на Rust
  shards не более 300 строк. Compile-time проверка сопоставляет UCD с
  `char::UNICODE_VERSION` установленного Rust 1.97.1. Production crate не
  добавлялись; источник, лицензия и процедура повторной генерации описаны в
  `docs/unicode-data.md`.
- Validator enabled-mode mailbox commands теперь отклоняет unassigned scalars.
  Windows `cargo test --locked`: 592 библиотечных и 1 CLI тест прошли;
  `cargo fmt --all -- --check` и `cargo clippy --all-targets --locked -- -D
  warnings` прошли. Linux Docker Rust 1.97 release build, строгий Clippy и
  652 библиотечных плюс 1 CLI тест прошли.
- Независимый Python imaplib STARTTLS acceptance на Linux Docker runtime
  прошёл полный сохранённый mailbox/SEARCH/APPEND сценарий. После ENABLE
  CREATE имени с unassigned U+0378 получил tagged BAD, тот же клиент успешно
  продолжил команды; COPY/MOVE RFC822 octets совпали. Данные сохранены в
  `./data/g19-unicode17-wire`. Проверен независимый тестовый клиент, не
  приложение Litterkeep.
- Образа `litterkeep-unicode17-test:work`,
  `litterkeep-unicode17-runtime:work` и контейнер
  `litterkeep-unicode17-wire` остановлены/удалены после прогона; проверено их
  отсутствие. Этапные данные сохранены, несвязанный `lower-layer-v1` остался
  запущен и не затрагивался.
  NFC output normalization остаётся нереализованным, UTF8=ACCEPT capability
  остаётся скрытой, полный RFC 9755 профиль и G17 остаются PARTIAL/ACTIVE.

### 2026-09-26: G17 Unicode mailbox UID COPY/MOVE wire acceptance, PASS

- Новый независимый сценарий
  `tests/blackbox/imap_utf8_uid_transfer.py` через IMAP STARTTLS включает
  UTF8=ACCEPT, создаёт source/copy/move mailbox names с UTF-8 и проверяет
  `UID COPY`/`UID MOVE` по протоколу. Tagged ответы содержат `COPYUID`; после
  COPY source остаётся, после MOVE source пуст после нового SELECT, обе
  destination возвращают точные исходные RFC822 octets включая NUL body.
- Чистый Linux Rust 1.97 runtime прошёл сценарий на данных
  `./data/g19-rfc9755-uid-transfer-final`. Два первых прогона нашли дефекты
  acceptance harness, а не сервера: Python imaplib UID COPY возвращает
  FETCH-oriented untagged data, а EXISTS до повторного SELECT был прежним
  состоянием. Третий прогон после исправлений прошёл полностью. Эти ранние
  fixtures оставлены отдельно в `./data/g19-rfc9755-uid-transfer` и
  `./data/g19-rfc9755-uid-transfer-retry`.
- Скрипт компилируется через `python -m py_compile`, содержит 122 строки.
  Docker runtime собран для неизменённого Rust source; контейнер и image
  остановлены/удалены, отсутствие проверено. T110 остаётся PARTIAL из-за оставшихся
  Net-Unicode/NFC и response-path требований. `UTF8=ACCEPT` остаётся скрытой,
  Litterkeep не проверялся, G17 ACTIVE.

### 2026-09-26: G17 RFC 3894 redirect :copy external SMTP acceptance, PASS

- Новый independent acceptance
  `tests/blackbox/sieve_redirect_copy_peer.py` подключается к ManageSieve
  STARTTLS, проверяет объявленный `copy`, активирует `redirect :copy`, подаёт
  MIME письмо с binary attachment через SMTP STARTTLS и читает локальный
  implicit-keep результат через IMAP STARTTLS.
- После остановки единственного source Store owner bounded `queue-drain`
  доставил durable redirect job независимому SMTP capture peer. Проверены
  sender/recipient envelope, совпадение целых RFC822 bytes внешней доставки и
  Bob inbox, а также decoded attachment bytes. Source body получает ожидаемые
  Return-Path/Received trace fields; исходное submitted RFC822 содержимое и
  вложение сохранены после trace prefix.
- PASS на Linux Rust 1.97 image, fixture
  `./data/g19-sieve-redirect-copy-final`. Проверен независимый SMTP peer, не
  Litterkeep и не произвольный сторонний MTA. Container/image удалены после
  проверки, `lower-layer-v1` не затрагивался. `docs/sieve-coverage.md` и T119
  обновлены; Windows gates и Python compile прошли. Общая цель и G17 остаются
  ACTIVE, поскольку остальные RFC/Sieve gaps ещё открыты.

### 2026-09-26: G17 RFC 5198 Unicode 17 NFC mailbox normalization, scoped PASS

- Добавлена собственная NFC реализация без runtime-зависимостей: Unicode 17
  canonical decomposition, combining-class reordering, composition blocking,
  composition exclusions и алгоритмический Hangul. Генератор закрепляет SHA-256
  официальных Unicode 17.0.0 UCD файлов; generated Rust shards не превышают
  лимит 300 строк. Данные и corpus хранятся только в локальном `./data` и не
  попадают в Docker build context.
- Enabled-mode IMAP mailbox inputs нормализуются до доступа к Store, а
  соответствующие mailbox response names сериализуются в NFC. Полный официальный
  `NormalizationTest.txt` прошёл: Windows `cargo test --locked` с corpus-test
  (1 passed), основной прогон оставляет его ignored. Windows gates: fmt, strict
  Clippy, 595 library + 1 binary tests, Python compile и diff-check прошли.
- Linux Docker Rust 1.97 release image собран; strict Clippy и 655 library +
  1 binary tests прошли (1 ignored corpus test). Независимый Python imaplib
  STARTTLS сценарий на Linux проверил decomposed CREATE, composed LIST/SELECT и
  DELETE через decomposed имя; также прошли RFC 9755 mailbox/SEARCH/COPY/MOVE/
  APPEND проверки. Fixture сохранён в
  `./data/g20-rfc9755-nfc-wire`.
- Временные `litterkeep-nfc-wire`, `litterkeep-nfc-test:work` и
  `litterkeep-nfc-runtime:work` удалены, отсутствие подтверждено;
  `lower-layer-v1` не затрагивался. Проверялся независимый клиент, не
  приложение Litterkeep. Старые persisted decomposed mailbox names и их
  миграция/доступность не проверялись. Другие Net-Unicode response paths ещё
  открыты, поэтому RFC 9755 capability остаётся скрытой, T108 и G17 остаются
  PARTIAL/ACTIVE.

### 2026-09-26: G17 RFC 9755 NFC LSUB and STATUS response acceptance, scoped PASS

- Расширен независимый `imaplib` STARTTLS acceptance: папка создаётся с
  decomposed `cafe + combining acute`, затем SUBSCRIBE/LSUB и STATUS вызываются
  с decomposed именем. LSUB и STATUS wire responses обязаны содержать composed
  NFC `café`; проверка завершилась успешно на Linux Rust 1.97.
- Полный сценарий также повторно проверил ENABLE, malformed/unassigned mailbox
  rejection, LIST/SELECT/DELETE alias, SEARCH, APPEND exact octets и COPY/MOVE.
  Fixture сохранён в `./data/g21-rfc9755-nfc-lsub-status`; disposable container
  и оба tagged images удалены и отсутствие проверено. `lower-layer-v1` оставлен
  запущенным.
- `docs/acceptance.tsv` содержит scoped T120 PASS. Это не миграция исторических
  decomposed folder records и не аудит всех RFC 9755 quoted-string response
  paths; UTF8=ACCEPT остаётся скрытым, G17 остаётся ACTIVE.

### 2026-09-26: G17 NFC aliases для исторических IMAP mailbox, scoped PASS

- Store сохраняет исторические journal records и физические mailbox keys без
  переписывания. NFC-equivalent lookup, rename и delete находят прежний stable
  folder ID; listing выдаёт NFC-представление, subscription journal выдаёт и
  удаляет canonical alias. Неоднозначные aliases и rename-коллизии отклоняются.
- Linux Rust 1.97 Docker gates: release/runtime сборка, strict Clippy,
  661 library tests и 1 CLI test прошли; один официальный Unicode corpus test
  оставлен ignored в обычном прогоне. Windows gates: fmt, strict Clippy,
  600 library tests и 1 CLI test прошли. Полный Unicode 17 NormalizationTest
  corpus запускался отдельно и прошёл.
- Store close/reopen test подтверждает стабильный folder ID и прежние message
  bytes. Независимый Linux STARTTLS acceptance создал историческую папку в
  modified UTF-7 с decomposed именем, проверил NFC результат LIST в legacy
  режиме, затем после reconnect и ENABLE открыл composed UTF-8 alias и прочитал
  точные исходные message bytes. Полный RFC 9755 сценарий также прошёл.
- Acceptance fixture сохранён в
  `./data/g23-nfc-legacy-folder-list-wire`. Контейнер и образы этого прогона
  удалены; ранее существовавшие `litterkeep-nfc-legacy-compat` и `lower-layer-v1`
  не затрагивались. Litterkeep-приложение не тестировалось. Другие Net-Unicode
  response paths ещё открыты, поэтому UTF8=ACCEPT скрыт, T108 и G17 остаются
  PARTIAL/ACTIVE.

### 2026-09-26: G17 Sieve address для RFC 8098 MDN recipients, scoped PASS

- RFC 5228 §5.1 требует ограничивать `address` полями с адресной структурой,
  включает обязательные адресные поля и рекомендует другие address-list поля.
  RFC 8098 §2.1 задаёт `Disposition-Notification-To` как `mailbox-list`; это
  стандартизованный случай за пределами начального списка RFC 5322.
- Типизированный `HeaderName` теперь распознаёт это поле как адресный список.
  Sieve unit test сравнивает содержащийся mailbox и убеждается, что обычный
  `Subject` с теми же октетами не является адресным кандидатом. Произвольные
  пользовательские поля не открыты: allowlist остаётся явным и конечным.
- Independent Linux Rust 1.97 Docker gates: strict Clippy, 662 library tests,
  один CLI test и doc-tests прошли; один отдельный Unicode corpus test остаётся
  ignored по конструкции. Windows Rust 1.97.1 gates: fmt, strict Clippy,
  601 library tests и один CLI test прошли; Python acceptance compile прошёл.
- Независимая проверка ManageSieve -> SMTP -> IMAP активировала script с
  `address :is "disposition-notification-to"`, отправила письмо Alice и
  проверила одинаковые RFC822 octets в Bob INBOX и Invoices (`fileinto :copy`
  вместе с implicit keep). Это не проверка клиента Litterkeep.
- Fixture сохранён в `./data/g24-sieve-mdn-address`; созданные container и
  images удалены и отсутствие проверено. Несвязанный `lower-layer-v1` оставлен
  запущенным. RFC 5228 full profile и общий G17 остаются ACTIVE.

### 2026-09-26: G17 POP3 fail-closed MIME binary CTE policy, scoped PASS

- RFC 6856 §2.1 запрещает MIME `binary` CTE в POP3 независимо от включённого
  UTF8 mode. До изменения ошибка bounded MIME parser-а отображалась как
  `binary=false`, поэтому непроверяемая структура могла быть отправлена как
  обычное письмо.
- Maildrop теперь кэширует типизированное состояние MIME policy: дерево без
  binary CTE, найденный binary CTE или непроверяемая структура. Для последнего
  состояния POP3 `RETR` и `TOP` отвечают `-ERR`; письмо не удаляется, а IMAP и
  durable Store сохраняют прежнюю семантику. Это намеренно fail-closed для
  malformed/unsupported MIME и может ограничить только POP3 доступность.
- Windows Rust 1.97.1: targeted MIME policy tests (2), полный Cargo test suite
  (602 library + 1 CLI), strict Clippy, fmt и Python compile прошли. Linux Rust
  1.97 Docker gates: strict Clippy, 663 library
  tests, 1 CLI test и doc-tests прошли; один Unicode corpus test остаётся
  ignored в обычном прогоне.
- Independent Linux Rust 1.97 STLS acceptance проверила валидный multipart с
  binary CTE и malformed multipart с тем же CTE. Обе структуры дают ожидаемый
  `-ERR` на `RETR` и `TOP`, после отказов команда QUIT успешно завершается.
  Независимый SMTP/IMAP peer использовался только для создания fixtures, не
  приложение Litterkeep.
- Fixture сохранён в `./data/g25-pop3-mime-unverifiable`; созданные container и
  образы удалены, отсутствие проверено. Несвязанный `lower-layer-v1` оставлен
  запущенным. Полный RFC 6856 профиль и общий G17 остаются ACTIVE.

### 2026-09-26: G17 ManageSieve MIME media-type comment wire checkpoint, scoped PASS

- Ранее вложенные RFC comments в `Content-Type` и punctuation в MIME `type/subtype`
  были покрыты только unit tests для общего structured-value parser и Sieve
  `:mime` validator.
- Независимый STARTTLS ManageSieve `CHECKSCRIPT` теперь принимает корректный
  `multipart (outer(inner))/related` с quoted boundary `x(y)` и multipart body,
  а malformed subtype с запрещённым `?` отклоняет. Остальные structured-value
  vectors не объявляются проверенными по wire.
- Обнаруженная ошибка была только в acceptance helper: MIME quotes вставлялись
  внутрь Sieve quoted-string без escaping. Helper теперь экранирует backslash и
  DQUOTE, сохраняя исходные CRLF. После фикса весь
  `managesieve_vacation_mime.py` прошёл на Linux Rust 1.97 runtime; Python
  compile и ограничение 300 строк подтверждены.
- Fixture сохранён в `./data/g26-sieve-mime-type-comments`; созданные runtime
  container и image удалены и отсутствие проверено. Несвязанный `lower-layer-v1`
  не затрагивался. Litterkeep client и полный Sieve/MIME profile не проверялись;
  G17 остаётся ACTIVE.

### 2026-09-27: G17 IMAP RFC 7888 LITERAL-, scoped PASS

- CAPABILITY объявляет `LITERAL-`, поддерживаются bounded non-synchronizing
  literals до 4096 octets в LOGIN, SEARCH и APPEND. Unit tests проверяют отказ
  до приёма превышающего лимит non-sync payload; сервер закрывает сессию с
  `BYE [TOOBIG]`, чтобы остаток in-flight payload не разобрался как следующая
  команда. `LITERAL+` и MULTIAPPEND не объявляются.
- Linux Rust 1.97 Docker gate: release сборка, strict Clippy, 673 library tests,
  1 CLI test и doc-tests прошли; один внешний Unicode corpus test ignored.
  Независимый STARTTLS acceptance проверил capability до/после TLS, LOGIN,
  SEARCH и APPEND без ожидания continuation; последующий FETCH совпал с точными
  исходными APPEND octets. Python syntax также проверен.
- Fixture `./data/acceptance-imap-literal-minus-20260927` сохранён. Созданный
  контейнер и test image удалены, отсутствие проверено. Litterkeep-приложение не тестировалось; это не
  подтверждает поддержку literals в остальных IMAP production или готовность
  полного RFC 9051 профиля. G17 остаётся ACTIVE.

### 2026-09-27: G17 MULTIAPPEND atomic Store groundwork, PARTIAL

- RFC 3502 требует передавать одно или более сообщений как части APPEND;
  неуспешная пакетная вставка не должна оставлять частичный набор видимым.
  Реализован внутренний Store primitive: сообщения получают упорядоченные UID
  и отдельные immutable blob IDs, а mailbox frames используют один durable
  commit transaction. После reopen либо виден весь batch, либо ни одного его
  сообщения. Регрессионный тест также подтверждает независимые system flags,
  keywords и INTERNALDATE каждого сообщения после recovery.
- Windows Rust 1.97.1: fmt, strict Clippy, 612 library tests, 1 CLI test и
  doc-tests прошли. Linux Rust 1.97 Docker: release build, strict Clippy,
  677 library tests, 1 CLI test и doc-tests прошли; один внешний Unicode corpus
  test ignored. Unit failure injection после первой mailbox frame подтверждает
  пустую видимую папку после recovery. Пустое сообщение отклоняется как APPEND
  cancellation. Созданный test image удалён и отсутствие тега проверено; runtime
  container не создавался.
- Это только storage groundwork: parser, IMAP session framing, APPENDUID UID-set
  serialization и independent wire acceptance ещё не сделаны. MULTIAPPEND не
  объявляется в CAPABILITY; общий G17 остаётся ACTIVE.

### 2026-09-27: G17 RFC 3502 empty APPEND cancellation, scoped PASS

- IMAP APPEND с literal длины 0 теперь завершается tagged `NO APPEND cancelled`
  до передачи записи Store owner-у. Это сохраняет состояние mailbox и позволяет
  использовать пустой literal как cancellation, как определяет RFC 3502.
- Независимый STARTTLS acceptance проверяет `NO`, последующий `NOOP`, пустой
  mailbox после `SELECT`, а затем успешные APPEND/SEARCH/FETCH в той же сессии.
  Проверка расширяет существующий `imap_literal_minus.py`, который остаётся
  меньше 300 строк.
- Linux Rust 1.97 Docker: release build, strict Clippy, 677 library tests,
  1 CLI test и doc-tests прошли; один внешний Unicode corpus test ignored.
  Windows Rust 1.97.1: fmt, strict Clippy, 612 library tests, 1 CLI test и
  doc-tests прошли. Fixture сохранён в
  `./data/acceptance-imap-append-cancel-20260927`; disposable server container и
  оба созданных image удалены, отсутствие проверено.
- Этот узкий результат не завершает APPEND/MULTIAPPEND профиль. Пакетный parser,
  reactor, APPENDUID UID-set и MULTIAPPEND wire acceptance остаются открытыми;
  G17 остаётся ACTIVE.

---

[GOAL.md](../../GOAL.md) · [Навигация по документации](../README.md)
