# Goal ledger, часть 25 из 27

Фрагмент хронологического журнала [GOAL.md](../../GOAL.md): записи 659-693
в исходном порядке файла. Записи отражают состояние на дату записи.

### 2026-09-27: G17 RFC 3502 MULTIAPPEND, scoped PASS

- Завершён сквозной APPEND batch: типизированный parser сохраняет порядок и
  отдельные flags/keywords/INTERNALDATE; единый ограниченный receiver принимает
  несколько sync literals и оставляет pipelined следующую команду; reactor
  передаёт набор единому Store owner-у, который фиксирует весь batch одной
  транзакцией. Успех возвращает APPENDUID с UID-set в порядке вставки.
  Capability MULTIAPPEND добавлена после появления реализации и wire-проверки.
- Независимый Python `imaplib` STARTTLS peer проверил capability до и после TLS,
  два continuation для двух sync literals, ответы `APPENDUID 1 3,4`, отдельные
  `\\Seen`/`\\Flagged` и точные RFC822 bytes обоих сообщений; первое тело
  включало NUL и `0xFF`. Проверен независимый wire-клиент, а не Litterkeep app.
- Linux Docker на установленном Rust 1.97: release build, strict Clippy,
  678 library tests, 1 CLI test и doc-tests прошли; один внешний Unicode corpus
  test ignored из-за отсутствующего UCD-файла. Windows Rust 1.97.1: fmt,
  `cargo test --all-targets` (614 library tests, 1 CLI test), strict Clippy и
  diff-check прошли.
  Python compile прошёл; acceptance script 182 строки. Fixture остаётся в
  `./data/g27-multiappend-wire`. Тестовый контейнер и оба созданных image tags
  удалены; точечная проверка Docker подтвердила их отсутствие.
- Это не закрывает полный APPEND или RFC 9051 профиль: APPENDLIMIT максимум,
  другие literal production, LITERAL+ и client interoperability остаются
  отдельными границами. G17 остаётся ACTIVE.

### 2026-09-27: G17 MIME duplicate Content-Type fallback, scoped PASS

- Устранён конкретный MIME read-path разрыв: два поля `Content-Type` раньше
  отвергали всё MIME-дерево, хотя RFC 2045 §5.2 рекомендует считать
  синтаксически неверное значение `text/plain`/US-ASCII. Теперь неоднозначный
  повтор использует этот fallback, не выбирает произвольное поле и не меняет
  исходный RFC822.
- Unit-тест проверяет тип MIME-проекции, сохранённые два заголовка и точный body.
  Независимый STARTTLS SMTP-клиент доставляет headerless, malformed и duplicate
  fixtures; IMAP BODYSTRUCTURE для всех показывает `TEXT/PLAIN`, а RFC822 FETCH
  совпадает с исходными bytes. Это независимый протокольный клиент, не Litterkeep.
- Linux Rust 1.97 Docker: release build, strict Clippy, 678 library tests,
  1 CLI test и doc-tests прошли; один внешний Unicode corpus test ignored из-за
  отсутствующего UCD-файла. Windows Rust 1.97.1: `cargo test --all-targets`
  прошёл (613 library tests, 1 CLI test), strict Clippy и fmt прошли. Python
  acceptance script 121 строка. Fixture сохранён в
  `./data/g28-mime-duplicate-content-type`; test container и оба созданных
  image tags удалены, точечная проверка Docker подтвердила их отсутствие.
- Ограничение относится к MIME projection, а не к отправке/валидации всей
  RFC 2045 грамматики; другие RFC 2045/2046 gaps остаются в матрице, цель G17
  остаётся ACTIVE.

### 2026-09-27: G17 RFC 2046 multipart epilogue wire acceptance, scoped PASS

- Усилена независимая IMAP acceptance для RFC 2046 §5.1.1. Multipart содержит
  transport-padding у delimiter-ов, preamble, две полезные части и epilogue,
  в котором после close-delimiter стоит строка с boundary и ложным третьим
  `Content-Type`. Проверено, что эта строка остаётся discarded epilogue, не
  добавляет MIME part, а исходный RFC822 с preamble/epilogue сохраняется точно.
- Независимый STARTTLS `imaplib` клиент проверил BODYSTRUCTURE с ровно двумя
  частями, точное тело `BODY.PEEK[1]`, побайтно декодированное вложение
  `BINARY.PEEK[2]` и полный RFC822 FETCH. Клиент Litterkeep не запускался.
- Linux Rust 1.97 Docker test stage прошёл strict Clippy, 678 library tests,
  1 CLI test и doc-tests; один внешний Unicode corpus test ignored без UCD-файла.
  Сборочный test target использовал закэшированные неизменённые Rust-слои;
  runtime wire acceptance выполнен на Linux контейнере. Python compile прошёл,
  скрипт 125 строк. Fixture сохранён в `./data/g29-mime-multipart-epilogue`;
  созданные контейнер и два image tags удалены и отсутствие проверено.
- Это закрывает только сетевую границу preamble/epilogue и multipart delimiter
  handling; общий MIME и протокольные профили остаются неполными, G17 ACTIVE.

### 2026-09-27: G17 RFC 2046 multipart/digest default wire acceptance, scoped PASS

- Проверен RFC 2046 §5.1.5 default для дочерней части multipart/digest без MIME-заголовков. Независимый STARTTLS imaplib peer выполнил IMAP APPEND, затем BODYSTRUCTURE подтвердил DIGEST с вложенными MESSAGE/RFC822 и TEXT/PLAIN; RFC822 FETCH совпал с исходными октетами.
- Это независимый IMAP wire-клиент. Сквозной SMTP transport и приложение Litterkeep в этом сценарии не проверялись. Python acceptance script прошёл py_compile и содержит 139 строк.
- Linux Rust 1.97 Docker test image был собран с повторным использованием cached неизменённых Rust layers; нового запуска Rust test suite этим checkpoint не подтверждается. Runtime wire acceptance выполнен в Linux контейнере. Fixture ./data/g30-mime-multipart-digest сохранён; созданный runtime container и оба image tags удалены, отсутствие проверено.
- Закрыта только wire-проверка default multipart/digest; полные RFC 2045/2046/MIME и остальные протокольные профили остаются неполными, G17 остаётся ACTIVE.

### 2026-09-27: G17 IMAP embedded RFC822 body sections, scoped PASS

- Продолжена wire-проверка headerless multipart/digest child с default MESSAGE/RFC822. Независимый STARTTLS IMAP peer проверил RFC 3501/RFC 9051 body section selectors: BODY.PEEK[1] возвращает вложенное RFC822-содержимое целиком, BODY.PEEK[1.HEADER] заголовки, BODY.PEEK[1.TEXT] текст сообщения, а BODY.PEEK[1.1] дочернюю MIME body-part. Все четыре literal совпали с точными ожидаемыми octets.
- python -m py_compile tests/blackbox/imap_multipart_digest.py прошёл; скрипт 159 строк и проверяет также предыдущие BODYSTRUCTURE/RFC822 invariants. Это независимый клиент; Litterkeep app и SMTP delivery не проверялись.
- Linux Docker runtime acceptance прошёл на Rust 1.97 image; build и test layers были cached, поэтому свежий запуск Rust suite не заявляется. Fixture ./data/g30-mime-multipart-digest оставлен. Созданный runtime container и оба stage image tags удалены, отсутствие перепроверено.
- Закрыты только перечисленные embedded-message FETCH selectors; полный RFC 3501/9051, MIME, и цель G17 остаются ACTIVE.

### 2026-09-27: G17 IMAP BINARY path through multipart/digest, scoped PASS

- Исправлен подтверждённый отказ BINARY для вложенного MIME leaf в multipart/digest: resolver теперь traverses digest multipart children и для выбранного MESSAGE/RFC822 продолжает путь от embedded MIME entity. BINARY и BINARY.SIZE сохраняют общую проверку leaf-only.
- Новый unit test проверяет decoded body и точный размер. Независимый STARTTLS IMAP wire acceptance проверяет BINARY.PEEK[1.1], BINARY.SIZE[1.1], предыдущие BODY sections/BODYSTRUCTURE и точные исходные RFC822 bytes.
- Windows Rust 1.97.1: fmt, strict Clippy, cargo test --all-targets прошли (614 library + 1 CLI; 1 UCD-dependent normalization test ignored). Свежий Linux Rust 1.97 Docker --no-cache test stage: strict Clippy, 679 library + 1 CLI tests и doc-tests прошли; один UCD-dependent normalization test ignored. Независимый Linux STARTTLS wire test прошёл. Fixture ./data/g30-mime-multipart-digest сохранён; runtime container и два созданных image tags удалены, отсутствие проверено.
- Это закрывает только BINARY traversal для вложения в multipart/digest; полный MIME/IMAP профиль и G17 остаются ACTIVE. Приложение Litterkeep не запускалось.

### 2026-09-27: G17 IMAP BINARY nested multipart profile unit matrix, scoped PASS

- Добавлена unit matrix проверки numeric path [1.1] через embedded MESSAGE/RFC822 для multipart/mixed, multipart/alternative, multipart/related, multipart/digest и MESSAGE/GLOBAL child. Во всех случаях decoded message body и размер BINARY/SIZE совпадают.
- Таргетированный Rust test прошёл на Rust 1.97.1; strict Clippy, fmt и diff-check прошли. Это расширение unit-покрытия, не повторный Linux wire acceptance. multipart/digest имеет независимую wire-проверку в T142; остальные перечисленные subtype варианты здесь unit-only.
- Полные MIME и IMAP профили остаются неполными, G17 остаётся ACTIVE.

### 2026-09-27: G17 IMAP BINARY nested multipart profiles wire matrix, scoped PASS

- Независимый Linux STARTTLS imaplib peer проверил BINARY numeric path [1.1] для multipart/mixed, multipart/alternative, multipart/related, multipart/digest и multipart/mixed с вложенным message/global. Для каждого APPEND проверены фактический BODYSTRUCTURE root subtype и тип embedded message, exact quoted-printable decode через BINARY.PEEK и совпадающий BINARY.SIZE (12 octets).
- Acceptance script прошёл python -m py_compile, 218 строк, Rust production source не менялся. Linux runtime image Rust 1.97 собран из текущего source; отдельный Rust suite в этом black-box-only checkpoint не запускался.
- Fixture сохранён в ./data/g31-binary-multipart-profile-wire. Bootstrap init контейнер завершился с --rm; временные runtime container и image удалены и отсутствие проверено. Проверялся независимый wire-клиент, не приложение Litterkeep.
- Это закрывает перечисленные IMAP BINARY nested multipart paths, не полный MIME/IMAP4rev2 профиль; G17 остаётся ACTIVE.

### 2026-09-27: G17 IMAP PEEK Seen и zero-count partial rejection wire, scoped PASS

- Независимый Linux STARTTLS imaplib peer выбрал writable INBOX и на пяти nested MIME fixtures проверил, что `BINARY.PEEK[1.1]` и все partial BINARY.PEEK запросы оставили `\Seen` unset.
- Partial count `0` для `BINARY.PEEK[1.1]<0.0>` и `BODY.PEEK[1.1]<0.0>` получил tagged BAD; NOOP после каждого отказа подтвердил сохранение рабочей IMAP-сессии. Требование non-zero count описано в [RFC 9051 §6.4.5](https://www.rfc-editor.org/rfc/rfc9051.html#section-6.4.5).
- Python acceptance прошёл `py_compile`, скрипт ровно 300 строк; Rust production source не менялся, Rust suite в этом wire-only checkpoint не запускался. Fixture `./data/g34-imap-fetch-peek-wire` сохранён. Проверялся независимый клиент, приложение Litterkeep не запускалось.
- Указанные FETCH-семантики подтверждены; полный IMAP/MIME профиль и G17 остаются ACTIVE.

### 2026-09-27: G17 IMAP nested BINARY partial decoded offsets, PARTIAL checkpoint

- Независимый Linux STARTTLS peer отправил BINARY partial request для пяти multipart fixtures из T144. Команда вернула literal ssag, origin offset <2> и полный BINARY.SIZE 12, но выбранный offset не различал slicing decoded octets и encoded source.
- Wire probe подтвердил literal `ssag`, origin label и полный размер. Его offset начинался до quoted-printable escape и не отличал decoded slicing от raw source slicing; это не считается доказательством порядка decode/slice. Дискриминирующая проверка и EOF-границы добавлены в T146. Скрипт прошёл `python -m py_compile` и остаётся меньше 300 строк; Rust suite заново не запускался.
- Отдельный fixture сохранён в ./data/g32-binary-partial-wire. Bootstrap init container с --rm, runtime container и image удалены, отсутствие проверено. Тестировал независимый IMAP peer, не приложение Litterkeep.
- Частичный FETCH проверен только для nested BINARY leaf и указанных профилей; полный IMAP/MIME профиль и G17 остаются ACTIVE.

### 2026-09-27: G17 IMAP BINARY partial boundaries and decoded offsets, scoped PASS

- Усилен independent Linux STARTTLS acceptance пяти nested MIME fixtures. Offset 8 попадает внутрь encoded `=20`; `BINARY.PEEK[1.1]<8.2>` вернул decoded `bo`, в отличие от raw encoded slice, что различает порядок decode-before-slice. Также проверены offset 0, усечение у конца (`dy`), ровно EOF, offset за EOF и count больше остатка (`ssage body`), плюс FETCH origin label.
- Full BINARY.SIZE[1.1] для section остаётся 12. Python acceptance script прошёл py_compile, 264 строки. Rust source не менялся; Rust suite в этом black-box checkpoint не запускался. Cargo fmt и diff-check прошли.
- Исправлена оценка T145 в acceptance.tsv: <2.4> сам по себе не отличал decoded octets от одинакового начального QP source prefix, поэтому checkpoint теперь PARTIAL; его ограничение явно отражено в protocol matrix.
- Fixture ./data/g33-binary-ranges-wire оставлен; bootstrap init с --rm, runtime container и image удалены и отсутствие проверено. Клиент Litterkeep не проверялся. Полный IMAP/MIME профиль и G17 остаются ACTIVE.

### 2026-09-27: G17 IMAP failed multi-item FETCH Seen isolation, scoped PASS

- Подтверждён дефект порядка побочных эффектов: reactor durable-ставил `\Seen` до того, как сериализовал все items одного FETCH. Для `FETCH (BODY[] BINARY[1])` с неизвестным Content-Transfer-Encoding успешный BODY мог сопровождаться ошибкой `NO [UNKNOWN-CTE]`, оставляя сообщение отмеченным как прочитанное.
- Reactor теперь сначала подготавливает полный ответ для каждого выбранного сообщения и только после успешной проверки всех items планирует durable mutation `\Seen`. Добавлен regression test с обычным BODY и BINARY item с неизвестным CTE; тест доказывает, что UpdateFlags не ставится в очередь при ответной ошибке.
- Linux Rust 1.97 Docker test stage: strict Clippy прошёл; 681 library + 1 CLI tests прошли, 1 UCD normalization corpus test ignored, doc-tests прошли. Windows `cargo test --lib`: 615 passed, 1 ignored; Windows target не включает Linux reactor. `cargo fmt` и `git diff --check` прошли.
- Независимый Linux STARTTLS acceptance APPEND-ит сообщение с неизвестным CTE, получает NO [UNKNOWN-CTE] на FETCH (BODY[] BINARY[1]), после NOOP читает FLAGS и подтверждает отсутствие \Seen. Acceptance script прошёл py_compile и содержит 114 строк; fixture ./data/g35-imap-fetch-error-seen оставлен. Проверялся независимый peer, не приложение Litterkeep.
- Временные runtime container и runtime/test image удалены после acceptance, отсутствие проверено. Полные IMAP/MIME профили и G17 остаются ACTIVE.

### 2026-09-27: G17 IMAP partial HEADER.FIELDS after subset, scoped PASS

- По RFC 9051 §6.4.5 partial octet ranges для HEADER.FIELDS/HEADER.FIELDS.NOT вычисляются после subsetting. Добавлен unit test: невыбранное поле стоит до Subject в inclusion fixture, а исключённый Subject стоит до From в NOT fixture; offset 0 должен начинаться с первого октета уже отфильтрованного header.
- Независимый Linux STARTTLS peer проверил оба варианта по wire, включая exact literal и origin label <0>. Acceptance script прошёл py_compile и содержит 174 строки.
- Linux Rust 1.97 Docker test stage: strict Clippy, 682 library + 1 CLI test прошли, 1 UCD normalization corpus test ignored, doc-tests прошли. Адресный Windows unit test, cargo fmt --check и git diff --check прошли.
- Fixture ./data/g36-imap-header-partial сохранён; init/runtime containers и созданный test image удалены, отсутствие проверено. Это независимый IMAP-клиент, не Litterkeep app; остальные FETCH cases и полный IMAP4rev2 профиль остаются неполными, G17 ACTIVE.

### 2026-09-27: G17 RFC 3516 BINARY capability advertisement, scoped PASS

- Реализованный RFC 3516 BINARY/BINARY.PEEK/BINARY.SIZE отсутствовал в трёх вариантах IMAP CAPABILITY. Добавлен точный atom BINARY для plaintext, STARTTLS и защищённого состояния; RFC 3516 §4.1 требует его объявления при поддержке расширения.
- Новый независимый wire acceptance до STARTTLS, после переключения и после AUTHENTICATE PLAIN подтверждает BINARY во всех состояниях. Bob успешно вошёл по отдельному Linux runtime серверу; проверялись только протокол и независимый клиент, приложение Litterkeep не проверялось.
- Docker strict Clippy прошёл; 682 library + 1 CLI tests прошли, 1 UCD normalization corpus test ignored, doc-tests прошли. Windows cargo test --lib: 616 прошли, 1 ignored. Python acceptance py_compile, cargo fmt --check и git diff --check прошли; файл клиента 122 строки. Добавлен именованный runtime stage в docker/Dockerfile.linux-test, чтобы runtime acceptance действительно запускал production binary.
- Fixture ./data/g37-imap-binary-capability сохранена. Временный init/runtime container и все три созданных image tags удалены, отсутствие проверено. Исправлена только публикация уже поддерживаемой возможности; IMAP4rev2 и G17 остаются ACTIVE.

### 2026-09-27: G17 RFC 2971 IMAP ID extension, scoped PASS

- Добавлена типизированная RFC 2971 ID команда. Parser принимает NIL или список string/nstring пар, отвергает malformed list, дубликаты без учёта ASCII-регистра, более 30 пар, поле длиннее 30 октетов и значение длиннее 1024 октетов.
- Сервер объявляет ID во всех вариантах CAPABILITY и на запрос всегда отвечает `* ID NIL`, не сохраняя и не раскрывая client/build/host данные. Unit tests проверили форму/лимиты; независимый Linux STARTTLS peer проверил NIL, list, duplicate rejection, отсутствие untagged ID при BAD, NOOP recovery и capability transition.
- Rust 1.97 Docker strict Clippy прошёл; 686 library + 1 CLI tests прошли, один UCD normalization corpus test ignored, doc-tests прошли. Четыре целевых Windows tests, cargo fmt --check, git diff --check и Python py_compile прошли; acceptance client 127 строк.
- Fixture ./data/g38-imap-id-extension оставлена; временный init/runtime containers и оба созданных Docker images удалены, отсутствие проверено. Независимое wire acceptance не проверяло Litterkeep app; IMAP4rev2 и цель G17 остаются ACTIVE.

### 2026-09-27: G17 RFC 2971 ID synchronizing literal acceptance, scoped PASS

- RFC 2971 `string`/`nstring` допускает literal. Независимый wire-test выявил отказ общего receiver-а: он не допускал ID и считал marker только после пробела, хотя первый элемент ID-списка может начинаться сразу после `(`.
- Добавлен типизированный ID literal admission с теми же bounded limits; receiver выделяет открывающую скобку до marker и затем передаёт собранные octets typed parser-у. Unit regression проверяет marker у `(`. Независимый Linux STARTTLS acceptance теперь отправляет synchronizing literal отдельно в позиции поля и значения, проверяя `* ID NIL`.
- Rust 1.97 Docker test target: strict Clippy, 686 library + 1 CLI tests passed, 1 UCD corpus test ignored, doc-tests passed. `cargo fmt --check`, Python `py_compile` и `git diff --check` passed; acceptance client 161 строк.
- Fixture ./data/g38-imap-id-extension сохранена. Неудачная проверка до фикса оставила чистыми свои ресурсы; итоговые runtime/test containers и images удалены, отсутствие подтверждено. Linux-only reactor wire-path не тестировался на Windows; Litterkeep app не запускалось. Полный IMAP4rev2 и G17 остаются ACTIVE.

### 2026-09-27: G17 RFC 7888 LITERAL- for IMAP ID strings, scoped PASS

- RFC 7888 §3 разрешает non-synchronizing literal во всех IMAP командах, а LITERAL- ограничивает его 4096 октетами. Независимый peer теперь отправляет ID field и ID value в `{n+}` форме, передавая marker вместе с payload без ожидания continuation; проверяются capability ID/LITERAL- и приватный ответ `* ID NIL`.
- Python acceptance py_compile и git diff-check прошли; файл сценария 192 строки. Production release runtime образ собран на Rust 1.97 из текущего source, wire acceptance прошёл, контейнер и image удалены. Rust tests не повторялись: с T152 изменился только независимый acceptance-клиент; полный Rust suite T152 остаётся актуальным для неизменившегося server source.
- Fixture ./data/g38-imap-id-extension сохранена. Проверялся независимый peer, не Litterkeep app. Малые payload прошли; граничные 4096/4097 octets этим тестом не проверялись. Полный IMAP4rev2 и G17 остаются ACTIVE.

### 2026-09-27: G17 RFC 2971 ID wire size boundaries, scoped PASS

- Расширен независимый STARTTLS сценарий ID с `LITERAL-`: проверены допустимые границы field=30 и value=1024 октета, затем отказы field=31/value=1025 без untagged ID response. Две следующие NOOP команды подтвердили восстановление session state после обоих отказов.
- Production runtime image собран из неизменённого Rust source и удалён после PASS wire acceptance. Python `py_compile`, 210-строчный лимит acceptance и `git diff --check` проверены. Rust suite не перезапускался, так как в этом checkpoint менялся только независимый peer и документы.
- Fixture ./data/g38-imap-id-extension сохранена; временный runtime container и image удалены. Это не клиент Litterkeep и не полное IMAP4rev2 acceptance; G17 остаётся ACTIVE.

### 2026-09-27: G17 RFC 3030 typed BDAT syntax and unadvertised drain, PARTIAL

- Добавлена typed grammar `BDAT n [LAST]` с decimal size, zero-length chunk,
  case-insensitive LAST и overflow/malformed rejection. Bounded raw receiver
  тестирует partial TCP reads, произвольные binary octets, zero-size framing,
  over-budget discard и сохранение следующей pipelined command.
- Полноценные CHUNKING transaction, per-chunk acknowledgement, error recovery
  и взаимодействие с PIPELINING ещё не реализованы, поэтому capability в EHLO
  не менялась. Peer, приславший не объявленный BDAT, получает после exact-size
  drain ответ 502, а следующий NOOP получает 250. Независимый Linux wire
  acceptance прошёл на STARTTLS listener до TLS negotiation.
- Linux Docker Rust 1.97 strict Clippy прошёл; 705 library tests passed, один
  внешний UCD corpus test ignored, один CLI test и doc-tests passed. Python
  acceptance прошёл py_compile; `cargo fmt --check` и `git diff --check` прошли.
  Fixture `./data/acceptance-rfc3030-unadvertised-20260927` сохранена.
- Созданные для прогона container и test image удалены, отсутствие проверено.
  Это проверка typed parser и безопасного отказа, не реализация RFC 3030
  CHUNKING/BDAT, не BINARYMIME и не проверка клиента Litterkeep; G17 остаётся
  ACTIVE.

### 2026-09-27: G17 RFC 3030 CHUNKING message transaction, PARTIAL

- Reactor теперь владеет BDAT message transaction между chunks, принимает
  zero-length и промежуточные chunks с отдельным 250, сохраняет точную octet
  границу и передаёт message в существующий durable AppendMany путь только на
  LAST. Неуспешная команда или превышение размера дренирует объявленный payload,
  очищает накопленные message bytes и требует RSET до новой транзакции.
- EHLO теперь объявляет RFC 3030 CHUNKING. Независимый TLS SMTP клиент
  отправил нулевой chunk, два MIME message chunks и прочитал вложение через
  независимый TLS IMAP клиент. Содержимое attachment совпало побайтно;
  SHA-256: `34eb0bb669ce15c7df8cb3769c0a0d6ca91494fc041ab9de4e65cbf4ce696596`.
  Отдельный raw TLS peer подтвердил capability, exact drain при BDAT без
  MAIL/RCPT и сохранение границы после payload. Клиент Litterkeep не проверялся.
- Acceptance fixture `./data/acceptance-rfc3030-bdat-final-20260927` использует
  локальный bind mount; тестовые аккаунты созданы штатной командой init.
  Runtime и test containers/images удалены после acceptance. Docker Rust 1.97
  strict Clippy прошёл; 705 library tests и 1 CLI test прошли, один официальный
  UCD corpus test ignored из-за отсутствующего файла, doc-tests прошли. Также
  остаётся отдельный interoperability audit для прочих RFC 3030 failure codes;
  `BINARYMIME` не реализован. G17 остаётся ACTIVE, этот этап не является
  полным RFC 3030 acceptance.

### 2026-09-27: G17 RFC 3030 rejected chunk drain and RSET recovery, PARTIAL

- Независимый TLS acceptance отправил malformed message body с bare LF как
  `BDAT ... LAST`, получил 552 только после payload drain, затем успешно выполнил
  RSET и NOOP. Отдельная передача 26 214 401 октета подтвердила точный drain
  oversized chunk, 552 и такое же восстановление состояния.
- На одном свежем Linux runtime build прошли оба acceptance: positive
  Alice-SMTP-BDAT -> Bob-IMAP attachment byte comparison и negative
  rejected-content/oversize recovery. Python стандартные TLS SMTP/IMAP библиотеки
  и raw socket peer независимы от серверного Rust parser. Litterkeep клиент не
  проверялся.
- Runtime container и image удалены; fixture `./data/acceptance-rfc3030-bdat-negative-20260927` сохранена. Этот дополнительный прогон не менял Rust source и не заменяет полный RFC 3030 conformance suite.

### 2026-09-27: G17 RFC 3030 mandatory RSET after failed BDAT, PARTIAL

- RFC 3030 §2 audit выявил неверную семантику в предыдущем negative acceptance:
  оно считало немедленный NOOP после отказа BDAT допустимым. Этот ожидаемый ответ
  был неверен, поэтому тот acceptance не засчитывается как корректный recovery.
- Reactor получил отдельные failed/discard states. После отказа он дренирует
  chunks, уже стоящие в pipeline, отвергает команды до RSET и только после RSET
  возвращается к command state. Независимый TLS raw peer подтвердил два
  последовательных rejected BDAT chunks, отказ NOOP до RSET, затем RSET/NOOP;
  delivery acceptance повторно подтвердил invalid-LAST и 26 214 401-октетный
  over-limit drain с восстановлением.
- На Linux Rust 1.97 Docker gate прошли strict Clippy, 705 unit tests, 1 CLI
  test и doc-tests; один UCD corpus test ignored из-за отсутствующего файла.
  Runtime/test images и контейнер удалены. G17 остаётся ACTIVE; BINARYMIME и
  полный RFC 3030 conformance suite не проверялись.
- Повторный review обнаружил literal CRLF typo в fallback-ответе sequence error;
  wire-visible ветка не была достигнута acceptance. Литерал исправлен, strict
  Docker gate и свежие raw/SMTP-to-IMAP acceptance пройдены повторно. Этот
  fallback case отдельно не достигался клиентом и не заявляется как wire-tested.

### 2026-09-27: G17 ManageSieve literal Store mutations and reopen, scoped PASS T271

- Независимый TLS-клиент аутентифицировал Bob и отправил `PUTSCRIPT` с
  non-synchronizing literal-именем и synchronizing literal-исходником. Затем
  `RENAMESCRIPT` принял два non-synchronizing literal-имени, а `SETACTIVE`
  активировал новое имя; `LISTSCRIPTS` показал единственную ожидаемую запись.
- Тот же production Linux server container был перезапущен с тем же bind-mounted
  `./data/acceptance-managesieve-literal-store`. После restart `LISTSCRIPTS`
  сохранил новое активное имя, а `GETSCRIPT` вернул исходные байты без изменений.
  Это независимый RFC 5804 wire peer, не клиент Litterkeep.
- Windows Rust 1.97.1 `cargo test --all-targets --locked`: 807 library и 1 CLI
  test passed, 3 ignored; strict all-target Clippy прошёл. Python `py_compile`,
  `cargo fmt --check` и `git diff --check` прошли. Rust source не менялся;
  Linux runtime image собран из актуального source через cache hit, поэтому
  свежий Linux Rust suite не заявляется.
- T271 добавлен в acceptance matrix как scoped PASS. Test fixture оставлен;
  созданные runtime container и image удалены, отсутствие подтверждено.
  Обязательный SCRAM-SHA-1 и полный RFC 5804 профиль остаются незакрытыми,
  G17 остаётся ACTIVE.

### 2026-09-27: G17 implicit TLS composition for all mail listeners, scoped PASS T272

- Выделена именованная композиция TLS listener-ов в
  `src/reactor/server_entry.rs`; `src/reactor.rs` сокращён ниже ограничения
  300 строк. Linux CLI `serve-all-mail-tls` включает SMTP, IMAP, POP3 и
  ManageSieve в одном reactor-е и с общим владельцем Store.
- Независимый TLS peer проверил CA/SAN и handshake перед greeting-ом на каждом
  listener-е. SMTP EHLO/AUTH PLAIN, IMAP CAPABILITY/AUTHENTICATE PLAIN, POP3
  CAPA/AUTH PLAIN и ManageSieve greeting/AUTHENTICATE PLAIN прошли; plaintext
  upgrade-команды внутри TLS не рекламировались.
- Windows Rust 1.97.1: 807 library + 1 CLI tests passed, 3 ignored; fmt и
  strict Clippy прошли. Свежая Linux Rust 1.97.1 Docker-сборка из изменённого
  source: strict Clippy, 907 library + 1 CLI tests passed, 3 ignored. Новый
  независимый black-box скрипт прошёл py_compile и Linux wire acceptance.
- Fixture `./data/acceptance-all-implicit-tls-20260927` сохранена. Временный
  Docker runtime container и созданный image удалены, отсутствие проверено.
  Это не тест Litterkeep app. RFC 8314 применим здесь к submission, IMAP и
  POP3; ManageSieve implicit TLS является дополнительным режимом сервера, не
  заявлением о норме RFC. Полные протоколы и G17 остаются ACTIVE.

### 2026-09-27: G17 RFC 5804 AUTHENTICATE mechanism literals, scoped PASS T273

- RFC 5804 §2.1 требует `String` для SASL mechanism и optional initial
  response. AUTHENTICATE теперь принимает PLAIN mechanism в quoted,
  synchronizing literal и non-synchronizing literal формах; optional response
  может отсутствовать либо передаваться quoted/literal. Framing вынесен в
  отдельные именованные модули, без превышения лимита 300 строк.
- Независимый TLS peer успешно аутентифицировал Bob, отправив PLAIN mechanism
  и Base64 response как non-synchronizing literals. Неизвестный CRAM mechanism
  с literal response был отвергнут; следующий pipelined NOOP получил `OK`.
  Linux unit tests отдельно проверяют sync mechanism continuation и отказной
  framing. Litterkeep app не запускалось.
- Rust 1.97.1 Linux Docker: strict Clippy прошёл, 911 library + 1 CLI tests
  passed, 3 ignored. Windows fmt, strict Clippy и 807 library + 1 CLI tests
  passed; Linux-only reactor tests на Windows cfg-исключены. Python `py_compile`
  и независимый wire acceptance прошли.
- Fixture `./data/acceptance-managesieve-auth-mechanism-20260927` сохранена;
  временные container и test image удалены, отсутствие подтверждено. Этот
  checkpoint закрывает только literal форму механизма; обязательный
  SCRAM-SHA-1 и прочие открытые protocol gaps остаются, G17 ACTIVE.

### 2026-09-27: G17 RFC 5804 synchronizing AUTHENTICATE literals, scoped PASS T274

- Усилено именно wire-доказательство RFC 5804 §1.2: independent TLS client
  передал mechanism как synchronizing literal и получил continuation, затем
  передал PLAIN response вторым synchronizing literal и получил отдельный
  continuation перед payload. После этого Bob успешно аутентифицировался.
- В том же запуске CRAM с non-synchronizing literal response получил отказ,
  а следующий NOOP успешно завершился. SMTP, IMAP и POP3 проверки общего
  acceptance script также прошли.
- Rust source/tests не менялись с T273. Linux runtime image собран с cache hit
  на release source layer, поэтому новый Linux Rust suite не заявляется;
  авторитетный свежий Linux strict-Clippy/full-suite результат остаётся T273:
  911 library + 1 CLI tests, 3 ignored. Для этого acceptance прошли Python
  `py_compile`, `cargo fmt --check` и `git diff --check`.
- Fixture `./data/acceptance-managesieve-auth-sync-20260927` сохранена;
  временные runtime container и созданный image удалены. Peer независимый,
  Litterkeep app не проверялось; SCRAM-SHA-1 и общий G17 остаются открытыми.

### 2026-09-27: G17 RFC 5804 challenge-response synchronizing literal, scoped PASS T275

- Закрыт отдельный framing-вариант после SASL challenge. Для PLAIN без
  initial-response сервер выдаёт пустой challenge; независимый STARTTLS peer
  отправил synchronizing literal marker, получил `OK "ready for literal data"`
  и лишь затем передал payload. Bob успешно аутентифицирован. Тест также
  сохраняет проверки отмены challenge и повторного входа.
- Linux receiver unit теперь проверяет sync continuation; Python acceptance
  проверяет тот же обмен на живом Linux server. Свежий Rust 1.97.1 Docker build,
  strict Clippy и полный тестовый набор прошли: 911 library + 1 CLI tests,
  3 ignored. Windows fmt, strict Clippy и 807 library + 1 CLI tests прошли,
  3 ignored; Python `py_compile` прошёл.
- Fixture `./data/acceptance-managesieve-challenge-sync-20260927` сохранена.
  Созданные для этапа Docker container и test image удалены, отсутствие
  проверено. Acceptance использовал независимый протокольный peer, а не
  Litterkeep app. SCRAM-SHA-1 остаётся обязательным незакрытым пробелом;
  полный профиль G17 остаётся ACTIVE.

### 2026-09-28: G18 POP3 RFC 5034 AUTH failure state restoration, scoped PASS T276

- Независимый Linux STARTTLS peer выбрал `USER bob` и проверил, что после
  отказных AUTH состояний он сохраняется: неподдерживаемый механизм, пустой и
  некорректный initial response, cancellation, некорректный continuation,
  неверные credentials и отсутствующий account. После этого валидный по
  RFC 1939 40-октетный неверный `PASS` получил `authentication failed`, а не
  `USER required`; затем новый `USER` и контрольный PLAIN вход завершились
  успешно. Секрет читался из fixture-файла и не передавался в argv.
- Добавлен отдельный 104-строчный black-box сценарий и обновлена матрица
  `docs/protocol-coverage.md`. Windows Rust 1.97.1 fmt, strict Clippy и тесты
  прошли: 807 library + 1 CLI, 3 ignored. Python `py_compile` и независимый
  wire acceptance прошли. Linux Rust layers в Docker были cache hits, поэтому
  новый Linux Rust test run не заявляется; Linux runtime peer использовал
  release binary из неизменённого Rust source.
- Fixture `./data/acceptance-pop3-sasl-prior-user-20260927` сохранена.
  Созданные runtime container и test image удалены, отсутствие проверено.
  Это независимый POP3 peer, не Litterkeep app и не закрытие других SASL
  механизмов; полный G18 остаётся ACTIVE.

### 2026-09-28: G18 RFC 2183 unknown disposition parameter handling, scoped PASS T330

- `Content-Disposition` разбирает параметры независимо: неизвестный charset у
  RFC 2231 `filename*` не теряет известные disposition и `size=12`; дубликаты
  одного имени не разрешаются выбором первого или последнего значения.
- Добавлены unit-регрессии с quoted semicolon, неизвестным charset и повтором
  параметра. Независимый Python IMAP STARTTLS acceptance подтвердил BODYSTRUCTURE
  с disposition/SIZE и точное сохранение исходного RFC822 literal.
- Rust 1.97.1: fmt, strict all-target Clippy, `cargo test --locked --all-targets`
  прошли (915 library + 1 CLI, 4 ignored); py_compile и diff check прошли.
  Использованы уже имеющиеся Docker images, новый тестовый container удалён.
- Ограничение: проверен независимый клиент, не Litterkeep app. Это scoped
  acceptance RFC 2183 §2.8, не завершение registry coverage или G18; цель остаётся
  ACTIVE.

### 2026-09-28: G18 RFC 2183 unknown disposition fallback, scoped PASS T331

- Неизвестный `Content-Disposition` type теперь проецируется как `attachment`,
  как требует RFC 2183 §2.8; параметры, включая `filename`, сохраняются.
- Unit-тесты проверяют fallback и параметр. Независимый IMAP STARTTLS acceptance
  проверил BODYSTRUCTURE для неизвестного типа, сохранение filename и неизменность
  исходного RFC822 literal.
- Rust 1.97.1: fmt, strict all-target Clippy, all-target tests прошли
  (916 library + 1 CLI, 4 ignored); Python compile и diff check прошли.
  Новый тестовый контейнер удаляется после проверки, образы переиспользованы.
- Это scoped MIME/IMAP acceptance независимым клиентом, не Litterkeep app
  interoperability и не закрытие полной MIME registry coverage; G18 остаётся
  ACTIVE.

### 2026-09-28: G18 RFC 2183 size parameter syntax, scoped PASS T332

- Проверка Content-Disposition типизирует `size` и принимает только unquoted
  последовательность одной или более ASCII-цифр, как задано RFC 2183 §2.7.
  Невалидный параметр исключается независимо от соседнего корректного `filename`.
- Unit-регрессии проверили нецифровые, quoted и RFC 2231 формы и сохранение
  ведущих нулей;
  независимый IMAP STARTTLS acceptance подтвердил, что BODYSTRUCTURE не содержит
  `SIZE=12x`, но содержит filename, а RFC822 literal остаётся точным.
- Rust 1.97.1 fmt, strict all-target Clippy, all-target tests прошли
  (919 library + 1 CLI, 4 ignored); Python compile и diff check прошли. Docker
  Linux wire acceptance прошёл при Cargo target внутри контейнера, созданный
  контейнер затем удалён, образы переиспользованы.
- Ограничение: RFC date-time синтаксис для creation-date/modification-date/
  read-date остаётся непроверенным; независимый peer, не Litterkeep app.
  G18 остаётся ACTIVE.

### 2026-09-28: G18 RFC 2183 date disposition parameters, scoped PASS T333

- `creation-date`, `modification-date`, `read-date` публикуются только из
  обязательной quoted-формы с допустимой Gregorian датой/временем и numeric
  timezone. Weekday, если передан, проверяется относительно локальной даты.
- Добавлены unit-регрессии для всех трёх имён, malformed date, named zone,
  unquoted значения и неправильного weekday. Независимый IMAP STARTTLS
  acceptance подтвердил проекцию трёх валидных значений и отбрасывание
  невозможной даты, сохранив filename и исходный RFC822 literal.
- Общий RFC 5322 baseline parser теперь отвергает weekday, расходящийся с датой;
  Rust 1.97.1 fmt, strict Clippy и all-target tests прошли (923 library +
  1 CLI, 4 ignored); Python compile, diff check и Linux wire acceptance прошли.
  Docker использовал существующие образы и одноразовый Cargo target в контейнере;
  созданный контейнер удалён.
- Leap-second `:60` сохраняется и подтверждён в date projection; календарный
  SEARCH использует представимую соседнюю секунду без смены дня. Некоторые
  obsolete RFC 822 формы и Litterkeep app interop не проверены. G18 ACTIVE.

### 2026-09-28: G18 RFC 822 numeric-zone obsolete years, scoped PASS T334

- Обработчик date-time принимает obsolete two-digit years с RFC 5322 §4.3 pivot
  (00-49 -> 2000-2049, 50-99 -> 1950-1999) и three-digit years как 1900+year.
  Weekday сверяется после нормализации года; RFC 2183 numeric timezone остаётся
  обязательной, поэтому named obsolete zones не разрешены.
- Unit-регрессии проверяют обе границы pivot, year `123` и отклонение короткого
  года; независимый IMAP STARTTLS acceptance возвращает BODYSTRUCTURE с датой
  `97` и проверяет byte-exact RFC822 FETCH.
- Rust 1.97.1 fmt, strict Clippy и all-target tests прошли (924 library +
  1 CLI, 4 ignored); Python compile/diff check и Linux wire acceptance прошли.
  Использованы существующие Docker images и ephemeral Cargo target; контейнер
  удалён.
- Это не полная obsolete RFC 822 date-time грамматика, Litterkeep app interop не
  проверен; G18 остаётся ACTIVE.

### 2026-09-28: G18 RFC 5322 date-time lexical widths, scoped PASS T335

- `Date` parser ограничивает day одной/двумя ASCII-цифрами и hour/minute/second
  ровно двумя цифрами; seconds остаются optional, `60` поддержан по RFC.
  Обновлена общая граница IMAP SEARCH и RFC 2183 disposition date validation.
- Unit и независимый IMAP STARTTLS BODYSTRUCTURE acceptance отвергают
  трёхзначный day, однозначные компоненты времени и трёхзначный hour; валидный
  adjacent filename сохраняется, RFC822 literal совпадает побайтно.
- Rust 1.97.1 fmt, strict Clippy, all-target tests прошли (925 library +
  1 CLI, 4 ignored); Python compile и diff check прошли. Linux wire acceptance
  прошёл на существующих Docker images, созданный контейнер удалён.
- Это ограниченный RFC 5322 numeric-timezone профиль; obsolete варианты кроме
  numeric-year и прочие RFC 2183 gaps остаются. G18 ACTIVE.

### 2026-09-28: G18 RFC 822 CFWS comments in MIME dates, scoped PASS T336

- Общий date-time parser удаляет корректные RFC 822 comments до проверки
  календарных компонентов; nested comments между компонентами сохраняются как
  допустимый CFWS. Незакрытый comment приводит к отказу. Требование RFC 2183 к
  числовой timezone не менялось.
- Unit-регрессии проверяют допустимый вложенный CFWS и отказ от незакрытого
  comment. Независимый Python 3.14 IMAP STARTTLS peer проверил BODYSTRUCTURE и
  побайтный RFC822 FETCH у Linux Docker сервера. Это не проверка приложения
  Litterkeep и не полная проверка obsolete date-time grammar.
- Windows Rust 1.97.1: fmt, Python compile, all-target tests прошли
  (927 library + 1 CLI, 4 ignored). Linux Rust 1.97.1: fmt, strict Clippy и
  all-target tests прошли (1036 library + 1 CLI, 4 ignored). Использованы
  существующие Docker images; созданный сервисный container удалён, новые
  images не создавались. G18 остаётся ACTIVE.

---

[GOAL.md](../../GOAL.md) · [Навигация по документации](../README.md)
