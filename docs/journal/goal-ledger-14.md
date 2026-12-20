# Goal ledger, часть 14 из 27

Фрагмент хронологического журнала [GOAL.md](../../GOAL.md): записи 360-388
в исходном порядке файла. Записи отражают состояние на дату записи.

### 2026-09-25: G17 RFC 2047 encoded-text grammar checkpoint

- Encoded-word decoder проверяет RFC 2047 `encoded-text` до B/Q decoding:
  допускаются только непустые печатные ASCII octets, кроме SP и `?`. Пустой
  B/Q payload, raw whitespace/control и raw non-ASCII отклоняются; encoded Q
  octet вида `=01` остаётся валидным. Невалидное слово в header projection
  остаётся видимым исходным текстом.
- PASS: Windows Rust 1.97.1 `cargo fmt --check`, `cargo test --all-targets
  --locked` (373 библиотечных теста, 1 тест бинаря), strict Clippy и
  `git diff --check`. Docker Linux Rust 1.97.1 release build, strict Clippy,
  414 библиотечных тестов, 1 тест бинаря и doc-tests.
- Новые grammar проверки unit-only, без независимого сетевого клиента.
  `docker ps -a` сохранил только `litterkeep-g12-phone`; сборочный test-stage
  автоматически удаляет временный build container.
- RFC 2047 phrase-context restrictions для Q punctuation пока не проверяются
  общим decoder-ом, так как его API не получает синтаксический контекст.
  G17 остаётся RUNNING.

### 2026-09-25: G17 Windows-1252 MIME charset checkpoint

- Добавлен отдельный типизированный профиль IANA `windows-1252`: декодируются
  все значения октета, включая таблицу C1; RFC 2231 filename и MIME body
  поиска IMAP SEARCH проверены на байтах `80 96` -> `€–`. Принимается только
  каноническое имя `windows-1252`, браузерный псевдоним `cp1252` намеренно не
  считается зарегистрированной MIME-меткой.
- PASS: Windows Rust 1.97.1: `cargo fmt --check`, `cargo test --all-targets
  --locked` (371 библиотечных тестов, 1 тест бинаря), strict Clippy и
  `git diff --check`. Docker Linux Rust 1.97.1: 412 библиотечных тестов,
  1 тест бинаря и doc-tests; образ `litterkeep-linux-test:latest` собран.
- Новые charset, RFC 2231 и SEARCH проверки unit-only; независимое сетевое
  подключение и интеграция клиента Litterkeep для этого профиля не проверялись.
  `docker ps -a` оставил только сохранённый `litterkeep-g12-phone`; временный
  тестовый контейнер запущен с `--rm`. G17 остаётся RUNNING.

### 2026-09-25: G17 RFC 2231 extended payload checkpoint

- Extended parameter payload теперь принимает только RFC 2231 attribute-char
  либо percent-encoded octet; hex digits в escape соответствуют ABNF RFC
  (заглавные A-F). Raw tspecials, апострофы payload, повреждённые escapes и
  строчные hex digits отвергаются отдельным decoder-ом.
- Regressions сохраняют valid UTF-8 filename и смешанные quoted/unquoted
  continuation segments, а также проверяют language-delimited initial value.
  Новые проверки unit-only, независимый сетевой сценарий не выполнялся.
- PASS: Windows Rust 1.97.1 cargo test --all-targets --locked (368 тестов
  библиотеки, 1 тест бинаря), strict Clippy, fmt и diff check. Docker Linux
  Rust 1.97.1 release build, strict Clippy, 409 тестов библиотеки и 1 тест
  бинаря.
- Ограничения: MIME API не сохраняет и не валидирует language tag; charset
  декодируется только поддерживаемым явным allowlist, пустой charset поэтому
  не может быть представлен как Unicode. G17 остаётся RUNNING.

### 2026-09-25: G17 MIME parameter grammar checkpoint

- MIME structured parser теперь проверяет attribute/value grammar RFC 2045 §5.1:
  имена параметров должны быть допустимыми RFC 2231 attribute-char, некавыченные
  значения должны быть непустыми token, а tspecials разрешены только внутри
  quoted-string. Неэкранированная внутренняя кавычка и пустое некавыченное
  значение отвергаются; пустое quoted значение остаётся допустимым.
- RFC 2231 continuation допускает начальную секцию 0 и канонические следующие
  номера без ведущих нулей. Regressions также проверяют escaped DQUOTE,
  boundary-like quoted value и сохранение RFC 2231 filename continuation.
  Новые случаи пока подтверждены unit tests, независимый сетевой сценарий
  не запускался.
- PASS: Windows Rust 1.97.1 cargo test --all-targets --locked (366 тестов
  библиотеки, 1 тест бинаря), strict Clippy, fmt и diff check. Linux Docker
  Rust 1.97.1 release build, strict Clippy, 407 тестов библиотеки и 1 тест
  бинаря.
- Docker test-stage собран с --rm. После сборки в docker ps -a оставлен только
  litterkeep-g12-phone; G17 остаётся RUNNING.

### 2026-09-25: G17 MIME structured-value token checkpoint

- Общий MIME parser теперь удаляет вложенные RFC comments вне quoted-string и
  требует для Content-Type две непустые token-части `type/subtype`, разделённые
  ровно одним slash. Неизвестные корректные пары сохраняются в typed `Other`,
  malformed token-ы отвергаются. Sieve vacation использует тот же parser и
  общий comment scanner без дублирования обработки.
- Unit regressions проверяют comments вокруг slash, вложенные/незакрытые
  comments, скобки в quoted parameter, ошибочные media-type token-ы и прежний
  RFC 2231 filename continuation. Сетевой клиент для этих новых MIME случаев
  не запускался.
- PASS: Windows Rust 1.97.1 `cargo test --all-targets --locked` (364 теста
  библиотеки, 1 тест бинаря), strict Clippy, fmt и diff check. Docker Linux
  Rust 1.97 release build, strict Clippy, 405 тестов библиотеки и 1 тест бинаря.
- Docker build завершился с `--rm`; `docker ps -a` содержит только
  `litterkeep-g12-phone`. Временных контейнеров этапа не осталось. G17 остаётся
  RUNNING.

### 2026-09-25: G17 Sieve composite MIME transfer checkpoint

- RFC 2045 §6.4 запрещает base64 и quoted-printable для составных `multipart/*`
  и `message/*` entity. Vacation MIME validator теперь разбирает Content-Type
  в typed `MediaType`, удаляя разрешённые RFC comments вне quoted-string;
  классифицирует все `message/*` как составные и отвергает такие CTE. Повторный
  Content-Type тоже отклоняется. Multipart с 7bit остаётся допустимым, если
  проходит line/octet checks.
- Regression проверяет multipart mixed/related и message partial с запрещённой
  кодировкой, комментарий между type и slash, quoted boundary с круглыми
  скобками, допустимый multipart 7bit и duplicate Content-Type. Это unit
  CHECKSCRIPT coverage, без независимого сетевого ManageSieve клиента.
- PASS: Windows Rust 1.97.1 `cargo test --all-targets --locked` (361 тест),
  strict Clippy, fmt и diff check. Linux Docker Rust 1.97 release build,
  strict Clippy и 402 теста.
- Docker test-stage собран с `--rm`. Runtime-контейнеры не запускались;
  после сборки `docker ps -a` содержит только `litterkeep-g12-phone`, образ
  `litterkeep-linux-test:latest` обновлён. G17 остаётся RUNNING.

### 2026-09-25: G17 Sieve vacation MIME line profile checkpoint

- Проверка `:mime` выделена в отдельный MIME validator. Для 7bit проверяются
  ASCII, запрет NUL, только CRLF и предел 998 октетов на строку; для Base64 и
  quoted-printable проверяются корректные CRLF, допустимые wire octets и предел
  76 символов. Quoted-printable также отвергает сырые завершающие пробелы и
  пробел перед soft line break. Основа: RFC 2045 §§2.7, 6.7, 6.8.
- Regressions проверяют точную границу 998, превышение 999, превышение 76 для
  обеих кодировок, NUL, bare LF, повреждённый escape и trailing whitespace.
  Это unit-level validation, не независимая ManageSieve-сетевая проверка.
- PASS: Windows Rust 1.97.1 `cargo test --all-targets --locked` (360 тестов),
  strict Clippy, fmt и diff check. Linux Docker Rust 1.97 release build,
  strict Clippy и 401 тест.
- Test-stage собран с `--rm`, runtime-контейнеры не запускались; проверка
  `docker ps -a` оставила только `litterkeep-g12-phone`. G17 остаётся RUNNING.

### 2026-09-25: G17 Sieve vacation MIME transfer validation checkpoint

- `:mime` validation проверяет не только имя Content-Transfer-Encoding, но и
  декодируемость фактического body общим MIME decoder-ом. Duplicate CTE и
  unsupported 8bit/binary отклоняются; Base64 decoder больше не принимает
  данные после padding или ненулевые padding bits.
- Regressions проверяют повреждённый base64/QP, не-ASCII body под 7bit,
  duplicate CTE и повреждённый padding. Это unit-level CHECKSCRIPT validation;
  независимая ManageSieve-сетевая проверка именно этих отказов не запускалась.
- PASS: Windows Rust 1.97.1 `cargo test --all-targets --locked` (359 тестов),
  strict Clippy, fmt и diff check. Linux Docker Rust 1.97 release build,
  strict Clippy и 400 тестов.
- Docker build использовал test stage без именованного runtime-контейнера;
  после сборки `docker ps -a` содержит только `litterkeep-g12-phone`, образ
  `litterkeep-linux-test:latest` обновлён. G17 остаётся RUNNING.

### 2026-09-25: G17 RFC 5230 vacation history compaction checkpoint

- Vacation suppression journal компактизируется перед превышением лимита 8 MiB:
  учитываются только committed transaction IDs, для каждого ключа сохраняется
  последняя запись, просроченные claims удаляются, а при нехватке места
  oldest-first удаляются записи, сохраняя минимум 1000 identities по RFC 5230
  §4.2. Ниже этого минимума Store отказывает в новой записи, не теряя историю.
- Замена snapshot защищена temp/backup recovery. Тесты покрывают выбор
  committed/latest записей, истечение срока, oldest-first границу 1000 и
  восстановление прерывания по обе стороны публикации файла.
- PASS: Windows Rust 1.97.1 `cargo test --all-targets --locked` (358 тестов),
  strict Clippy, fmt и diff check. Docker Linux Rust 1.97 release build,
  strict Clippy и 399 тестов.
- Контейнеры не создавались. Проверка `docker ps -a` оставила только
  `litterkeep-g12-phone`; образ `litterkeep-linux-test:latest` обновлён.
  Физический отказ файловой системы в ходе `sync`/`rename` не симулировался.
  G17 остаётся RUNNING.

### 2026-09-25: G17 RFC 5230 vacation implementation checkpoint

- Реализованы typed parser/validator/executor для единственного `vacation`
  action, ManageSieve capability, RFC response generation, MIME/UTF-8 encoding,
  safety suppression и Store enqueue с durable history. Исходная доставка
  сохраняет implicit keep; ошибка enqueue после её commit не запрашивает у SMTP
  повтор исходного письма и журналируется в stderr.
- Локальные regressions: 9 parser/validator/message tests и 2 Store tests
  подтверждают MIME guards, UTF-8 response, автоматические/списочные guards,
  исходную доставку и suppression после reopen. Полный test suite выявил и
  исправил три regression: тест длины QP учитывал CR из CRLF, а старые тесты
  считали `require "vacation"` неизвестной capability.
- После исправлений Windows Rust 1.97.1 `cargo test --all-targets --locked`
  проходит (355 тестов), strict Clippy и fmt проходят. Docker Rust 1.97 Linux
  test-target проходит 396 тестов и release build. В `docker ps -a` остался
  только `litterkeep-g12-phone`; transient containers не создавались.
- RFC 5230 §4.5 проверен по первичному тексту: auto-reply требует адрес
  владельца в To/Cc/Bcc/Resent-*; конечный RCPT и `:addresses` являются
  дополнительными способами распознать адрес владельца, а `:addresses` не
  сужает список. Unit и сетевой regressions покрывают это правило.
- Linux black-box acceptance в `./data/g17-sieve-vacation-rfc45`: активный
  ManageSieve script получил три письма, два на supplemental `:addresses` alias
  и одно на не принадлежащий владельцу адрес; Linux queue-drain передал ровно
  один generated response независимому SMTP peer с `MAIL FROM:<>`. После
  перезапуска IMAP подтвердил все три оригинала у Bob. Python-клиенты независимы
  от реализации. Оба временных Docker контейнера удалены; оставлен только
  `litterkeep-g12-phone`. G17 остаётся RUNNING.

### 2026-09-25: G17 vacation history capacity checkpoint

- Уточнён RFC 5230 §4.2 capacity gate: отдельный recovery regression создаёт
  1000 committed response identities при максимальных разрешённых размерах
  account, sender и identity, затем читает все 1000 обратно. Ещё один regression
  добавляет оборванный tail и проверяет его удаление при сохранении claim.
- PASS: Windows Rust 1.97 `cargo test --all-targets --locked` (343 tests),
  strict Clippy, format и diff check. Linux Docker Rust 1.97 test target
  (384 tests), strict Clippy и release build. Runtime-контейнеры не создавались;
  в Docker остался только `litterkeep-g12-phone`.
- Это подтверждает только ёмкость и recovery журнала. Полная vacation action,
  удаление старых записей по сроку/лимиту, response generation и сетевой
  acceptance не реализованы.

### 2026-09-25: G17 durable vacation suppression foundation

- Store теперь имеет typed запрос generated vacation-ответа и append-only
  `journal/vacation-history.log`. Claim с account, envelope sender и response
  identity записывается до общей Store commit-точки, виден только для
  committed transaction ID и восстанавливается после reopen. Generated
  RFC822 blob и outbound job с `MAIL FROM:<>` используют ту же транзакцию.
- Regression покрывает подавление в пределах срока до и после reopen,
  повтор после истечения, другой response identity и сбой после записи claim,
  но до commit: после recovery job отсутствует, повтор разрешён.
- PASS: Windows Rust 1.97 `cargo test --all-targets --locked` (341 tests),
  strict Clippy, format и diff check. Linux Docker Rust 1.97 test target
  (382 tests), strict Clippy и release build. Новых runtime-контейнеров не
  создавалось; `docker ps -a` содержит только сохранённый
  `litterkeep-g12-phone`.
- Это storage foundation, не RFC 5230 vacation implementation: Sieve parser и
  executor пока не создают такой запрос; normalization response identity,
  days policy bounds, loop/list/daemon guards, MIME generation и сетевой
  ManageSieve -> SMTP -> IMAP acceptance остаются обязательными.

### 2026-09-25: G17 generated Sieve-response payload foundation

- Store получил отдельную границу `enqueue_outbound_payload`: она фиксирует
  собственный immutable RFC822 blob и outbound job общей transaction commit
  точкой, но не создаёт mailbox link. Queue journal кодирует null reverse-path
  как токен `<>`, чтобы whitespace replay не терял пустое `MAIL FROM`.
- Regression проверяет байт-в-байт payload и null sender до/после Store reopen
  и queue transition. Linux-only end-to-end Store->outbound service test
  передал generated body независимому SMTP peer, который потребовал ровно
  `MAIL FROM:<>`; доставка завершилась успешно.
- PASS: Windows Rust 1.97 `cargo test --all-targets --locked` (338 tests),
  strict Clippy, format и `git diff --check`. Docker Linux Rust 1.97 test target
  (379 tests), strict Clippy и release build. Временных контейнеров не было;
  `litterkeep-g12-phone` сохранён.
- Это только payload/transport foundation. `vacation` всё ещё не реализован и
  не рекламируется; durable response suppression, RFC 5230 limits/loop guards,
  response generation и ManageSieve acceptance остаются следующими задачами.

### 2026-09-25: G17 RFC 5228 same-mailbox delivery checkpoint

- Добавлен Store-level regression: два одинаковых `fileinto` не дают runtime
  error, создают одну mailbox entry и переживают reopen. Независимый acceptance
  исполняет два одинаковых `fileinto :copy`; IMAP reader требует ровно одно
  сообщение в INBOX и `Invoices` и сравнивает полные RFC822 bytes.
- PASS: Windows Rust 1.97, 336 тестов, strict Clippy, fmt, diff check и Python
  compile. Linux Docker Rust 1.97, strict Clippy и 376 тестов. Независимый
  ManageSieve -> SMTP -> IMAP acceptance в `./data/g17-sieve-same-mailbox`
  исполнил повторный `fileinto :copy`, потребовал ровно одно сообщение в INBOX
  и `Invoices` и подтвердил равенство полных RFC822 bytes. Временный контейнер
  удалён, `litterkeep-g12-phone` сохранён. Litterkeep app integration не
  проверялась. G17 остаётся RUNNING.

### 2026-09-25: G17 RFC 3894 Sieve copy checkpoint

- Реализованы `fileinto :copy` и `redirect :copy` с typed actions, обязательным
  `require "copy"`, дополнительным `require "fileinto"` для fileinto и
  обновлённым ManageSieve capability. Оба действия сохраняют implicit keep;
  unit regression также проверяет, что последующий `discard` всё ещё отменяет
  его.
- PASS: Windows Rust 1.97, 335 тестов и strict Clippy. Linux Docker Rust 1.97,
  strict Clippy и 375 тестов. Независимый ManageSieve -> SMTP -> IMAP acceptance
  в `./data/g17-sieve-copy-verified` сравнил полные RFC822 bytes письма в INBOX
  и `Invoices`; bytes совпали. `redirect :copy` проверен на уровне плана, не на
  внешнем SMTP peer. Временный контейнер удалён; `litterkeep-g12-phone`
  сохранён. Интеграция приложения Litterkeep не проверялась. G17 остаётся
  RUNNING.

### 2026-09-25: G17 RFC 5230 vacation gap inventory

- Сверен RFC 5230 §§4-5 с Sieve executor и durable outbound queue. `vacation`
  отсутствует и не объявляется. Его нельзя безопасно реализовать одной
  parser-командой: response payload должен быть отдельным от исходного blob,
  а история подавления должна быть durable и привязана к sender и ответу.
  Дополнительные требования и future acceptance перечислены в
  `docs/sieve-coverage.md`.
- Это inventory checkpoint, не реализация vacation и не PASS реализации.
  Отдельный durable response payload добавлен в более позднем checkpoint
  сверху; suppression journal, semantic guards и сетевой acceptance остаются
  обязательными до включения capability.

### 2026-09-25: G17 RFC 5228 envelope-test checkpoint

- Добавлен базовый Sieve `envelope` с typed `from`/`to`, ADDRESS-PART,
  comparator и обязательным `require "envelope"`; subaddress-проекции требуют
  также `require "subaddress"`. SMTP MAIL FROM до trace и исходный RCPT TO,
  сопоставленный локальному mailbox, передаются Store owner-ом до executor-а.
  Null reverse-path сравнивается пустой строкой независимо от ADDRESS-PART.
  ManageSieve greeting и CAPABILITY используют единый актуальный список.
- PASS: Windows Rust 1.97.1, 333 теста, strict Clippy, fmt, diff check и Python
  compile. Linux Docker Rust 1.97: strict Clippy и 373 теста. Независимый
  ManageSieve -> SMTP -> IMAP acceptance доставил письмо в `Invoices` с
  проверкой SMTP RCPT TO; MIME `To` при этом является другой group-form
  строкой. Проверка выполнена в `./data/g17-sieve-envelope`. Временный контейнер
  удалён, `litterkeep-g12-phone` сохранён. Приложение Litterkeep не проверялось.
  G17 остаётся RUNNING.

### 2026-09-25: G17 RFC 5228 multiline-string checkpoint

- Sieve lexer теперь распознаёт `text:` как многострочную строку, сохраняет
  CRLF, снимает ровно один dot-stuffing octet, поддерживает разрешённый
  hash-comment перед телом и ограничивает размер результата. Bracket-comment в
  заголовке literal, неверный separator и отсутствующий terminator отклоняются.
- PASS: Windows Rust 1.97.1, 329 тестов, strict Clippy, fmt, diff check и Python
  compile. Linux Docker Rust 1.97: strict Clippy и 369 тестов. Независимый TLS /
  SASL ManageSieve CHECKSCRIPT принял многострочную строку и отклонил literal
  без terminator в `./data/g17-sieve-multiline`. Временный контейнер удалён,
  `litterkeep-g12-phone` сохранён. SMTP -> Sieve -> IMAP проверка семантики
  matcher-а с фактическим входящим письмом ещё не выполнялась. G17 остаётся
  RUNNING.

### 2026-09-25: G17 RFC 5228 redirect address checkpoint

- Sieve `redirect` static validation теперь принимает только один корректный
  mailbox по RFC 5322: `addr-spec` или quoted phrase с `<addr-spec>`. Общий
  parser отвергает mailbox lists, source routes и group syntax. Unit tests и
  независимый ManageSieve CHECKSCRIPT проверяют допустимую форму и отказы.
- PASS: Windows Rust 1.97.1, fmt, 327 тестов, strict Clippy, Python compile и
  diff check. Linux Docker Rust 1.97: strict Clippy и 367 тестов. Независимый
  ManageSieve -> SMTP -> IMAP acceptance прошёл в
  `./data/g17-sieve-redirect-address`. Временный контейнер удалён,
  `litterkeep-g12-phone` сохранён. Доставку redirect во внешний SMTP и
  интеграцию с Litterkeep не проверяли. G17 остаётся RUNNING.

### 2026-09-25: G17 RFC 5228 comment line-ending checkpoint

- Lexer сначала проверяет весь Sieve source: NUL запрещён, CR и LF допустимы
  только парой. Hash-comment следует ABNF и обязан завершаться CRLF; достижение
  EOF внутри такого комментария является ошибкой. Block-comment также не может
  скрывать одиночный line ending или NUL. Unit regressions и независимый
  ManageSieve CHECKSCRIPT проверяют корректный CRLF и отказ на bare LF.
- PASS: Windows Rust 1.97.1, fmt, 326 тестов, strict Clippy, Python compile и
  diff check. Linux Docker Rust 1.97: strict Clippy и 366 тестов. Независимый
  ManageSieve -> SMTP -> IMAP acceptance прошёл в `./data/g17-sieve-comment-crlf`.
  Временный контейнер удалён, `litterkeep-g12-phone` сохранён. Litterkeep app
  integration не проверялась. G17 остаётся RUNNING.

### 2026-09-25: G17 RFC 5228 empty header strings checkpoint

- Static validation больше не отвергает пустые элементы в `header` и
  `address` string-list: пустой `:contains` key совпадает с существующим
  значением, пустой `:is` key не совпадает с непустым значением, а отсутствующий
  header не совпадает даже с пустым key. Пустое/невалидное имя header в тесте
  не вызывает ошибку скрипта и просто не совпадает. Unit regressions и
  независимый ManageSieve CHECKSCRIPT покрывают эти границы.
- PASS: Windows Rust 1.97.1, fmt, 325 тестов, strict Clippy, Python compile и
  diff check. Linux Docker Rust 1.97: strict Clippy и 365 тестов. Независимый
  ManageSieve -> SMTP -> IMAP acceptance прошёл в
  `./data/g17-sieve-empty-header-strings`. Временный контейнер удалён,
  `litterkeep-g12-phone` сохранён. Litterkeep app integration не проверялась.
  G17 остаётся RUNNING.

### 2026-09-25: G17 RFC 5228 header-name whitespace checkpoint

- Общий MIME header parser нормализует SP/HTAB перед `:` в имя поля вместо
  отказа на ранее допустимой для Sieve форме. Исходный raw header не меняется.
  Unit test закрепляет normalized name/value; независимый клиент отправляет
  `Subject \t:`, проверяет Sieve fileinto delivery через IMAP и подтверждает
  через FETCH, что wire bytes сохранены.
- PASS: Windows Rust 1.97.1, fmt, 324 теста, strict Clippy, Python compile и
  diff check. Linux Docker Rust 1.97: strict Clippy и 364 теста. Независимый
  ManageSieve -> SMTP -> IMAP acceptance прошёл в
  `./data/g17-sieve-header-colon-wsp-verified`. Временный контейнер удалён,
  `litterkeep-g12-phone` сохранён. Litterkeep app integration не проверялась.
  G17 остаётся RUNNING.

### 2026-09-25: G17 RFC 5228 fileinto capability checkpoint

- Static validation теперь требует `require "fileinto"` для каждого
  поддерживаемого `fileinto` action; scripts без capability отвергаются до
  создания DeliveryPlan. Unit regression и независимый ManageSieve CHECKSCRIPT
  проверяют отрицательный случай. Тот же клиент загружает допустимый script,
  отправляет письмо через SMTP и подтверждает folder delivery через IMAP.
- PASS: Windows Rust 1.97.1, fmt, 323 теста, strict Clippy, Python compile и
  diff check. Linux Docker Rust 1.97: strict Clippy и 363 теста; независимый
  ManageSieve -> SMTP -> IMAP acceptance прошёл в `./data/g17-sieve-fileinto-require`.
  Временный контейнер удалён, `litterkeep-g12-phone` сохранён. Прямое подключение
  Litterkeep не проверялось. G17 остаётся RUNNING.

### 2026-09-25: G17 RFC 5228 header whitespace checkpoint

- Sieve `header` теперь обрезает ведущие и завершающие SP/HTAB перед MIME
  декодированием и сравнением. Regression проверяет `:is` со значением,
  обрамлённым обоими видами whitespace; профиль обновлён со ссылкой на RFC
  5228 §5.7.
- PASS: Windows Rust 1.97.1, fmt, 323 теста, strict Clippy и diff check.
  Linux Docker Rust 1.97: strict Clippy и 363 теста. Stage использует
  `./data/g17-sieve-rfc2047`; контейнер test target завершился, иных временных
  контейнеров не создавалось. Прямое подключение Litterkeep не проверялось.
  G17 остаётся RUNNING.

### 2026-09-25: G17 RFC 5228 header charset comparison checkpoint

- Sieve `header` сравнивает RFC 2047 header text после общей MIME-декодировки
  в Unicode/UTF-8. Unit regression проверяет совместное декодирование
  ISO-8859-1 и UTF-8 encoded-word в Subject. Независимый acceptance расширен:
  ManageSieve загружает фильтр с Unicode условием `café☃`, Alice отправляет
  RFC 2047-кодируемое SMTP-письмо, а Bob подтверждает доставку в `Invoices`
  через IMAP.
- PASS: Windows Rust 1.97.1, fmt, 322 теста и strict Clippy; Python fixture
  compile и diff check. Linux Docker Rust 1.97: strict Clippy и 362 теста.
  Независимый ManageSieve -> SMTP -> IMAP сценарий прошёл. Рабочий каталог
  `./data/g17-sieve-rfc2047`; временный контейнер удалён, `litterkeep-g12-phone`
  сохранён. Прямое подключение Litterkeep не проверялось. G17 остаётся RUNNING.

### 2026-09-25: G17 RFC 5228 octet glob checkpoint

- `:matches` теперь токенизирует pattern по UTF-8 octets: базовые
  `i;octet`/`i;ascii-casemap` считают `?` одним octet, а `\*`/`\?` после
  Sieve lexical unescape становятся буквальными wildcard-символами. Добавлены
  matcher tests для многобайтного UTF-8, обоих comparator-ов и literal `*`;
  составной Sieve test включает header, escaped glob, subaddress и fileinto.
- PASS: Windows Rust 1.97.1, fmt, 321 тест, strict Clippy, Python compile и
  diff check. Linux Docker Rust 1.97: strict Clippy и 361 тест. Независимый
  ManageSieve -> SMTP -> IMAP acceptance с Subject `invoice* [invoice] paid`
  активировал reordered script и доставил письмо в `Invoices`. Первый прогон
  выявил неверный acceptance pattern без завершающего wildcard; исправленный
  шаблон и весь acceptance прошли на новом чистом stage
  `./data/g17-sieve-glob-octets-verified`. Контейнер удалён,
  `litterkeep-g12-phone` сохранён. G17 остаётся RUNNING.

### 2026-09-25: G17 RFC 5228 address-test semantics checkpoint

- Sieve `address` теперь игнорирует неадресные поля, поддерживает обязательные
  address-list headers вместе с полями `Resent-*` и переиспользует RFC 5322
  parser из MIME. Адреса членов group участвуют в сравнении, название группы
  нет; добавлены unit regressions для Subject, Resent-To и группы.
- PASS: Windows Rust 1.97.1, fmt, 318 тестов, strict Clippy, Python compile и
  diff check. Linux Docker Rust 1.97: strict Clippy и 358 тестов. Независимый
  ManageSieve -> SMTP -> IMAP acceptance прошёл с group-form заголовком To и
  фактической доставкой по subaddress; контейнер удалён, `litterkeep-g12-phone`
  сохранён. Stage `./data/g17-sieve-address-rfc`. Litterkeep app integration
  не проверялась. G17 остаётся RUNNING.

### 2026-09-25: G17 RFC 5228 address-tag ordering checkpoint

- Sieve `address` теперь разбирает `ADDRESS-PART`, `MATCH-TYPE` и
  `COMPARATOR` в любом порядке до позиционных списков. Каждая опция может
  встретиться один раз; конфликтующие дубликаты отклоняются. Выделен отдельный
  `address_options.rs`, файл содержит 66 строк.
- PASS: Windows Rust 1.97.1, fmt, 315 тестов, strict Clippy, Python compile и
  diff check. Linux Docker Rust 1.97: strict Clippy и 355 тестов. Независимый
  ManageSieve STARTTLS acceptance проверил переставленные теги в CHECKSCRIPT;
  активный script с перестановкой реально маршрутизировал SMTP письмо, которое
  было прочитано через IMAP. Stage `./data/g17-sieve-address-option-order`.
  Временный контейнер удалён, `litterkeep-g12-phone` сохранён. Интеграция с
  приложением Litterkeep не проверялась. G17 остаётся RUNNING.

### 2026-09-25: G17 RFC 5233 subaddress checkpoint

- `:user`/`:detail` теперь распознаются как `subaddress` extension и требуют
  `require "subaddress"`; ManageSieve greeting и CAPABILITY сообщают
  `fileinto subaddress`. Принятая политика выделяет detail по первому `+`:
  адрес без separator не совпадает с `:detail`, а `user+@domain` совпадает с
  пустой строкой. Ограничения отражены в protocol coverage.
- PASS: Windows Rust 1.97.1, fmt, 314 тестов, strict Clippy, Python compile и
  diff check. Linux Docker Rust 1.97: strict Clippy и 354 теста. Независимый
  ManageSieve STARTTLS-клиент проверил greeting, CHECKSCRIPT до/после require,
  literal upload и активацию; SMTP -> Sieve -> IMAP delivery в `Invoices`
  прошла. Stage `./data/g17-sieve-subaddress`. Временный контейнер удалён,
  `litterkeep-g12-phone` сохранён. Интеграция с приложением Litterkeep не
  проверялась. G17 остаётся RUNNING.

---

[GOAL.md](../../GOAL.md) · [Навигация по документации](../README.md)
