# Goal ledger, часть 23 из 27

Фрагмент хронологического журнала [GOAL.md](../../GOAL.md): записи 604-635
в исходном порядке файла. Записи отражают состояние на дату записи.

### 2026-09-20: G06 two-session EXPUNGE synchronization checkpoint

- После успешного durable EXPUNGE reactor публикует уже рассчитанные sequence
  numbers всем другим IDLE-сессиям, selected в том же mailbox. Инициатор
  получает собственный completion один раз, поэтому не возникает дублирования
  EXPUNGE или двойного уменьшения EXISTS. Не-IDLE selected session также
  обновляет свой внутренний EXISTS, не получая несвоевременный wire event.
- PASS: Windows `cargo test --all-targets --locked` (101 tests), strict Clippy,
  format и Docker Linux test target (105 tests). Независимый STARTTLS
  `tests/blackbox/imap_idle_expunge.py` открыл
  две сессии, создал три сообщения, удалил два из второй сессии и получил в
  первой IDLE-сессии последовательность `EXPUNGE 1`, `EXPUNGE 1`; DONE и
  повторный SELECT подтвердили ровно одно оставшееся сообщение. Данные остаются
  в bind mount `./data/g06-expunge`.
- G06 остаётся RUNNING: часть extended LIST RETURN/CREATE-SPECIAL-USE, Recent
  и полная синхронизация всех change classes между несколькими сессиями ещё не
  завершены.

### 2026-09-20: G06 LIST RETURN SPECIAL-USE checkpoint

- Parser принимает `LIST "" "*" RETURN (SPECIAL-USE)` как extended форму
  обычного LIST. Она не фильтрует папки, а требует special-use attributes в
  ответах выбранного набора, которые уже берутся из durable enum каталога.
- PASS: Windows 102 unit tests и strict Clippy; независимый STARTTLS клиент
  `tests/blackbox/imap_list_return_special_use.py` получил `OK` и `\Sent`.
- G06 остаётся RUNNING: CREATE-SPECIAL-USE, Recent и остальные change classes
  multi-session синхронизации ещё не завершены.

### 2026-09-20: G06 CREATE-SPECIAL-USE checkpoint

- CREATE `(USE (\\Archive))` проходит typed parser, bounded worker и durable
  folder journal; LIST возвращает сохранённый special-use attribute.
- PASS: 104 Windows tests, strict Clippy, STARTTLS Linux create/list и replay
  `Archive2` после restart с bind mount `./data/g06-expunge`.
- G06 остаётся RUNNING: Recent и полная multi-session синхронизация.

### 2026-09-20: G06 durable IMAP Recent checkpoint

- Добавлен отдельный durable журнал `journal/recent.log`: delivery links
  становятся кандидатами `\Recent` только после общего transaction commit,
  SELECT атомарно получает snapshot и фиксирует claim до wire-success. Поэтому
  `\Recent` не попадает в persistent MessageFlags, не выдаётся второму SELECT
  и не возвращается после restart. COPY, MOVE и EXPUNGE синхронизируют ту же
  projection; incomplete tail журнала обрезается без потери committed delivery.
- SELECT сообщает `RECENT`, FETCH/STORE возвращают session-local `\Recent`, а
  STATUS поддерживает typed `RECENT`. Корреляция нового worker request вынесена
  в отдельный file-level компонент, сохраняя production reactor в лимите
  300 строк без `mod.rs`.
- PASS: Windows `cargo test --all-targets --locked` (107 tests), strict
  Clippy, format, `git diff --check` и audit всех Rust-файлов (не более 300
  строк). Linux release image собран; Docker test target прошёл 111 tests.
  Независимый STARTTLS `tests/blackbox/imap_recent.py` подтвердил durable
  APPEND -> STATUS RECENT -> SELECT/FETCH `\Recent` одной сессией, а его
  `--verify-restart` подтвердил отсутствие повторной выдачи после restart.
  Данные остаются в bind mount `./data/g06-recent-4`, CA: `./data/pki/ca.pem`.
- G06 остаётся RUNNING: полная синхронизация остальных change classes между
  несколькими selected/IDLE сессиями ещё не реализована.

### 2026-09-20: G06 two-session FLAGS synchronization checkpoint

- Успешный durable `STORE` теперь публикует другим IDLE-сессиям того же
  selected mailbox untagged `FETCH (UID ... FLAGS ...)`. Инициатор не получает
  вторую копию completion. `\Recent` кодируется из собственного состояния
  получателя, поэтому session-local marker не становится общим persistent flag.
- PASS: Windows `cargo test --all-targets --locked` (107 tests), strict
  Clippy, format, `git diff --check`, structural audit. Docker Linux test
  target прошёл 111 tests. Независимый STARTTLS
  `tests/blackbox/imap_idle_flags.py` подтвердил, что watcher в IDLE получает
  `\Seen` от writer с `+FLAGS.SILENT`, после чего тот же watcher читает
  durable `\Seen` через UID FETCH. Данные: bind mount `./data/g06-flags-2`.
- G06 остаётся RUNNING: остаются согласование delivery/Recent с уже selected
  сессиями и другие multi-session change classes.

### 2026-09-20: G06 selected-session Recent delivery checkpoint

- После durable APPEND reactor сопоставляет опубликованный UID с каждым уже
  selected mailbox и добавляет его в session-local `\Recent`. Поэтому
  существующая IDLE-сессия сохраняет проверяемый `EXISTS` event и может сразу
  получить `\Recent` через FETCH без записи этого marker в MessageFlags.
- PASS: Windows `cargo test --all-targets --locked` (107 tests), format;
  Linux release image собран. Независимый STARTTLS
  `tests/blackbox/imap_idle_recent.py` подтвердил APPEND в selected mailbox,
  `EXISTS 1` в IDLE и последующий `UID FETCH 1 (FLAGS)` с `\Recent`.
  Данные: bind mount `./data/g06-idle-recent`.
- G06 остаётся RUNNING: ещё нужна полная matrix concurrent change classes и
  явное решение политики `\Recent` для вновь подключающихся selected clients.

### 2026-09-25: G17 Sieve runtime-error outcome checkpoint

- Диагностический контракт и offline-команда `sieve-errors` теперь явно
  сообщают фактически применённый результат `implicit-keep-only`. Он следует
  из атомарности delivery plan: при runtime error частичные Sieve actions не
  публикуются, письмо остаётся только по правилу implicit keep. Store regression
  проверяет durable diagnostic и fallback после restart; CLI regression
  проверяет точную TSV-строку с кодом ошибки и outcome.
- PASS: Rust 1.97 Windows `cargo test --all-targets --locked` (337 tests),
  strict Clippy, `cargo fmt --check`, `git diff --check`. Docker Linux Rust 1.97
  test target: 377 tests, strict Clippy и release build. Независимый
  `tests/blackbox/sieve_runtime_errors.py` через ManageSieve загрузил
  limit/loop scripts, отправил письма SMTP и прочитал их через IMAP. После
  остановки того же Linux сервера `sieve-errors /data bob` прочитал его bind
  mount `./data/g17-sieve-cli-live` и вывел две пары committed diagnostics:
  `redirect-limit` и `redirect-loop`, обе с `implicit-keep-only`. Сценарий
  повторён после обновления клиента для чтения bootstrap credentials. Временный
  `litterkeep-g17-sieve-cli` удалён; `litterkeep-g12-phone` сохранён.
- G17 остаётся RUNNING: RFC 5230 vacation и другие неподдержанные Sieve/MIME
  extension scenarios остаются вне текущего подтверждённого покрытия.

### 2026-09-25: G17 RFC 5230 :mime ManageSieve checkpoint

- Добавлен независимый клиент `tests/blackbox/managesieve_vacation_mime.py`.
  Он проходит STARTTLS/SASL PLAIN и передаёт MIME entity literal-ом в
  CHECKSCRIPT. Корректные 7bit, quoted-printable и Base64 приняты; malformed
  Base64, duplicate Content-Transfer-Encoding и Base64 для multipart/mixed
  отвергнуты. Это проверка собственного ManageSieve сервера, не Litterkeep.
- PASS: Python compile, Rust 1.97.1 Windows `cargo test --all-targets --locked`
  (412 library + 1 binary), strict Clippy, format и diff check. После разнесения
  Sieve Store-кода Docker Linux test target заново собран: 453 library tests,
  1 binary test, doc-tests, strict Clippy и release build. Независимый клиент
  прошёл к актуальному Linux release binary с bind mount
  `./data/g17-sieve-vacation-mime-checkscript`. Так как корневого Dockerfile
  нет, обе стадии собраны с `-f docker/Dockerfile.linux-test`. Временные
  контейнеры и теги образа удалены; `docker ps -a` оставил только ранее
  существовавший `litterkeep-g12-phone`.
- G17 остаётся RUNNING: полный RFC 5228 grammar, все Sieve extensions,
  сторонний MTA и оставшиеся MIME network cases всё ещё требуют покрытия.

### 2026-09-25: G17 RFC 2231 language metadata checkpoint

- Начальная RFC 2231 extended секция теперь сохраняет optional language tag в
  `StructuredValue` и во всех MIME tree entities. Новый `LanguageTag` проверяет
  BCP 47 syntax: normal, extension, private-use и grandfathered формы, ASCII,
  границы subtags и повтор variant/singleton, сохраняя исходный регистр.
  IANA registry membership не проверяется и не заявляется.
- Исправлен допустимый omitted charset: ASCII payload работает с пустыми
  charset/language полями как в одиночном extended parameter, так и в
  continuation. High-bit payload без charset отклоняется без guess-codec.
  Unit regressions проверяют acceptance/rejection и сохранение language в
  nested MIME entity. Network acceptance не запускался.
- В работе; G17 остаётся RUNNING. RFC 2231 tag validity по актуальной IANA
  registry и прочие SMTP/IMAP/POP3/MIME/Sieve пробелы не закрыты.

### 2026-09-25: G17 RFC 2231 encoded-word language checkpoint

- RFC 2231 §5 `charset*language` расширение encoded-word теперь разбирается в
  отдельный `DecodedWord`: charset декодирует текст, optional BCP 47 tag
  сохраняется как typed metadata. Старые `decode`, `decode_header` и
  `decode_phrase` сохраняют text-only contracts. Неверный suffix остаётся raw
  в header projection, чтобы повреждённое слово не скрывало письмо.
- PASS: Rust 1.97.1 Windows `cargo test --all-targets --locked` (419 library
  tests + 1 binary test), strict Clippy, `cargo fmt --check` и `git diff --check`.
  Linux Docker test target: 460 library tests, 1 binary test, doc-tests,
  strict Clippy и release build. Сетевой acceptance не запускался, так как
  language metadata не меняет существующие text projections.
- G17 остаётся RUNNING: IANA registry validity и остальные RFC gaps не закрыты.

### 2026-09-25: G14 BODYSTRUCTURE disposition checkpoint

- MIME tree сохраняет единственное корректное Content-Disposition в typed
  модели. Расширение BODYSTRUCTURE выдаёт RFC 2183 disposition token и
  нормализованные параметры, включая RFC 2231 filename, в разных extension
  slots leaf, multipart и message/rfc822. Network comparison BODY labels на
  том этапе не выполнялся.
- Некорректное или повторное optional поле не ломает доступность письма и не
  попадает в структуру; исходный заголовок остаётся в raw MIME headers.
- Последующая проверка wiring выявила общий encoder для `BODY` и
  `BODYSTRUCTURE`; добавленные extensions могли утечь в basic `BODY`. Профили
  разведены и отдельно проверены следующим checkpoint ниже.
- PASS: Rust 1.97.1 Windows `cargo test --all-targets --locked` (427 library
  tests + 1 binary test), strict Clippy, `cargo fmt --check`, `git diff --check`
  и аудит лимита в 300 строк. Linux Docker test target: 467 library tests,
  1 binary test, doc-tests, strict Clippy и release build. Сетевой acceptance
  не запускался. Content-Language и Content-Location остаются незакрытыми
  RFC 9051 fields.
- G14 остаётся RUNNING: полный IMAP4rev2 grammar и расширенные BODYSTRUCTURE
  language/location поля ещё не подтверждены.

### 2026-09-25: G14 BODYSTRUCTURE language and location checkpoint

- MIME entity теперь сохраняет единственное Content-Language поле как список
  структурно проверенных BCP 47 tags и единственное Content-Location как
  непустой unfolded текст. URI grammar и registry membership не проверяются;
  percent-encoded URI не преобразуется.
- BODYSTRUCTURE сериализует Content-Disposition, language list и location в
  RFC 9051 порядке с нужными NIL placeholders. Basic BODY и extended
  BODYSTRUCTURE теперь выбирают разные typed profiles; regression подтверждает,
  что MIME extensions не попадают в BODY.
- PASS: Rust 1.97.1 Windows `cargo test --all-targets --locked` (436 library
  tests + 1 binary test), strict Clippy, `cargo fmt --check` и `git diff --check`.
  Linux Docker Rust 1.97 test target: 477 library tests, 1 binary test,
  doc-tests, strict Clippy и release build. Независимый Python `imaplib`
  STARTTLS-клиент подтвердил разные wire-проекции `BODY`/`BODYSTRUCTURE`,
  language, location и RFC 2231 filename. Временный runtime/test контейнеры и
  image tags удалены; `litterkeep-g12-phone` сохранён. Content-ID и
  Content-Description basic fields и прочие RFC gaps остаются открытыми.
- G14 остаётся RUNNING: этот unit-only checkpoint не закрывает полный IMAP4rev2
  grammar или все MIME body fields.

### 2026-09-26: G17 RFC 9051 APPEND date-time checkpoint

- Parser сохраняет синтаксическую форму необязательного INTERNALDATE: RFC
  `date-time` принимается только как quoted-string. Дата-подобный atom
  отклоняется до literal continuation; корректная quoted-дата с literal
  разбирается типизированно.
- Добавлены parser regressions на некавыченную дату, корректную quoted-дату и
  лишний аргумент после literal marker. Независимый STARTTLS acceptance
  проверяет отказ до continuation и успешное завершение с пустым APPEND.
- G17/G14 остаются RUNNING: остальные пробелы APPEND, IMAP4rev2 и другие
  протоколы не закрыты.

### 2026-09-26: G17 RFC 5322 obsolete Content-ID quoted-word checkpoint

- Разбор `Content-ID` вынесен в отдельную предметную область. Obsolete
  `local-part = word *("." word)` теперь принимает atom и quoted-string
  segments, не считая точки внутри кавычек разделителями; CFWS нормализуется
  только на границах words. Управляющие octets и некорректные quoted-pairs
  отвергаются.
- Unit cases проверяют quoted words с точками и по обе стороны от atom.
  Независимый STARTTLS acceptance проверяет их wire-проекции в `BODY` и
  `BODYSTRUCTURE`. Реализация остаётся ограниченной корректными printable
  формами, не заявляет obsolete control-character compatibility.
- Обновлены RFC coverage и acceptance T86. Остальная MIME, IMAP4rev2 и
  межпротокольная совместимость продолжают оставаться открытыми.

### 2026-09-26: G17 RFC 5322 quoted-word CFWS wire checkpoint

- Проверены комментарии RFC 5322 CFWS вокруг quoted/atom words и dot
  separators внутри obsolete Content-ID local-part. Удаление comments не
  меняет quoted-string; wire projection оставляет только семантические слова.
- Unit regression и независимый IMAP STARTTLS APPEND/FETCH проверяют
  нормализованный Content-ID в BODY и BODYSTRUCTURE. Запись acceptance T87;
  полная MIME и IMAP4rev2 грамматика остаются открытыми.

### 2026-09-26: G17 RFC 5322 bare-CR header checkpoint

- MIME header-block parser теперь отвергает одиночный CR внутри обычной строки
  поля и folded continuation; корректное CRLF + WSP unfolding сохранено.
- Unit regressions подтверждают оба отказа и прежнюю проверку CRLF framing.
  Socket acceptance не запускался, поэтому отмечен только parser-level
  результат. Полный RFC 5322 и MIME профили остаются открытыми.

### 2026-09-26: G17 RFC 5322 extension field-name checkpoint

- MIME header parser расширен до `ftext = %d33-57 / %d59-126`, включая
  пунктуацию допустимых extension names кроме `:`. Сохранена ранее проверенная
  нормализация завершающего WSP перед двоеточием; внутренний SP, CTL и high-bit
  octets в field-name отвергаются.
- Unit regressions покрывают punctuation и отрицательные octets. Socket
  acceptance не запускался; подтверждён только parser-level результат.

### 2026-09-26: G17 RFC 5322 extension field-name wire checkpoint

- Независимый IMAP STARTTLS клиент выполнил APPEND с легальным punctuation
  extension field, дождался BODYSTRUCTURE parsing и сравнил RFC822 FETCH с
  исходным буфером. Все байты совпали. Acceptance T88; Litterkeep app не
  проверялось.

### 2026-09-26: G17 SMTPUTF8 coverage correction

- T84 уточнён по сохранённым forced-extension Linux runtime evidence: Unicode
  local-part, account persistence и MIME bytes были проверены end-to-end, но
  этот клиент намеренно использовал SMTPUTF8, отсутствовавший в EHLO. Статус
  остаётся PARTIAL: сервер не заявляет полную RFC 6531 interoperability, в
  частности не поддерживает IDNA U-label domains.

### 2026-09-26: G17 RFC 5322 obsolete Content-ID CFWS checkpoint

- MIME `Content-ID` теперь принимает RFC 5322 `obs-id-left`/`obs-id-right`
  CFWS вокруг dot-separated atoms, удаляет comments и схлопывает whitespace
  вокруг точек, не меняя семантический идентификатор. Другие obsolete формы
  по-прежнему не заявляются. Норма: [RFC 5322 §4.5.4](https://www.rfc-editor.org/rfc/rfc5322.html#section-4.5.4).
- Unit regressions проверяют comments и SP/HTAB между dot-separated atoms.
  Независимый STARTTLS `imaplib` acceptance передаёт obsolete форму через
  APPEND и сравнивает нормализованный ID в обоих `BODY` и `BODYSTRUCTURE`.
- Обновлены protocol coverage и запись acceptance T85. Ранее оставшаяся в G14
  заметка об отсутствующих Content-ID/Description была устаревшей: basic fields
  уже подтверждены checkpoint-ом T61; теперь закрыта ещё одна форма RFC 5322.
  Полная MIME и IMAP4rev2 грамматика остаются незакрытыми.

### 2026-09-26: G17 MIME structured WSP metadata checkpoint

- В `Content-Language` и `Content-Location` внешнее удаление пробелов теперь
  ограничено RFC WSP (SP/HTAB); Unicode NBSP не принимается как CFWS. В
  unstructured `Content-Description` Unicode-пробелы остаются данными. Норма:
  RFC 5322 WSP, RFC 3282 CFWS и RFC 6532 UTF-8 `text`.
- Сначала regressions воспроизвели ошибочное принятие/удаление NBSP, затем
  прошли 13 тестов metadata. Полный Windows `cargo test --locked`: 572 library
  и 1 binary test. Linux Docker release build, strict Clippy и test gate прошли:
  623 library, 1 binary и doc-tests. Независимый STARTTLS Python `imaplib`
  проверил шесть APPEND/FETCH сообщений, BODYSTRUCTURE projection и точное
  совпадение RFC822 literal bytes. Это не проверка Litterkeep.
- Контейнер `litterkeep-mime-wsp-runtime` и образы
  `litterkeep-mime-wsp-runtime:20260926`, `litterkeep-mime-wsp-check:20260926`
  удалены и их отсутствие подтверждено; аккаунты и PKI сохранены в
  `./data/g17-mime-ascii-wsp`. G17 остаётся RUNNING: полная MIME-грамматика и
  остальные протоколы ещё не закрыты.

### 2026-09-26: G17 RFC 6532 UTF-8 phrase whitespace checkpoint

- RFC 2047 phrase tokenization и RFC 5322 address display-name normalization
  больше не классифицируют Unicode NBSP как CFWS: разделителями являются
  только SP/HTAB, а NBSP сохраняется как UTF-8 phrase data.
- Две регрессии сначала воспроизвели изменение `Alice North` на `Alice North`.
  После исправления Windows полный `cargo test --locked` прошёл: 574 library,
  1 binary и doc-tests; fmt и strict Clippy прошли. Linux Docker release build,
  strict Clippy и test gate прошли: 625 library, 1 binary и doc-tests.
  Независимый STARTTLS `imaplib` APPEND/FETCH ENVELOPE подтвердил точное UTF-8
  NBSP display-name. Acceptance T101; Litterkeep app не проверялось.
- Контейнер `litterkeep-rfc6532-phrase-wsp` и образы
  `litterkeep-rfc6532-phrase-wsp-runtime:20260926`,
  `litterkeep-rfc6532-phrase-wsp-check:20260926` удалены и их отсутствие
  проверено. Аккаунты и PKI сохранены в `./data/g17-rfc6532-phrase-wsp`.
  G17 остаётся RUNNING: остальные internationalized address forms, MIME
  grammar и протокольные пробелы требуют отдельных проверенных этапов.

### 2026-09-26: G17 RFC 5321 SMTP ASCII command-string checkpoint

- `HELP`/`NOOP` optional строки больше не очищают Unicode whitespace через
  `str::trim`. После удаления только ASCII SP аргументы проверяются на
  printable ASCII; Unicode bytes не превращают ошибочный аргумент в
  отсутствующий optional value. VRFY/EXPN используют отдельную RFC 6531 String
  grammar и допускают UTF-8 query, как подтверждено позже в T158.
- Регрессия до изменения воспроизвела принятие `VRFY NBSP alice`. Windows
  `cargo test --locked`: 575 library + 1 binary; fmt и strict Clippy прошли.
  Linux Docker release build, strict Clippy и test gate: 626 library + 1 binary
  и doc-tests. Независимый raw-TCP клиент проверил HELP/NOOP с NBSP
  (501), затем NOOP (250) и QUIT (221) в той же сессии. Acceptance T102.
- Контейнер `litterkeep-smtp-ascii-string-wsp` и образы
  `litterkeep-smtp-ascii-string-wsp-runtime:20260926`,
  `litterkeep-smtp-ascii-string-wsp-check:20260926` удалены; отсутствие
  проверено после acceptance. TLS/accounts сохранены в
  `./data/g17-smtp-ascii-string-wsp`. Сервер не рекламирует SMTPUTF8 и не
  возвращает UTF-8 VRFY identity; G17 остаётся RUNNING.

### 2026-09-26: G17 RFC 5322 Date header WSP in IMAP SENT search

- `SENTBEFORE`, `SENTON` и `SENTSINCE` читают RFC 5322 `Date` header. Внешние
  и weekday whitespace сокращения ограничены RFC WSP (SP/HTAB); NBSP больше не
  превращает невалидное значение в поисково-валидную дату.
- Новая регрессия до изменения приняла leading NBSP. После фикса Windows
  `cargo test --locked` прошёл: 576 library + 1 binary и doc-tests; fmt и strict
  Clippy прошли. Linux Docker release build, strict Clippy и тесты: 627 library
  + 1 binary и doc-tests. Независимый IMAP STARTTLS `imaplib` APPEND/SEARCH
  проверил пять Date-вариантов; `SENTON 2-Feb-2026` вернул только сообщение с
  валидной датой. Acceptance T103.
- Runtime `litterkeep-imap-sent-date-wsp` и образы
  `litterkeep-imap-sent-date-wsp-runtime:20260926`,
  `litterkeep-imap-sent-date-wsp-check:20260926` удалены после теста, отсутствие
  проверено. Аккаунты и PKI хранятся в
  `./data/g17-imap-sent-date-wsp`. Поддержка obsolete Date syntax остаётся
  частичной, G17 остаётся RUNNING.

### 2026-09-26: G17 RFC 3834 Auto-Submitted whitespace guard

- `Auto-Submitted` больше не использует Unicode-aware trim при сравнении
  keyword `no`: только RFC WSP SP/HTAB может быть внешним whitespace. Malformed
  NBSP не отключает suppression и не открывает путь для vacation loop.
- Новая регрессия до изменения разрешала ответ на leading NBSP `no`; после
  фикса SP/HTAB `no` остаётся разрешённым значением. Windows suite: 577 library
  + 1 binary, doc-tests, fmt и strict Clippy. Linux Docker release build,
  strict Clippy и test suite: 628 library + 1 binary и doc-tests. Проверка
  unit-only; Sieve runtime acceptance не выполнялся. Acceptance T104.
- Тестовый образ `litterkeep-sieve-autosubmitted-wsp-check:20260926` удалён
  после gate, его отсутствие проверено; отдельный runtime контейнер не запускался.
  Stage path: `./data/g17-sieve-autosubmitted-wsp`. RFC 3834 comments и optional
  parameter-list parsing остаются частично поддержанными, G17 RUNNING.

### 2026-09-26: G17 RFC 3834 Auto-Submitted CFWS and parameters

- `Auto-Submitted` выделен в отдельный typed parser. Он удаляет RFC 5322 CFWS
  comments вне quoted-string, разбирает RFC 2045 token/quoted-string параметры,
  распознаёт `no`, `auto-generated`, `auto-replied` и extension keyword. Только
  ровно одно синтаксически корректное поле со значением `no` разрешает vacation;
  invalid значение и повторы подавляют ответ.
- Unit-регрессии до исправления показали подавление валидного `no` с comments
  и parameters, а также разрешение ответа при двух повторных `no`. После фикса
  тесты проходят. Windows полный suite: 579 library + 1 binary, doc-tests,
  fmt и strict Clippy; Linux Docker Rust 1.97 release build, strict Clippy и
  suite: 630 library + 1 binary и doc-tests. Проверка parser unit-only,
  отдельный vacation runtime acceptance не выполнялся. Acceptance T105.
- Disposable test image удалён после gate, отсутствие проверено; runtime-контейнер
  не запускался. Data stage `./data/g17-sieve-autosubmitted-wsp`.
  G17 остаётся RUNNING.

### 2026-09-26: G17 current IMAP UTF-8 standard gap audit

- Перепроверена граница IMAP internationalization по актуальному RFC 9755
  (2025), который заменил RFC 6855 и расширяет IMAP4rev1, но не IMAP4rev2.
  `imap-profile.md` теперь перечисляет фактическое состояние и отдельные
  acceptance gates для capability/ENABLE state, UTF-8 quoted strings, mailbox
  names и responses, APPEND, SEARCH charset, authentication и message/global.
- CAPABILITY не рекламирует `UTF8=ACCEPT`; наличие capability в parser enum и
  пустой ENABLE response не являются реализацией extension. Runtime acceptance
  не запускался и PASS не выставлялся. Следующий IMAP этап должен реализовать
  состояние и wire семантику до объявления capability. G17 остаётся RUNNING.

### 2026-09-26: G17 Auto-Submitted wire acceptance

- `tests/blackbox/sieve_autosubmitted_wire.py` использует отдельную data stage
  `./data/g17-sieve-autosubmitted-wire-final` и независимые ManageSieve TLS,
  SMTP, IMAP и SMTP peer реализации. Восемь SMTP доставок прошли через активный
  vacation script; IMAP прочитал все восемь исходников, peer принял ровно два
  ответа на RFC 3834 `no` с корректными comments/parameters и сверил
  `MAIL FROM:<>` и destinations. Automated, extension, malformed, duplicate и
  NBSP значения подавлены. Acceptance T106.
- Клиент принудительно передал `SMTPUTF8` для всех входных писем, хотя сервер
  capability не рекламирует. Acceptance доказывает Sieve policy и queue runtime
  behavior, но не объявленную SMTPUTF8 interoperability. Первая harness-попытка
  ошибочно запускала queue-drain со вторым Store writer-ом и получила writer
  lock; её stage `./data/g17-sieve-autosubmitted-wire` сохранена и не засчитана.
  Финальный сценарий прошёл через штатный outbound scheduler. Disposable Linux
  image и runtime container удаляются после gate; data/PKI stage сохраняется.
  G17 остаётся RUNNING.

### 2026-09-26: G17 RFC 9755 quoted-string lexer foundation

- Добавлен типизированный `StringMode`: legacy режим остаётся default и
  отвергает high-bit quoted-string; отдельный RFC 9755 режим допускает валидные
  UTF-8 scalars только внутри quoted-string, не расширяя ASCII atom. Unicode
  controls отвергаются. Helper пока не подключён к session ENABLE state,
  capability не рекламируется, runtime acceptance отсутствует; это PARTIAL,
  не реализация `UTF8=ACCEPT`. Acceptance T107.
- Windows `cargo test --locked`: 581 library + 1 binary, doc-tests, fmt и strict
  Clippy прошли. Linux Docker Rust 1.97 release build, strict Clippy и полный
  test target: 632 library + 1 binary и doc-tests. Disposable test image удалён
  после gate; runtime container не запускался. Следующие обязательные связки: ENABLE/session, mailbox
  input/output, APPEND header policy и SEARCH charset. G17 остаётся RUNNING.

### 2026-09-26: G17 RFC 9755 conformance wording audit

- По первичному RFC 9755 уточнены нормативные силы рекомендаций для UTF-8
  mailbox names и SEARCH CHARSET, обязательства APPEND при реализованном
  extension, а также исключённое множество Unicode mailbox controls.
- `UTF8=ONLY` выделен в самостоятельную неподдержанную строку acceptance:
  он подразумевает `UTF8=ACCEPT`, но добавляет обязательный legacy rejection
  profile. CAPABILITY не изменена; сеточной реализации или PASS нет.
- Проверено `git diff --check`; это аудит документации, не основание менять
  тестовые счётчики или статус G17.

### 2026-09-26: G17 UTF-8 mailbox validation foundation

- Добавлен типизированный validator mailbox name для точных исключений RFC
  9755: C0, DEL, C1, U+2028 и U+2029; начальный BOM отклоняется по RFC 5198.
  Три unit-теста подтверждают отказ и сохранение разрешённой исходной строки.
- Validator не подключён к IMAP wire/session, не выполняет NFC normalization
  и не проверяет Unicode assigned-version; `UTF8=ACCEPT` остаётся скрытым,
  acceptance T108 имеет PARTIAL, runtime acceptance не заявляется.
- Windows: 584 library + 1 binary tests, doc-tests, fmt и strict Clippy прошли.
  Linux Docker Rust 1.97 release build, strict Clippy, 635 library + 1 binary
  tests и doc-tests прошли. Временный image удалён; matching containers не было.

### 2026-09-26: G17 RFC 9755 SELECT parser foundation

- Добавлен явный parser entry point с `StringMode`; SELECT/EXAMINE декодируют
  quoted UTF-8 mailbox names через RFC 9755 validator только в `Utf8Accept`.
  Обычный parser остаётся legacy modified UTF-7, что проверяют два новых теста.
- Reactor/session ENABLE не переключены, остальные mailbox commands и mailbox
  response encoding не подключены. Capability остаётся скрытой; T109 PARTIAL,
  runtime acceptance отсутствует. Следующая связка должна охватить весь mailbox
  command set, LIST/NAMESPACE output и только затем session state.
- Windows: 586 library + 1 binary tests, doc-tests, fmt и strict Clippy прошли.
  Linux Docker Rust 1.97 release build, strict Clippy, 637 library + 1 binary
  tests и doc-tests прошли. Временный image удалён; matching containers не было.

---

[GOAL.md](../../GOAL.md) · [Навигация по документации](../README.md)
