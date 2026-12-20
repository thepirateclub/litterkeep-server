# Goal ledger, часть 9 из 27

Фрагмент хронологического журнала [GOAL.md](../../GOAL.md): записи 217-245
в исходном порядке файла. Записи отражают состояние на дату записи.

### 2026-09-27: G17 reconcile Sieve redirect coverage matrix with T119

- Исправлено устаревшее утверждение в `docs/sieve-coverage.md`, будто redirect
  SMTP delivery не проверялась. Текущий `tests/blackbox/sieve_redirect_copy_peer.py`
  и зарегистрированный T119 покрывают ManageSieve activation, local implicit
  keep, остановку source Store, durable queue drain, independent SMTP peer,
  сравнение envelope/RFC822 и decoded attachment bytes.
- Текущий acceptance harness не запускался повторно: Docker fixture и image
  T119 уже удалены. Запись ограничена аудитом согласованности по проверяемому
  исходнику и сохранённому acceptance evidence; Litterkeep и произвольный
  внешний MTA остаются непроверенными. Корневая цель и G17 остаются ACTIVE.

### 2026-09-27: G17 Sieve ASCII-casemap contains linear-time matching

- `:contains` с `i;ascii-casemap` заменён с перебора всех окон на KMP:
  поиск работает за O(n + m), хранит O(m) байтов ключа и prefix table и не
  копирует всё проверяемое поле. Octet comparator и glob matcher не менялись.
- Adversarial unit test: 131072 ASCII `a` и промах на ключе длиной 2049.
  В Windows Rust debug до исправления тест занимал 1.29s, после 0.01s в той
  же среде. Отдельный тест подтверждает ASCII-only folding и сохранение точных
  не-ASCII октетов. Оба targeted теста прошли в Linux Rust 1.97 Docker image.
- Полный Linux gate прошёл strict Clippy, 731 library tests, 1 внешний Unicode
  corpus test ignored без fixture, 1 CLI test и doctests. `cargo fmt --check`
  и `git diff --check` прошли. Test image удалён и отсутствие проверено.
  Это ограниченный matcher/performance checkpoint, не полный RFC 5228 профиль,
  production benchmark или acceptance Litterkeep. T187 записан как scoped PASS;
  G17 и корневая цель остаются ACTIVE.

### 2026-09-27: G17 RFC 2047 encoded-word bounded lookahead

- `decode_header` теперь ищет `?=` только в пределах 75 символов от каждого
  `=?`, как ограничивает RFC 2047 §2. Oversized malformed token больше не
  заставляет parser многократно просматривать весь остаток header; поиск
  продолжает находить последующее самостоятельное корректное encoded-word.
- Regression на 32 768 malformed starters замерена в том же Windows Rust debug
  профиле: до изменения 5.21s, после 0.04s. Linux Rust 1.97 targeted tests для
  большого malformed header и последующего валидного слова прошли (0.04s и
  0.00s). Полный Linux Docker gate прошёл strict Clippy, 729 library tests,
  1 внешний Unicode corpus test ignored без fixture, 1 CLI test и doctests.
- `cargo fmt --check` и `git diff --check` прошли. Временный test image удалён,
  отсутствие проверено; тестовые контейнеры запускались с `--rm`. Это
  unit-level decoder coverage и одна локальная performance regression, а не
  production throughput или acceptance Litterkeep. T186 внесён как scoped PASS;
  G17 и корневая цель остаются ACTIVE.

### 2026-09-27: G17 RFC 2045 quoted-printable linear whitespace scan

- Устранён квадратичный lookahead при декодировании длинных SP/HTAB runs:
  decoder теперь классифицирует непрерывный участок за один проход. Transport
  padding у hard CRLF/end-of-object удаляется; пробелы перед `=` soft break
  сохраняются как encoded content по RFC 2045 §6.7.
- Добавлен unit-вектор с 8 KiB WSP для обеих позиций. Windows Rust 1.97 targeted
  test прошёл. Linux Docker Rust 1.97 strict Clippy и полный gate прошли:
  727 library tests, 1 внешний Unicode corpus test ignored без fixture, 1 CLI
  test и doctests; новый targeted Linux test также прошёл.
- `cargo fmt --check` и `git diff --check` пройдены. Test image удалён,
  отсутствие подтверждено; контейнеры acceptance запускались с `--rm`. Это
  targeted decoder coverage, не полный RFC-векторный корпус и не проверка
  Litterkeep app. T185 записан как scoped PASS; G17 и корневая цель остаются
  ACTIVE.

### 2026-09-27: G17 SMTP HELP command inventory

- Исправлен неполный ответ HELP: в многострочный список добавлены уже
  реализованные `AUTH`, `STARTTLS` и `BDAT`. Новый отдельный Linux reactor unit
  test проверяет эти команды в сформированном ответе.
- Docker test stage Rust 1.97 прошёл strict Clippy, 726 library tests,
  1 внешний Unicode corpus test ignored из-за отсутствующей fixture, 1 CLI test
  и doctests. Новый точечный тест повторно прошёл в готовом test image.
- `cargo fmt --check` и `git diff --check` прошли; test image удалён и отсутствие
  подтверждено. Это локальное HELP покрытие, не широкая SMTP interoperability
  проверка; Litterkeep app не тестировался. T184 зарегистрирован как scoped PASS;
  G17 и корневая цель остаются ACTIVE.

### 2026-09-27: G17 RFC 5321 DATA block timeout refresh, wall-clock verification

- T183 проверил фактический reset срока на новом body read. Независимый Linux
  STARTTLS peer оставил DATA незавершённым, через 120 секунд отправил новый
  частичный блок и наблюдал TCP EOF через 180.1 секунды после него. Acceptance
  требует 165-205 секунд; таким образом результат отличает refreshed timeout от
  первоначального срока, который истёк бы примерно через минуту.
- `tests/blackbox/smtp_data_block_timeout_refresh.py` прошёл `py_compile`,
  104 строки. Docker test-stage gates и runtime image использовали закэшированные
  Rust source layers; Rust suite повторно не запускался, так как Rust source не
  менялся.
- Fixture `./data/acceptance-smtp-data-timeout-refresh-20260927` сохранена.
  Временные containers и оба созданных image удалены, отсутствие проверено.
  Клиент Litterkeep не тестировался. T183 записан как scoped PASS; G17 и
  корневая цель остаются ACTIVE.

### 2026-09-27: G17 RFC 5321 SMTP command idle timeout, wall-clock verification

- Закрыт wall-clock пробел T96. Независимый Linux STARTTLS peer прошёл EHLO,
  TLS upgrade и AUTH Alice, затем не отправлял SMTP commands. Сервер завершил
  TCP session через 300.1 секунды; acceptance требует диапазон 285-330 секунд.
- `tests/blackbox/smtp_command_idle_timeout.py` прошёл `py_compile`, 111 строк.
  Docker test-stage image собран от текущего source с кэшированными Rust gate
  layers; Rust suite для этого wire-only acceptance не rerun-ился.
- Fixture `./data/acceptance-smtp-command-timeout-wallclock-20260927` сохранена.
  Bootstrap был `--rm`; runtime container и image удалены, отсутствие проверено.
  Клиент Litterkeep не тестировался. T182 внесён как scoped PASS; вместе с T181
  это подтверждает реальные пятиминутный command и трёхминутный DATA deadlines.
  G17 и корневая цель остаются ACTIVE.

### 2026-09-27: G17 RFC 5321 inbound DATA block timeout, wall-clock verification

- Закрыт оставшийся в T97 пробел реального elapsed-time acceptance. Независимый
  Linux STARTTLS peer прошёл AUTH, MAIL, RCPT и DATA, получил 354, передал
  неполный body block и зафиксировал TCP EOF через 180.1 секунды. Новый скрипт
  требует закрытия в диапазоне 165-205 секунд; принудительный Rust timeout не
  использовался.
- `tests/blackbox/smtp_data_block_timeout.py` прошёл `py_compile`, 123 строки.
  Docker test-stage image был собран из текущего source с кэшированными Rust
  gate layers; Rust suite для wire-only acceptance не запускался повторно.
- Fixture `./data/acceptance-smtp-data-timeout-wallclock-20260927` сохранена.
  Bootstrap был `--rm`; runtime container и image удалены с подтверждением
  отсутствия. Litterkeep app не тестировался. T181 зарегистрирован как scoped
  PASS, G17 и корневая цель остаются ACTIVE.

### 2026-09-27: G17 RFC 5321 SMTP DATA line boundary, independent wire acceptance

- Новый независимый STARTTLS acceptance отправил dot-stuffed DATA строку,
  которая после снятия одного transparency dot имеет ровно 1000 октетов вместе
  с CRLF, и получил 250. Строка в 1001 октет получила 552; последующий NOOP
  получил 250, подтверждая восстановление SMTP command synchronization.
- Скрипт `tests/blackbox/smtp_data_line_exact_boundary.py` прошёл
  `py_compile`, 94 строки. Linux test-stage image Rust 1.97 использован для
  runtime; слои Rust test gate были кэшированы и свежий Rust suite не запускался,
  поскольку Rust source не менялся. `cargo fmt --check` и `git diff --check`
  прошли.
- Fixture `./data/acceptance-smtp-data-line-exact-20260927` сохранена.
  Bootstrap контейнер был `--rm`; runtime-контейнер и созданный image удалены,
  отсутствие проверено. Это независимый SMTP peer, не Litterkeep app.
  Результат зарегистрирован как T180 PASS в данном scope; G17 и корневая цель
  остаются ACTIVE.

### 2026-09-27: G17 RFC 6531 SMTPUTF8 guard in inbound BINARYMIME, wire acceptance

- T179 расширен с targeted validator test до независимого implicit-TLS
  SMTP/IMAP acceptance на Linux. EHLO подтверждает CHUNKING/BINARYMIME и
  отсутствие SMTPUTF8; UTF-8 field values без флага отклоняются при BDAT LAST,
  с принудительно отправленным MAIL SMTPUTF8 сообщение доставляется Bob, exact
  payload читается через IMAP и остаётся после рестарта того же контейнера.
- Свежий Docker Rust 1.97 gate: strict Clippy, 727 library tests passed,
  1 внешний Unicode UCD test ignored, 1 CLI test passed, doctests без тестов.
  Python `py_compile`, `cargo fmt --check` и `git diff --check` прошли.
- Это проверка внутренней guard семантики с намеренно forced extension, не
  совместимость клиента по SMTPUTF8 и не полная EAI conformance: сервер не
  рекламирует SMTPUTF8, IDNA и Litterkeep app не тестировались. Fixture
  `./data/acceptance-smtputf8-binarymime-20260927` сохранена; контейнер и образ
  удалены с подтверждением отсутствия. T179 теперь PASS в узком указанном scope;
  G17 и корневая цель остаются ACTIVE.

### 2026-09-27: G17 RFC 6531 SMTPUTF8 required for BINARYMIME headers

- Исправлен входящий BINARYMIME путь: RFC 6532 UTF-8 field values теперь
  отклоняются, если MAIL не содержал valueless `SMTPUTF8`; с флагом они проходят
  ту же MIME-проверку. Это следует из требования RFC 6531 §3.1/§3.4.
- Targeted Linux unit test проверяет оба исхода. Docker Rust 1.97 full gate прошёл:
  strict Clippy, 727 library tests passed, 1 внешний Unicode UCD test ignored,
  1 CLI test passed, doctests без тестов. `cargo fmt --check` и
  `git diff --check` также проверены.
- Определение UTF-8 заголовков выделено в отдельный модульный файл.
  `src/outbound.rs` содержит 305 строк и уже превышал лимит 300 до этого этапа;
  нарушение остаётся открытым и не считается выполненным критерием.
- Это не отдельная wire acceptance, не полная inbound SMTPUTF8/EAI реализация,
  не проверка внешнего MTA или Litterkeep app. G17 и корневая цель остаются
  ACTIVE. Созданный для gate Docker image удалён, отсутствие проверено.

### 2026-09-27: G17 RFC 3030 inbound BINARYMIME durable delivery

- SMTP теперь объявляет `BINARYMIME` вместе с `CHUNKING`, принимает typed
  `BODY=BINARYMIME` и валидирует его по RFC profile: `text/*` и multipart
  preamble/epilogue сохраняют canonical CRLF без DATA limit в 1000 октетов,
  non-text body octets остаются opaque. `DATA` после BINARYMIME MAIL получает
  503 и требует RSET.
- Linux Docker Rust 1.97 full gate прошёл: strict Clippy, 726 library tests
  passed, 1 внешний Unicode UCD test ignored, 1 CLI test passed, doctests без
  тестов. Независимый implicit-TLS peer прошёл SMTP AUTH, MAIL/RCPT/BDAT,
  noncanonical-text отказ, DATA refusal/RSET и чтение exact raw payload Bob
  через IMAP. После restart того же контейнера/Store прежние octets повторно
  прочитаны через IMAP. Проверялся собственный peer-клиент, не Litterkeep app.
- `cargo fmt --check`, `git diff --check`, Python source compilation прошли;
  Rust файлы остаются <=300 строк. Fixture `./data/acceptance-smtp-binarymime-20260927`
  сохранена. Тестовый контейнер и image удаляются и проверяются на отсутствие.
  G17 и корневая цель остаются ACTIVE.

### 2026-09-27: G17 RFC 6531 outbound Unicode envelope requires SMTPUTF8

- Исходящий builder ранее ставил `SMTPUTF8` только для UTF-8 header fields,
  хотя RFC 6531 §3.4 требует его также при Unicode mailbox в SMTP envelope.
  Plain SMTP учитывает sender и recipient; implicit-TLS transport учитывает
  sender и все recipients, включая multi-recipient delivery. Если хотя бы один
  путь требует SMTPUTF8, builder требует peer capabilities `SMTPUTF8` и
  `8BITMIME`, добавляет MAIL flag и не переносит envelope необходимость в
  `BODY=8BITMIME` при ASCII body.
- Targeted Rust 1.97 tests прошли для UTF-8 header path, Unicode envelope и
  отказа peer без SMTPUTF8; strict Clippy и полный Linux Docker/Rust 1.97 gate
  прошли: 723 library tests passed, 1 внешний Unicode UCD test ignored, 1 CLI
  test passed, doctests без тестов. `cargo fmt --check` и `git diff --check`
  прошли.
- Пока проверены builder unit tests, не wire acceptance внешнего MTA и не
  Litterkeep app. Полная SMTPUTF8/EAI поддержка и Unicode домены не заявляются;
  G17 и корневая цель остаются ACTIVE.
- Временный Docker image `litterkeep-linux-test:g17-smtputf8-envelope-20260927`
  будет удалён после проверки.

### 2026-09-27: G17 RFC 3030 BINARYMIME canonical text correction

- RFC 3030 требует canonical CRLF в `text/*`, но это BDAT transfer profile,
  поэтому SMTP DATA line cap в 1000 октетов не должен отбрасывать длинную,
  корректно оформленную текстовую строку. Валидатор теперь отдельно проверяет
  наличие только CRLF в text body и проверяет multipart preamble/epilogue,
  оставляя non-text MIME bodies октетно прозрачными.
- Добавлены регрессии на длинную text line и bare LF в multipart preamble;
  Linux Docker Rust 1.97 gate прошёл: strict Clippy, 722 library tests passed,
  1 внешний Unicode UCD test ignored, 1 CLI test passed, doctests без тестов.
  Windows шесть targeted outbound BDAT тестов и strict Clippy прошли.
- Только independent unit peers/локальные тесты; interoperability с внешним
  MTA или Litterkeep app не проверялась. Это узкая коррекция outbound profile,
  inbound BINARYMIME и сквозная внешняя доставка остаются не реализованными /
  непроверенными. Цель и G17 остаются ACTIVE.
- Временный Docker image `litterkeep-linux-test:g17-binarymime-crlf-20260927`
  будет удалён перед завершением этапа.

### 2026-09-27: G17 outbound RFC 3030 BINARYMIME over BDAT

- Исходящий plain TCP и implicit-TLS SMTP transport теперь передаёт MIME
  `Content-Transfer-Encoding: binary` только если peer объявил одновременно
  `BINARYMIME` и `CHUNKING`. Валидатор требует корректное MIME-дерево и
  canonical CRLF для текстовых частей; нетекстовый binary payload остаётся
  непрозрачным набором октетов. MAIL объявляет точный размер исходных BDAT
  данных, отправка использует bounded chunks, ждёт отдельный 250 на каждый и
  немедленно останавливается после отказного ответа.
- Ограничение длины MAIL включает расширения RFC 3030 и суммирует их с
  allowance SMTPUTF8 из RFC 6531. Отдельные boundary тесты проверили 512, 522,
  528 и 538 октетов.
- Linux Docker Rust 1.97 release build и strict Clippy прошли; полный gate:
  720 library tests passed, 1 внешний Unicode UCD corpus ignored, 1 CLI test
  passed, doctests прошли без тестов. Windows targeted BDAT и BINARYMIME тесты
  прошли (9 и 8), Windows strict Clippy прошёл. Файлы исходников не превышают
  300 строк; `cargo fmt --check` и `git diff --check` прошли.
- Проверены независимые plain SMTP и implicit-TLS unit peers; это не внешний
  MTA и не клиент Litterkeep. Inbound BINARYMIME, durable inbound хранение
  произвольных octets и end-to-end outbound доставка остаются непроверенными.
  Корневая цель и G17 остаются ACTIVE.
- Временный образ `litterkeep-linux-test:g17-outbound-binarymime-20260927`
  удалён; `docker image inspect` подтвердил его отсутствие, связанных
  контейнеров не было.

### 2026-09-27: G17 outbound MIME binary transfer is not sent via DATA

- Исходящая ESMTP-команда теперь проверяет валидное MIME-дерево перед MAIL.
  Если дерево содержит `Content-Transfer-Encoding: binary`, transport завершает
  попытку permanent failure вместо неверной передачи этих octets через DATA.
- Windows Rust 1.97 проверка целевого outbound builder прошла: все 7 его тестов,
  включая новый binary CTE case; strict Clippy прошёл. Независимый plain SMTP
  peer принял EHLO с `CHUNKING` и `8BITMIME` без `BINARYMIME`, затем подтвердил
  EOF без MAIL. Этот checkpoint проверяет только запрет некорректного DATA
  relay; outbound BINARYMIME+BDAT не реализован и не проверен.
- `cargo fmt --check` и `git diff --check` прошли. Тесты выполнены через
  независимый peer, не через приложение Litterkeep. Корневая цель и G17
  остаются ACTIVE.

### 2026-09-27: G17 RFC 3030 typed BODY=BINARYMIME refusal boundary

- RFC 3030 допускает `BINARYMIME` как значение параметра `BODY`; парсер больше
  не классифицирует его как ошибку синтаксиса. Пока сервер не реализовал
  BINARYMIME и не объявляет capability, EHLO оставляет её скрытой, а корректный
  `MAIL ... BODY=BINARYMIME` отклоняется кодом `555` без открытия envelope.
- Linux Docker Rust 1.97 stage прошёл strict Clippy, 708 library tests passed
  (плюс 1 внешний UCD corpus ignored), 1 CLI test и doc-tests. Отдельно
  в Linux контейнере прошли три targeted теста parser/reactor; Windows `cargo
  test --lib` прошёл 633 теста, 1 внешний corpus ignored. `cargo fmt --check`
  прошёл. BINARYMIME payload, durable byte preservation и outbound relay не
  реализованы и не проверялись; это только типизированная отказная граница.
- Временный image `litterkeep-linux-test:g17-binarymime-20260927` удалён;
  отсутствие image и контейнеров подтверждено. Litterkeep app не запускалось.
  G17 и корневая цель остаются ACTIVE.

### 2026-09-27: G17 RFC 5321 MAIL ordering precedes sender policy

- `MAIL` внутри открытой транзакции теперь проверяет командный порядок раньше
  sender authorization и возвращает `503 5.5.1`, сохраняя состояние. Раньше
  чужой sender ошибочно получал `550` из-за policy-проверки, которая должна
  применяться только после проверки допустимой последовательности команд.
- Независимый implicit-TLS тест отправил MAIL Alice, RCPT Bob, затем чужой MAIL
  и получил 503. В той же сессии DATA успешно завершился; Bob прочитал письмо
  через IMAP и подтвердил `Return-Path: <alice@litterkeep.test>`, то есть исходный
  envelope пережил отказ. Linux Docker Rust 1.97 gate: strict Clippy, 698
  library pass, 1 внешний UCD ignored, 1 CLI pass и doctests pass. `cargo fmt
  --check`, Python `py_compile`, `git diff --check` прошли.
- Fixture `./data/acceptance-smtp-mail-order-20260927` сохранена. Это независимый
  wire peer, не клиент Litterkeep. Runtime/test images и container удалены,
  отсутствие будет проверено перед коммитом. G17 остаётся ACTIVE.

### 2026-09-27: G17 RFC 6409 sender-rights rejection code

- Sender mismatch was returning `553 5.7.1`. RFC 6409 §6.1 specifies `550`
  with an appropriate enhanced status for authorization failures. The MSA now
  returns `550 5.7.1`; the negative black-box oracle and null-sender regression
  both enforce that exact response. The null-path acceptance behavior is kept.
- Linux Docker Rust 1.97 test stage passed strict Clippy, 698 library tests
  (1 external Unicode corpus ignored), 1 CLI test, and doctests. The fresh
  implicit-TLS runtime wire test confirmed foreign MAIL rejection with 550,
  null MAIL acceptance, Bob delivery, and `Return-Path: <>`. `cargo fmt --check`,
  Python `py_compile`, and `git diff --check` passed.
- Fixture `./data/acceptance-smtp-null-reverse-20260927` remains. No Litterkeep
  app interoperability is claimed. The created container and images are
  removed, absence confirmed. G17 remains ACTIVE.

### 2026-09-27: G17 RFC 6409 null reverse-path in authenticated SMTP submission

- RFC 6409 §3.2 требует не отклонять submission только из-за `MAIL FROM:<>`,
  если MSA может определить return path из authenticated identity. Политика
  sender ownership теперь допускает только этот пустой reverse-path в TLS
  authenticated session; проверка чужого ненулевого sender остаётся строгой.
- Linux Docker Rust 1.97 test stage прошёл strict Clippy, 698 library tests
  (697 passed, 1 внешний Unicode corpus ignored), 1 CLI test и doctests.
  Отдельно прошли обе новые unit tests. Независимый implicit-TLS SMTP peer
  проверил 553 для чужого sender, acceptance `MAIL FROM:<>`, DATA delivery
  Bob и сохранённый `Return-Path: <>` через IMAP. Python `py_compile`,
  `cargo fmt --check` и `git diff --check` прошли.
- Fixture `./data/acceptance-smtp-null-reverse-20260927` сохранена. Проверен
  локальный AUTH submission и mailbox, не MTA relay наружу и не клиент
  Litterkeep. G17 и корневая цель остаются ACTIVE.
- Созданные для проверки Docker runtime/test images и runtime container
  удаляются после acceptance; отсутствие будет подтверждено перед коммитом.

### 2026-09-27: G17 implicit-TLS SMTP delivery followed by peer close

- Независимый SMTP-клиент подключился к implicit-TLS listener, прошёл AUTH
  PLAIN, отправил DATA и получил `250`; затем инициировал TLS `close_notify`
  без SMTP QUIT. После закрытия Bob вошёл по implicit-TLS IMAP и нашёл письмо
  с уникальным Subject в INBOX. Это подтверждает сохранённую локальную доставку.
- `tests/blackbox/rfc8314_smtp_data_peer_close.py` прошёл на Linux Docker
  runtime. Runtime build использовал cached Rust 1.97 release layer, исходники
  Rust не менялись, поэтому новый Rust compilation/test gate не заявляется.
  `py_compile`, `cargo fmt --check` и `git diff --check` прошли.
- Fixture `./data/acceptance-rfc8314-peer-close-20260927` сохранена. Независимый
  peer доказывает SMTP-to-IMAP доставку и последующий TLS close, не клиент
  Litterkeep. Закрытие до получения SMTP DATA acknowledgement отдельно не
  проверено. G17 и корневая цель остаются ACTIVE.
- Созданные для acceptance runtime container и image удалены, отсутствие
  подтверждено.

### 2026-09-27: G17 RFC 8314 implicit TLS peer closure, SMTP and IMAP wire evidence

- На том же runtime бинарнике независимые TLS peers проверили implicit SMTP
  и IMAP: каждый прочитал greeting, выполнил NOOP, получил обычный protocol
  reply, инициировал `close_notify` и завершил `unwrap()` после ответного alert.
- Runtime использует release build с источниками этапа `85fd9bd`; Docker build
  переиспользовал готовый release layer, поэтому это новый wire acceptance, но
  не новый Rust compilation/test gate. `py_compile`, `cargo fmt --check` и
  `git diff --check` прошли.
- Fixture `./data/acceptance-rfc8314-peer-close-20260927` сохранена. Проверены
  только closure сценарии implicit-TLS SMTP/IMAP, не полный protocol profile и
  не клиент Litterkeep. G17 и корневая цель остаются ACTIVE.
- Созданные runtime container/image удалены, отсутствие подтверждено.

### 2026-09-27: G17 RFC 8314 peer-initiated POP3 TLS closure, scoped PASS

- `ServerTls` сохраняет `peer_has_closed()` от rustls. Reactor обрабатывает
  уже полученный protocol input, ожидает завершения pending Store request,
  дренирует обычные ответы и отправляет TLS `close_notify` перед освобождением
  соединения. POP3 QUIT сохраняет прежний порядок `+OK`, alert, cleanup.
- Linux Docker Rust 1.97 gate прошёл: strict Clippy, 696 library tests,
  1 CLI test и doc-tests; 1 внешний Unicode corpus test ignored из-за
  отсутствующего файла. Независимый POP3 implicit-TLS peer захватил maildrop
  через AUTH PLAIN, отправил alert без QUIT, завершил `unwrap()` и повторно
  аутентифицировал тот же аккаунт, проверив освобождение maildrop lease.
  Отдельное соединение проверило QUIT reply и alert через `unwrap()`.
- Fixture `./data/acceptance-pop3-peer-close-20260927` сохранена. Проверен
  POP3 runtime, не клиент Litterkeep; другие TLS-протоколы и peer close при
  незавершённых Store-командах не являются частью wire acceptance. G17 и
  корневая цель остаются ACTIVE.
- Созданные test/runtime images и runtime container очищены после проверки;
  отсутствие будет сверено перед фиксацией этапа.

### 2026-09-27: G17 RFC 2034 verifier enforces status-class agreement

- Уточнён independent SMTP peer: теперь каждая строка ответа проверяется не
  только на синтаксис enhanced status, но и на совпадение класса `2/4/5` с
  основным SMTP-кодом и ожидаемым ответом; multiline проверяется построчно.
- Regression проверки принимают согласованные ответы и отвергают отсутствующий
  код, несовпадение классов и несоответствие ожидаемому классу. Это усиление
  oracle теста, не новое подтверждение полного SMTP RFC профиля и не повторный
  Docker/Linux runtime прогон. G17 и корневая цель остаются ACTIVE.

### 2026-09-27: G17 SMTP RFC 2034 enhanced status codes, scoped PASS

- EHLO теперь публикует `ENHANCEDSTATUSCODES` в plaintext, pre-TLS и TLS
  вариантах. Обычные SMTP 2xx/4xx/5xx ответы, включая ошибки получателя,
  очередь, HELP и QUIT, содержат согласованный enhanced status code; greeting,
  HELO/EHLO и 3xx continuation остаются исключениями RFC.
- Linux Docker Rust 1.97 test gate: strict Clippy, 696 library tests, 1 CLI test
  и doc-tests прошли; 1 внешний Unicode corpus test ignored из-за отсутствия
  UCD файла. Независимый STARTTLS peer проверил capability до/после TLS,
  AUTH, multiline HELP, ошибки/успех envelope, DATA принятие, NOOP и QUIT.
- Отдельный сценарий `tests/blackbox/smtp_enhanced_status_codes.py` сохраняет
  границу ответственности теста DATA line. Fixture
  `./data/acceptance-smtp-enhanced-status-20260927` сохранена; проверялись
  независимый wire peer и Linux runtime, не Litterkeep app. RFC 2034 coverage
  ограничена описанными ответами; G17 и корневая цель остаются ACTIVE.
- Созданные для проверки Docker image и runtime container удалены, их отсутствие
  подтверждено; fixture сохранена. Этап закоммичен отдельно.

### 2026-09-27: G17 bounded SMTP DATA line buffering, PASS checkpoint

- DATA сессия больше не удерживает неполную строку без CRLF до общего лимита
  размера письма. При получении 1001-го октета без CRLF fragment сбрасывается,
  DATA помечается oversized, последующие octets потоково отбрасываются до
  завершающей точки; затем сервер отвечает 552 и принимает NOOP.
- Linux Docker 1.97 test gate: strict Clippy, 696 library tests, 1 CLI test,
  doc-tests прошли; 1 внешний Unicode corpus test ignored из-за отсутствия
  UCD файла. Independent STARTTLS peer отправил DATA fragment размером больше
  прежнего общего session input cap, проверил 552 и последующий NOOP 250.
  Проверка доказывает wire-синхронизацию и отсутствие старого общего-cap
  disconnect, не является измерением RSS.
- Python acceptance `tests/blackbox/smtp_data_line_bound.py` проходит
  `py_compile` и Linux runtime сценарий. Fixture
  `./data/acceptance-smtp-data-line-bound-20260927` сохранена локально. Это
  ограниченная защита DATA line buffering, не полный SMTP RFC PASS и не тест
  Litterkeep app. Временные image/container удалены после прогона; G17 и корневая
  цель остаются ACTIVE.

### 2026-09-27: G17 инкрементальная классификация SMTP DATA, PASS checkpoint

- Linux strict Clippy и `cargo test --locked` внутри `docker/Dockerfile.linux-test`
  прошли: 695 library tests, 1 CLI test и doc-tests; 1 внешний Unicode corpus
  test ignored из-за отсутствия UCD файла. Linux reactor включён в этот прогон.
- DATA state теперь один раз переключается из заголовков в тело на пустой CRLF
  строке. Удалён повторный просмотр накопленного сообщения на каждой строке,
  который давал квадратичный профиль работы на сообщениях с короткими строками.
  Unit regression проверяет границу и независимые SMTPUTF8/8BITMIME политики.
- Независимый Linux STARTTLS PIPELINING -> DATA -> Store -> IMAP smoke повторно
  прошёл на изменённом бинарнике. Это не замер производительности и не проверка
  Litterkeep app. Fixture `./data/acceptance-smtp-data-streaming-20260927`
  сохранена; тестовые учётные данные лежат только в локальной папке.
- Созданный для прогона Docker container и image подлежат удалению после проверки
  отсутствия. Это ограниченный parser/performance checkpoint, не полный SMTP RFC
  acceptance; G17 и корневая цель остаются ACTIVE.

### 2026-09-27: G17 SMTP PIPELINING all-rejected recipients, PASS checkpoint

- RFC 2920 §3.2 network coverage дополнена противоположным сценарием: MAIL,
  несуществующий RCPT и DATA переданы одним socket write. Сервер по порядку
  ответил 250, 550 и 503, не входя в DATA; последующий NOOP/QUIT подтвердил
  синхронизацию. Существующий успешный pipeline по-прежнему доставил письмо,
  найденное независимым IMAP peer.
- Python `py_compile` и оба Linux STARTTLS SMTP/IMAP wire-сценария прошли.
  Rust исходники не менялись; Docker Rust test-stage был cache hit, поэтому
  свежий полный unit suite не заявляется. Fixture
  `./data/acceptance-smtp-pipelining-all-rejected-20260927` сохранена; точный
  временный контейнер и образ удалены, отсутствие проверено. Проверялся
  независимый peer, не Litterkeep app; это ограниченное RFC 2920 acceptance,
  G17 остаётся ACTIVE.

### 2026-09-27: G17 POP3 CAPA state matrix, PASS evidence checkpoint

- Добавлен независимый STARTTLS wire-клиент, который полностью считывает CAPA
  multiline response в AUTHORIZATION до TLS, AUTHORIZATION после TLS, после
  USER и в TRANSACTION. Все четыре сетевых состояния прошли: общие capability
  теги сохраняются, `STLS` доступен только до TLS, `SASL PLAIN` объявляется
  после TLS.
- Python `py_compile` и сеточная проверка прошли на Linux test image с Rust
  1.97. Docker test-stage был cache hit для неизменённых Rust-исходников, поэтому
  новый полный Rust test run этим этапом не заявляется. Fixture
  `./data/acceptance-pop3-capa-states-20260927` сохранена; точные Docker
  container/image удалены, отсутствие проверено. Клиент независимый, не
  приложение Litterkeep; это CAPA-only coverage и не полный RFC PASS. G17 остаётся
  ACTIVE.

---

[GOAL.md](../../GOAL.md) · [Навигация по документации](../README.md)
