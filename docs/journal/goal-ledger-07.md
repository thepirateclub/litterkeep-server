# Goal ledger, часть 7 из 27

Фрагмент хронологического журнала [GOAL.md](../../GOAL.md): записи 156-187
в исходном порядке файла. Записи отражают состояние на дату записи.

### 2026-09-27: G18 ManageSieve UNAUTHENTICATE state reset, scoped PASS T249

- Реализована рекомендованная RFC 5804 `UNAUTHENTICATE` extension: capability
  объявляется в обоих состояниях, команда разрешена только после auth и
  возвращает capabilities без `OWNER`. Сессия и отдельный account context
  reactor-а очищаются, TLS сохраняется; после reset принимается новый AUTH.
- Unit-тест проверяет FSM, command denial без owner, сохранение SASL PLAIN/TLS
  контекста и повторную authentication. `tests/blackbox/managesieve_starttls_capabilities.py`
  прошёл против Linux STARTTLS server: auth, UNAUTHENTICATE, capability refresh,
  отказ LISTSCRIPTS, explicit CAPABILITY без owner, повторный auth.
  Windows Rust 1.97.1: fmt, strict Clippy, 797 library + 1 CLI прошли;
  3 fixture-dependent tests ignored. Linux Docker Rust 1.97.1: 881 library
  + 1 CLI прошли, 3 ignored; независимый TLS black-box сценарий прошёл.
  Контейнер с `--rm` остановлен, созданный Python bytecode удалён; базовый
  образ Rust сохранён.

### 2026-09-27: G18 ManageSieve VERSION 1.0 mandatory capability, scoped PASS T248

- Общий capability builder теперь всегда рекламирует `VERSION "1.0"` вместе с
  `IMPLEMENTATION` и `SIEVE`, включая начальный и post-auth capability block.
  Исправлена также ожидаемая в существующем независимом TLS тесте строка SIEVE,
  чтобы она совпадала с фактически рекламируемой `vacation-seconds` extension.
- Unit cases проверяют VERSION после greeting и в implicit-TLS greeting.
  Независимые Linux socket tests проверяют VERSION в открытом greeting; общий
  TLS-transition peer проверяет VERSION в greeting, после STARTTLS, после
  AUTHENTICATE и при явном CAPABILITY. Windows Rust 1.97.1: fmt, strict Clippy,
  796 library + 1 CLI прошли; 3 fixture-dependent tests ignored. Linux Docker
  Rust 1.97.1: 880 library + 1 CLI прошли, 3 ignored; оба независимых
  ManageSieve socket acceptance прошли. Контейнеры одноразовые и удалены.

### 2026-09-27: G18 ManageSieve SETACTIVE required argument and deactivation, scoped PASS T247

- `SETACTIVE` теперь требует аргумент по RFC 5804 §2.8. Переданная пустая
  строка `""` преобразуется в `None`, то есть в команду отключения активного
  скрипта; отсутствующий параметр и лишние аргументы parser отвергает.
- Unit cases проверяют отсутствующее, пустое, обычное имя и лишний параметр.
  Независимый black-box сценарий также проверяет wire-отказ для команды без
  параметра; проверка отключения реально активного script через
  аутентифицированный Store path пока не выполнена. Windows Rust 1.97.1:
  fmt, strict Clippy, 796 library + 1 CLI прошли; 3 fixture-dependent tests
  ignored. Linux Docker Rust 1.97.1: 880 library + 1 CLI прошли, 3 ignored;
  independent NOOP/SETACTIVE parser wire scenario прошёл. Оба контейнера
  одноразовые и удалены после проверок.

### 2026-09-27: G18 ManageSieve NOOP pre-auth and TAG response, scoped PASS T246

- ManageSieve теперь принимает `NOOP` в неаутентифицированном состоянии,
  принимает необязательный quoted-string tag и возвращает его в response code
  `(TAG "...")`, экранируя кавычки и обратную косую черту. Без tag прежняя
  строка ответа сохранена. Неизвестные дополнительные аргументы отвергаются.
- Unit tests проверяют синтаксис, escaping и оба состояния протокола.
  Независимый `tests/blackbox/managesieve_noop_tag.py` прошёл на Linux Rust
  1.97.1 against живой STARTTLS listener: pre-auth NOOP без tag, обычный tag,
  escaping, LOGOUT. Контейнер был `--rm`; данные теста оставлены в отдельной
  `./data/g43-managesieve-noop`. SCRAM-SHA-1 по RFC 5804 §2.1 не реализован и
  остаётся явным обязательным пробелом; эта работа его не закрывает. Windows:
  fmt, strict Clippy, 796 library + 1 CLI прошли; 3 fixture-dependent tests
  ignored. Linux Docker: 880 library + 1 CLI прошли; 3 ignored.

### 2026-09-27: G18 graceful SMTP pool shutdown, scoped PASS T245

- Исходящий SMTP worker теперь явно закрывает свои idle plaintext/implicit-TLS
  sessions командой `QUIT` при shutdown; штатный `Drop` не выполняет сетевой I/O.
  Завершение пробует закрыть остальные sessions даже после ошибки одной сессии,
  освобождает учётные слоты и возвращает ошибку вызывающему owner. Drain очереди,
  service и reactor сохраняют ошибки shutdown, не пропуская освобождение задач
  и storage.
- Peer-тесты проверяют QUIT/221 при shutdown пулов, worker, outbound service и
  plaintext/TLS scheduler; повторное использование между транзакциями остаётся
  без промежуточного QUIT. Windows Rust 1.97.1: fmt, strict Clippy, 795 library
  + 1 CLI прошли; 3 fixture-dependent теста ignored. Linux Rust 1.97:
  879 library + 1 CLI прошли, 3 ignored. Контейнер запущен с `--rm`, образ не
  собирался, отдельные образы/контейнеры не оставлены.
- Проверен путь штатного shutdown с успешными ответами peer. Ошибки QUIT на
  нескольких idle connections и внешний MTA interoperability остаются отдельно
  непроверенными.

### 2026-09-27: G18 outbound SMTP QUIT semantics for plaintext and implicit TLS, scoped PASS T244

- Исправлен standalone implicit-TLS `deliver`: после завершённого SMTP результата
  отправляется `QUIT` и ожидается ответ с command timeout, кроме канала, который
  peer уже закрыл через `421`. Plaintext one-shot путь также теперь отправляет
  QUIT после прочитанного SMTP-level 4xx/5xx; pooled TLS соединения не получают
  QUIT между повторно используемыми транзакциями.
- TLS peer-тесты проверяют `QUIT/221`, timeout на реальном TLS socket после
  100-ms тестового command timeout при сохранении предыдущего `Delivered`, а
  также отсутствие лишнего QUIT при reuse pool. Plaintext wire-тесты проверяют
  QUIT после 450/550 ответов. Windows Rust 1.97.1: fmt, strict Clippy, 795
  library + 1 CLI прошли; 3 fixture-dependent теста ignored. Linux Rust 1.97:
  879 library + 1 CLI прошли, 3 ignored; контейнер удалён через `--rm`.
- Это локальные peers, не внешний MTA. Нормативные 5-минутные задержки на
  wall clock не запускались; явное graceful завершение пула добавлено в T245.

### 2026-09-27: G18 outbound SMTP QUIT response timeout, scoped PASS T243

- Добавлен локальный plaintext TCP peer: он принимает DATA, отвечает `250`,
  читает `QUIT` и не отправляет `221`. Клиент завершает ожидание по короткому
  100-ms command timeout; подтверждённый ранее результат доставки остаётся
  `Delivered`. Peer проверяет закрытие соединения после возврата клиента.
- Windows Rust 1.97.1: fmt, strict Clippy, 794 library + 1 CLI прошли;
  3 fixture-dependent теста ignored. Linux Rust 1.97: новый socket-тест прошёл
  отдельно в одноразовом контейнере с `--rm`.
- T244 добавил implicit-TLS QUIT peer и применяет graceful завершение к
  plaintext SMTP-level rejection; нормативный wall-clock timeout не проверялся.

### 2026-09-27: G18 outbound BDAT socket timeout phase verification, scoped PASS T242

- К предыдущему изменению добавлены два локальных TCP peer-сценария с короткими
  overrides: промежуточный BDAT без ACK обрывается через 100 ms, а delayed
  BDAT LAST успешно получает ACK через 250 ms при 700-ms termination timeout.
  Тем самым проверено socket-level применение разных timeout в plaintext
  transport; TLS transport проходит общие сборку и тесты, но отдельный TLS
  peer-сценарий здесь не запускался.
- Windows Rust 1.97.1: fmt, strict Clippy, 793 library + 1 CLI прошли;
  3 fixture-dependent теста ignored. Linux Rust 1.97: оба socket-теста прошли
  в контейнере с `--rm`; полные Linux тесты для предыдущей версии production
  изменения прошли как 875 library + 1 CLI, 3 ignored.
- Это не проверка нормативных минут wall-clock задержки, QUIT timeout или
  интеграции с внешним MTA.

### 2026-09-27: G18 outbound SMTP per-chunk BDAT response timers, scoped PASS T241

- Разделены ожидания ответов на промежуточный `BDAT` и `BDAT LAST`: первый
  использует 300-секундный command timeout, последний 600-секундный
  DATA-termination timeout. Лимит записи каждого чанка остался 180 секунд.
  Plain TCP и implicit TLS устанавливают read timeout отдельно перед каждым
  чанком; маркер LAST передаётся из chunk iterator в транспорт.
- Добавлены unit checks выбора фазового интервала и последовательности маркеров.
  Windows Rust 1.97.1: fmt, strict Clippy, 791 library + 1 CLI прошли;
  3 fixture-dependent теста ignored. Linux Rust 1.97: 875 library + 1 CLI
  прошли, 3 ignored. Контейнер удалён через `--rm`.
- Отдельный короткий socket-level peer-тест добавлен в T242. Нормативные
  минуты wall-clock ожидания и внешний MTA по-прежнему не проверялись.

### 2026-09-27: G17 RFC 2231 duplicate and continuation rejection vectors, scoped PASS T240

- Добавлен corpus для повторных MIME параметров, повторных continuation
  индексов, разрывов и продолжения без начального сегмента. Он фиксирует
  строгую политику отказа парсера; production behavior не менялся.
- Windows Rust 1.97.1: fmt, strict Clippy, 790 library + 1 CLI прошли;
  3 fixture-dependent теста ignored. Linux Rust 1.97: все 21 тест параметров
  прошли. Контейнер запускался с `--rm`, постоянный образ не создавался.
- Это unit coverage MIME parameter parsing, не независимая клиентская
  совместимость и не полное подтверждение RFC 2231.

### 2026-09-27: G17 MIME quoted-printable encoder escape-path completion, scoped PASS T239

- Закрыт оставшийся одиночный CR/LF путь: он теперь использует тот же
  фиксированный трёхбайтовый стековый `=HH` token, без временного `String`.
- Проверены fmt, строгий Clippy и полный набор Windows Rust 1.97.1: 789
  library + 1 CLI тест прошли, 3 fixture-dependent теста ignored. Целевые
  encoder-тесты: 4 прошли. Linux Rust 1.97 в одноразовом Docker-контейнере:
  873 library + 1 CLI прошли, 3 ignored; контейнер удалён через `--rm`.
- Этот узкий результат не подтверждает полную RFC 2045 conformance или
  внешнюю совместимость.

### 2026-09-27: G17 MIME quoted-printable encoder octet matrix and allocation path, scoped PASS T238

- Vacation QP encoder no longer builds a temporary formatted heap string for
  each escaped octet; it constructs `=HH` using a fixed 3-byte stack token.
- New tests verify the independently expected wire form for each of 256 octets,
  byte-exact decoder round-trip, hard CRLF versus isolated CR/LF, combined
  full-range folding and the 76-octet line bound. Production dependencies do
  not change.
- Windows Rust 1.97.1: fmt, strict Clippy, 789 library + 1 CLI passed; 3
  fixture-dependent tests ignored. Linux Rust 1.97 container: 873 library + 1
  CLI passed, 3 ignored. The targeted encoder tests passed all four cases.
  Container used `--rm`; no persistent image was built.
- This does not prove external MTA or client interoperability, nor full RFC
  2045 conformance.

### 2026-09-27: G17 MIME quoted-printable complete octet mapping, scoped PASS T237

- RFC 2045 §6.7 unit coverage now iterates all 256 octet values encoded as
  uppercase `=HH` and robust lowercase `=hh`; all 93 printable safe literal
  ASCII octets from ranges 33..60 and 62..126 are also checked.
- Only decoder mapping coverage was expanded; production code is unchanged.
  Targeted QP suite passed 6 tests. Windows Rust 1.97.1 fmt, strict Clippy,
  786 library + 1 CLI passed with 3 fixture-dependent tests ignored. Linux
  Rust 1.97 container: 870 library + 1 CLI passed, 3 ignored. Container ran
  with `--rm`; no persistent image was built.
- This is not complete QP line-length, transport-padding, malformed-input,
  encoder conformance, MIME interoperability, or RFC 2045 conformance.

### 2026-09-27: G17 IDNA2008 strict overlap against Unicode 17 IdnaTestV2, scoped PASS T236

- Сохранён официальный Unicode 17 `IdnaTestV2.txt` в
  `./data/g41-idna-v2/IdnaTestV2.txt`; SHA-256
  `BEB5D0BE20E896189B03209A82FDC34F06351502BBD4B8E2523583FC2954D9CF`.
- Ignored oracle test сверяет только строгий cross-profile overlap: NFC,
  RFC 5892 PVALID, пустые nontransitional ToUnicode/ToASCII статусы и ASCII
  результат. Для входных A-label свойства проверяются по decoded U-label.
  Пройдено 172 записи; две строки с surrogate code units явно пропущены.
- Это не полная UTS #46 проверка и не полный IDNA2008 corpus: mapping,
  transitional processing, CONTEXT rules и оставшиеся строки не засчитываются.
  Windows Rust 1.97.1: fmt, strict Clippy, 784 library + 1 CLI прошли, 3
  ignored; targeted ignored oracle прошёл. Linux Rust 1.97 container:
  868 library + 1 CLI прошли, 3 ignored; тот же targeted oracle сверил 172
  строки и пропустил 2 non-scalar строки. Контейнер автоматически удалён через
  `--rm`; persistent image для этого этапа не создавался.

### 2026-09-27: G17 RFC 3492 §7.1 complete sample set, scoped PASS T235

- Punycode unit test now verifies all 19 official RFC 3492 §7.1 sample strings
  in both encode and decode directions. Russian sample I uses the corrected
  spelling from RFC Editor Erratum 3026; pure-ASCII sample S checks Bootstring,
  not IDNA label acceptance. Production codec required no changes.
- Fixed contradictory Unicode documentation: SMTP U-label and SMTPUTF8 are
  connected in the incoming local route path, while the complete IDNA label /
  domain conformance corpus and remote MX delivery remain unverified.
- Rust 1.97.1 Windows: `cargo fmt --check`, strict Clippy, 784 library + 1 CLI
  tests passed; 2 fixture-dependent corpus tests ignored. Linux Docker Rust
  1.97: release build passed; Clippy component download stalled, so that build
  was stopped and its temporary image/container absence verified. A separate
  disposable `rust:1.97-bookworm` container ran `cargo test --locked`: 868
  library + 1 CLI passed, 2 fixture-dependent tests ignored; `--rm` removed
  the container. Linux Clippy is not verified for this stage.
- This is RFC sample-vector coverage, not a complete Punycode or IDNA
  conformance suite, no DNS MX test, and no Litterkeep application test.

### 2026-09-27: G17 RFC 5892 Unicode 17 Derived Property corpus, scoped PASS T234

- Добавлен отдельный ignored Rust oracle test, который читает официальный
  Unicode 17 `Idna2008.txt`, проверяет непрерывное покрытие U+0000..U+10FFFF и
  сравнивает классификацию каждого Unicode scalar с production lookup.
- Все 1,112,064 scalar values совпали, включая PVALID, CONTEXTJ, CONTEXTO и
  общий disallowed/unassigned результат. Источник `./data/g40-idna17/Idna2008.txt`,
  SHA-256 `E4A7526A8A37539C0DEFA4DA25F5DBF77D0212A14D4762D455CADEA608A8921C`.
- Windows Rust 1.97.1: fmt, strict Clippy, 784 library + 1 CLI passed, 2
  ignored; corpus oracle прошёл отдельно. Linux Docker Rust 1.97: release,
  strict Clippy, 868 library + 1 CLI passed, 2 ignored; тот же oracle прошёл.
  Временный container автоматически удалён и test image удалён с проверкой.
- Это exhaustive Derived Property comparison, но не полная IDNA2008 label /
  domain conformance, Punycode corpus, DNS MX и удалённая доставка. Цель G17 и
  корневая цель остаются ACTIVE.

### 2026-09-27: G18 IMAP SEARCH single-byte MIME charset matrix, scoped PASS T233

- Независимый Python-клиент отправил Alice одно multipart письмо с 26
  однобайтовыми MIME charset через SMTP STARTTLS и 8BITMIME; Bob выполнил
  `SEARCH CHARSET UTF-8 BODY {n}` с UTF-8 synchronizing literal для каждой
  уникальной строки после MIME decoding. Все 26 поисков вернули сообщение.
- Проверены ISO-8859-1..10 и 13..16, TIS-620, IBM866, Windows-874 и
  Windows-1250..1258. Тестовые байты независимо созданы стандартными codec-ами
  Python в strict режиме, fixture representability проверена для каждой метки.
- Linux release runtime собран в Docker на Rust 1.97; независимая wire-проверка
  завершилась `PASS single-byte MIME charset matrix: 26 labels`. Контейнер и
  временный image удалены и проверяются отдельно. Локальные данные теста
  сохранены в `./data/g19-imap-singlebyte-matrix`. Это проверка Python клиента,
  не приложения Litterkeep; UTF-16/32, RFC 2047 headers и другие IMAP SEARCH
  charset в этот сценарий не входят.

### 2026-09-27: G18 IMAP SEARCH Windows-874 body decoding, scoped PASS T232

- Профиль SEARCH MIME projection использует charset decoder, но независимая
  wire проверка конкретно для charset текста ещё отсутствовала.
- Независимый клиент передал Alice Thai 8BITMIME body с charset Windows-874,
  затем Bob выполнил `SEARCH CHARSET UTF-8 BODY {n}` со synchronizing UTF-8
  literal и получил совпадение. Это подтверждает MIME charset -> Unicode
  projection -> IMAP SEARCH на реальном Linux listener, а не decoder unit test.
- Сценарий: `python tests/blackbox/smtp_imap_charset_search.py --credentials
  ./data/g17-search-windows874/test-accounts.tsv`; release runtime собран в
  Docker Rust 1.97. Временные контейнер и image удалены. Приложение Litterkeep
  и остальные SEARCH charset не проверялись.

### 2026-09-27: G17 UTF-32 MIME charset support, scoped PASS T231

- Добавляются только зарегистрированные UTF-32, UTF-32BE и UTF-32LE labels;
  aliases не угадываются. Generic UTF-32 соблюдает IANA default big-endian и
  распознаёт зарегистрированный big-endian BOM.
- Scalar validation отвергает surrogate units и значения выше U+10FFFF.
  Регистрация IANA помечает UTF-32 как unsuitable для MIME text, поэтому эти
  labels исключены из `text/*` projection, но используются в RFC 2047/2231.
- Windows Rust 1.97.1: fmt, strict Clippy, 784 library + 1 CLI passed;
  один внешний Unicode corpus ignored без fixture.
- Linux Docker Rust 1.97: release build, strict Clippy, 868 library + 1 CLI
  passed; один внешний Unicode corpus ignored без fixture. Временный image
  после wire acceptance удалён, отсутствие проверено.
- Независимый Python-клиент выполнил SMTP STARTTLS login Alice, передачу и
  доставку письма, затем IMAP STARTTLS login Bob и FETCH. Сверены неизменённый
  RFC 2047 Subject и UTF-32BE RFC 2231 filename `😀` в BODYSTRUCTURE.
  Запускался `python tests/blackbox/smtp_imap_utf32_charset.py --credentials
  ./data/g17-utf32-wire/test-accounts.tsv`; это не проверка приложения
  Litterkeep, POP3 или Sieve.

### 2026-09-27: G17 IBM866 MIME integration, scoped PASS T230

- В дополнение к таблице charset проверена реальная интеграция в RFC 2047
  Base64 encoded-word заголовка и RFC 2231 encoded filename parameter.
- CP866 encoded-word декодируется в «Привет»; RFC 2231 filename с IBM866
  octets декодируется в «Привет.txt».
- Проверки являются MIME parser unit tests; сетевой клиент и Litterkeep не
  запускались, совместимость с ними не заявляется.

### 2026-09-27: G17 IBM866 MIME charset, scoped PASS T229

- Добавлен отдельный typed decoder IBM866/CP866 без внешнего codec dependency;
  ASCII, Cyrillic, украинские буквы, знаки и CP866 псевдографика сохранены.
- Unicode CP866 table покрыта ожиданиями для всех 256 октетов; unit-тесты
  проверяют основные кириллические и хвостовые назначения. IANA labels
  IBM866, CP866, csIBM866 и 866 распознаются через enum Charset.
- Сетевой MIME/client acceptance не запускался и не заявляется. Следующие
  многобайтовые charset из IANA (например GB18030, GBK, Shift_JIS) остаются
  отдельными крупными задачами G17.

### 2026-09-27: G17 Windows-874 Thai MIME charset, scoped PASS T228

- По Microsoft CP874 table и IANA registration добавлен отдельный typed
  decoder, не смешанный с TIS-620/ISO-8859-11. Oracle проверяет каждый octet;
  31 undefined octet отвергается, Thai word и baht назначение подтверждены.
- IANA charset-registry alias `cswindows874` принимается; `cp874` отвергается,
  поскольку registration явно говорит, что это не alias.
- Windows Rust 1.97.1: 772 library tests и 1 CLI test прошли; один внешний
  Unicode corpus ignored без fixture path. fmt, strict Clippy и diff check
  прошли. Первый полный запуск имел неповторившийся `AlreadyExists` в
  несвязанном temp-file test; targeted повтор и полный прогон затем прошли.
- Linux Docker Rust 1.97: release build, strict Clippy, 856 library tests и
  1 CLI test прошли; один внешний Unicode corpus ignored без fixture path.
  Временный image удалён, отсутствие проверено; wire/client acceptance не
  заявляются. G17 остаётся active.

### 2026-09-27: G17 Windows-1258 MIME charset, scoped PASS T227

- По Microsoft CP1258 mapping и IANA registry добавлен typed decoder:
  exhaustive oracle сверяет все 256 octets; девять undefined C1 positions
  отклоняются, а Vietnamese combining marks сохраняются без normalization.
- `windows-1258` и registered alias `cswindows1258` принимаются;
  `cp1258` намеренно отклоняется, поскольку регистрация IANA говорит,
  что это сокращённое название, но не MIME alias.
- Windows Rust 1.97.1: 769 library tests и 1 CLI test прошли; один внешний
  Unicode corpus ignored без fixture path. fmt, strict Clippy и diff check
  прошли.
- Linux Docker Rust 1.97: release build, strict Clippy, 853 library tests и
  1 CLI test прошли; один внешний Unicode corpus ignored без fixture path.
  Временный image удалён, отсутствие проверено; wire/client acceptance не
  заявляются. G17 остаётся active.

### 2026-09-27: G17 Windows-1257 MIME charset, scoped PASS T226

- По Microsoft CP1257 mapping и IANA registry добавлен typed decoder для
  Baltic профиля. Все 256 octets сверяются с отдельной таблицей ожиданий;
  12 undefined positions отвергаются.
- Проверены литовские/латышские diacritics; принимаются `windows-1257` и
  registered alias `cswindows1257`, но не `cp1257`.
- Windows Rust 1.97.1: 766 library tests и 1 CLI test прошли; один внешний
  Unicode corpus ignored без fixture path. fmt, strict Clippy и diff check
  прошли.
- Linux Docker Rust 1.97: release build, strict Clippy, 850 library tests и
  1 CLI test прошли; один внешний Unicode corpus ignored без fixture path.
  Временный image удалён, отсутствие проверено; wire acceptance и Litterkeep
  client compatibility не заявляются. G17 остаётся active.

### 2026-09-27: G17 Windows-1256 MIME charset, scoped PASS T225

- По Microsoft CP1256 mapping и IANA registry добавлен typed decoder для
  арабского профиля: independent oracle проверяет все 256 octets, включая
  Persian letters, Arabic punctuation/marks, ZWNJ/ZWJ и LRM/RLM.
- Принимаются `windows-1256` и IANA alias `cswindows1256`, но не `cp1256`;
  прогнаны Arabic и Persian joining samples.
- Windows Rust 1.97.1: 763 library tests и 1 CLI test прошли; один внешний
  Unicode corpus ignored без fixture path. fmt, strict Clippy и diff check
  прошли.
- Linux Docker Rust 1.97: release build, strict Clippy, 847 library tests и
  1 CLI test прошли; один внешний Unicode corpus ignored без fixture path.
  Временный image удалён, отсутствие проверено; wire acceptance и Litterkeep
  client compatibility не заявляются. G17 остаётся active.

### 2026-09-27: G17 Windows-1255 MIME charset, scoped PASS T223

- По Microsoft CP1255 mapping и IANA registry добавлен typed decoder для
  Hebrew: независимый oracle сверяет все 256 octets, 23 undefined positions
  отвергаются, включая bidi marks как явно назначенные U+200E/U+200F.
- Принимаются `windows-1255` и IANA alias `cswindows1255`, но не `cp1255`;
  тестируются Hebrew word, новый shekel sign, Hebrew points и direction marks.
- Windows Rust 1.97.1: 760 library tests и 1 CLI test прошли; один внешний
  Unicode corpus ignored без fixture path. fmt, strict Clippy и diff check
  прошли.
- Linux Docker Rust 1.97: release build, strict Clippy, 844 library tests и
  1 CLI test прошли; один внешний Unicode corpus ignored без fixture path.
  Временный image удалён, отсутствие проверено; wire acceptance и Litterkeep
  client compatibility не заявляются. G17 остаётся active.

### 2026-09-27: G17 Windows-1254 MIME charset, scoped PASS T222

- По Microsoft CP1254 mapping и IANA registry добавлен typed decoder: 256
  octets проверены отдельным oracle, семь undefined позиций отвергаются;
  принимаются `windows-1254` и `cswindows1254`, но не `cp1254`.
- Windows Rust 1.97.1: 757 library tests и 1 CLI test прошли; один внешний
  Unicode corpus ignored без fixture path. fmt, strict Clippy и diff check
  прошли.
- Linux Docker Rust 1.97: release build, strict Clippy, 841 library tests и
  1 CLI test прошли; один внешний Unicode corpus ignored без fixture path.
  Временный image удалён, отсутствие проверено; network acceptance и
  Litterkeep client compatibility не заявляются. G17 остаётся active.

### 2026-09-27: G17 Windows-1253 MIME charset, scoped PASS T221

- По Microsoft CP1253 Unicode table и IANA registry добавлен отдельный typed
  decoder; implementation отвергает undefined bytes и распознаёт только
  canonical `windows-1253` и registered alias `cswindows1253`.
- Полный пооктетный oracle и Greek sample проверены.
- Windows Rust 1.97.1: 754 library tests и 1 CLI test прошли; 1 внешний
  Unicode corpus ignored без fixture path. fmt, strict Clippy и diff check
  прошли.
- Linux Docker Rust 1.97: release build, strict Clippy, 838 library tests и
  1 CLI test прошли; 1 внешний Unicode corpus ignored без fixture path.
  Временный image удалён, отсутствие проверено; wire acceptance и Litterkeep
  client compatibility не заявляются. G17 остаётся active.

### 2026-09-27: G17 Windows-1250 MIME charset, scoped PASS T220

- По Microsoft Unicode mapping и IANA registry добавлен typed Windows-1250
  decoder: каждый octet проверен отдельным oracle, пять undefined позиций
  отвергаются; принимается canonical `windows-1250` и alias `cswindows1250`,
  а `cp1250` не считается зарегистрированным alias.
- Windows Rust 1.97.1: 751 library tests и 1 CLI test прошли; 1 внешний
  Unicode corpus ignored без fixture path. fmt, strict Clippy и diff check
  прошли.
- Linux Docker Rust 1.97: release build, strict Clippy, 835 library tests и
  1 CLI test прошли; 1 внешний Unicode corpus ignored без fixture path.
  Временный image удалён, отсутствие проверено; network acceptance и
  Litterkeep client compatibility не заявляются.
- G17 остаётся active по другим MIME/protocol gaps.

### 2026-09-27: G17 full ISO-8859-16 MIME charset, scoped PASS T219

- По Unicode Consortium ISO/IEC 8859-16:2001 mapping и IANA registry
  реализуется typed Latin-10 decoder с полным byte oracle и всеми aliases.
- Full-byte oracle покрывает все 256 октетов, отдельный regression сохраняет
  C0/C1, проверяются Romanian comma-below text и все IANA aliases. Windows
  Rust 1.97.1: 748 library tests и 1 CLI test прошли; 1 внешний Unicode corpus
  ignored без fixture path. fmt, strict Clippy и diff check прошли.
- Linux Docker Rust 1.97: release build, strict Clippy, 832 library tests и
  1 CLI test прошли; 1 внешний Unicode corpus ignored без fixture path.
  Временный image удалён, отсутствие проверено; wire acceptance и Litterkeep
  client compatibility не заявляются.
- Все ISO-8859-1..16 предпочитаемые профили теперь имеют отдельные high-bit
  mapping, кроме несуществующего ISO-8859-12; G17 остаётся active по другим
  MIME/protocol gaps.

### 2026-09-27: G17 full ISO-8859-15 MIME charset, scoped PASS T218

- По Unicode Consortium mapping и IANA registry реализована типизированная
  Latin-9 таблица со всеми 256 октетами, euro и восьмью заменами Latin-1;
  добавлены aliases `ISO_8859-15`, `Latin-9`, `csISO885915`.
- Проверены все 256 octets, euro и все восемь replacement positions. Windows
  Rust 1.97: 745 library tests и 1 CLI test прошли; 1 внешний Unicode corpus
  ignored без fixture path. fmt, strict Clippy и diff check прошли.
- Linux Docker Rust 1.97: release build, strict Clippy, 829 library tests и
  1 CLI test прошли; 1 внешний Unicode corpus ignored без fixture path.
  Временный image удалён, отсутствие проверено; wire acceptance и Litterkeep
  client compatibility не заявляются.
- ISO-8859-16 и G17 остаются active.

### 2026-09-27: G17 full ISO-8859-14 MIME charset, scoped PASS T217

- Реализована typed ISO-8859-14 Celtic mapping с IANA aliases latin8/l8,
  iso-celtic и csISO885914. Full-byte oracle проверяет все 256 октетов,
  включая Celtic letters, обычные Latin-1 позиции и сохранение C1 controls.
- Windows Rust 1.97: 742 library tests и 1 CLI test прошли; 1 внешний Unicode
  corpus ignored без fixture path. fmt, strict Clippy и diff check прошли.
- Linux Docker Rust 1.97: release build, strict Clippy, 826 library tests и
  1 CLI test прошли; 1 внешний Unicode corpus ignored без fixture path.
  Временный image удалён, отсутствие проверено; wire acceptance и Litterkeep
  client compatibility не заявляются.
- G17 остаётся active: ISO-8859-15/-16 и другие protocol gaps остаются.

---

[GOAL.md](../../GOAL.md) · [Навигация по документации](../README.md)
