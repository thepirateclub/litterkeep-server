# Goal ledger, часть 26 из 27

Фрагмент хронологического журнала [GOAL.md](../../GOAL.md): записи 694-715
в исходном порядке файла. Записи отражают состояние на дату записи.

### 2026-09-28: G18 RFC 5322 obsolete timezone profile split, scoped PASS T337

- IMAP `SENT*` использует перечисленные RFC 5322 §4.3 зоны: UT/GMT,
  EST/EDT, CST/CDT, MST/MDT, PST/PDT и military A-I/K-Z. Военные зоны
  и неизвестные 3-5-буквенные alphabetic zone names нормализуются к `-0000`
  согласно RFC-рекомендации без out-of-band данных; J и malformed/overlong
  имена отвергаются.
- RFC 2183 date-параметры используют отдельную typed numeric-only policy и
  продолжают отвергать буквенные зоны. Unit tests и независимый IMAP STARTTLS
  проверили UTC date boundary, точный SENTON набор, BODYSTRUCTURE omission и
  неизменность RFC822 octets.
- Windows Rust 1.97.1: fmt, strict Clippy и all-target tests прошли
  (931 library + 1 CLI, 4 ignored). Независимые Python peers запускались на
  Windows против сервера в Linux Docker; это не проверка Litterkeep app.
- Linux Rust 1.97.1: fmt, strict Clippy и all-target tests прошли
  (1040 library + 1 CLI, 4 ignored). Существующие Docker images переиспользованы,
  созданные containers удалены, images не создавались. G18 остаётся ACTIVE.

### 2026-09-28: G18 RFC 7888 LITERAL+ и доставка BYE, scoped PASS T338

- IMAP теперь рекламирует полный `LITERAL+` вместо `LITERAL-`. Marker остаётся
  стандартным `{n+}`: non-synchronizing LOGIN/SEARCH аргументы bounded 64 KiB,
  APPEND bounded общим APPENDLIMIT 25 MiB. Размер проверяется до выделения
  receiver buffer; oversized non-sync команда получает `BYE [TOOBIG]`.
- Независимый Python STARTTLS peer проверил CAPABILITY до/после TLS, literal
  LOGIN и SEARCH, APPEND payload больше 4096 octets и точные FETCH bytes,
  MULTIAPPEND; oversized APPEND marker без передачи payload получил `BYE
  [TOOBIG]`. Первая wire-проверка нашла, что termination закрывала сессию до
  передачи BYE. Исправлен lifecycle: протокольный отказ сначала flush-ит
  ответ и TLS close-notify, затем освобождает lease.
- Windows Rust 1.97.1: fmt, strict Clippy и all-target tests прошли
  (931 library + 1 CLI, 4 ignored). Linux Rust 1.97.1: fmt, strict Clippy,
  all-target tests прошли (1040 library + 1 CLI, 4 ignored), release binary
  собран. Независимый Python клиент тестировал Linux Docker сервер, это не
  проверка приложения Litterkeep. Fixture `./data/g18-literal-plus-20260928`
  оставлен; одноразовый container удалён, image не создавался.
- G18 остаётся ACTIVE; поддержка не рекламируемых буквальных форм, полный
  IMAP4rev2 и остальные протокольные RFC gaps продолжают проверяться.

### 2026-09-28: G18 SMTP DSN coverage audit, scoped GAP T339

- Повторно проверен путь RFC 3461 от SMTP parser до local delivery: `RCPT TO`
  параметры не сохраняются в transaction/envelope, запрос AppendMany переносит
  только recipient strings, а durable queue принимает recipient без DSN
  attributes. Поэтому RFC 3461 не рекламируется и не реализуется объявлением
  capabilities или частичным приёмом `NOTIFY`/`ORCPT`.
- Независимая parser-проверка уже фиксирует `RCPT TO ... NOTIFY=SUCCESS` как
  `UnsupportedParameter`; wire-клиентская проверка именно SMTP `555` в этом
  этапе не запускалась. Существующий внутренний outbound RFC 3464 DSN не
  доказывает входящую ESMTP DSN поддержку.
- Контейнеров/образов Litterkeep в Docker inventory нет; другие контейнеры и
  образы сохранены. Это аудит пробела, не PASS реализации RFC 3461.
- G18 остаётся ACTIVE. Для полного DSN нужны per-recipient typed attributes,
  долговечный формат с безопасной совместимостью/recovery, разбор NOTIFY и
  ORCPT, MAIL RET/ENVID, связанные правила генерации и wire acceptance.

### 2026-09-28: G18 RFC 1870 SIZE MAIL line allowance, scoped PASS T340

- Исправлен calculation command receiver limit: RFC 1870 добавляет 26 октетов
  для `SIZE=<1..20 digits>`, и этот allowance суммируется с 10 октетами
  SMTPUTF8 и 16 октетами BINARYMIME. Восемь комбинаций теперь выбираются через
  typed enum и exhaustive `match`; регистр параметров сохраняет RFC
  case-insensitivity.
- Тесты проверяют границы SIZE=538, SIZE+SMTPUTF8=548,
  SIZE+BINARYMIME=554, combined=564, а также ровно 538-октетную командную
  строку. Windows Rust 1.97.1 all-target: 933 library + 1 CLI, 4 ignored;
  fmt и strict Clippy прошли. Linux Rust 1.97.1 Docker all-target:
  1042 library + 1 CLI, 4 ignored; fmt и strict Clippy прошли.
- Независимый Python STARTTLS peer проверил на реальном Linux runtime строки
  размером ровно 538/564 октета (receiver пропускает к parser-у, который
  отвечает 555 на дополнительный неизвестный параметр) и 539/565 октетов
  (receiver возвращает 500); NOOP после каждого ответа получил 250. Также
  повторно проверены базовые 512/513. Это не interop с приложением Litterkeep.
  Docker использовал существующий `rust:1.97-bookworm`; тестовый runtime
  container остановлен и отсутствует, новый image не создавался. Linux build
  artifacts оставлены в `./data/g18-smtp-size-line-linux/target`, отдельные
  runtime/bootstrap fixtures в `./data/g18-smtp-size-line-wire`.
- G18 остаётся ACTIVE; это не закрывает прочие SMTP, IMAP, POP3, MIME, Sieve и
  ManageSieve пробелы.

### 2026-09-28: G18 RFC 6856 UTF8 USER capability, scoped PARTIAL T341

- POP3 CAPA теперь заявляет `UTF8 USER`, а grammar USER/PASS разрешает корректный
  UTF-8 в аргументе при сохранении общей границы 255 октетов для строки и
  40 символов для credential. Остальные команды остаются ASCII-профиля.
- Добавлены Rust regressions для multibyte аргументов, предела символов и
  запрета high-bit текста в остальных командах. Независимый Python STARTTLS
  peer подтвердил capability, UTF-8 USER/PASS до UTF8, USER после UTF8,
  восстановление после неудачной проверки через AUTH PLAIN, STAT и QUIT.
- Проверка независимым POP3 клиентом не означает интероперабельность Litterkeep.
  RFC 6856 §2.2 SASLprep canonical mapping для USER пока отсутствует; учётные
  имена сохраняют текущую точную идентичность, поэтому этап отмечен PARTIAL.
  Legacy charset conversion и другие пробелы RFC 6856 остаются открытыми.
- Docker использовал существующий `rust:1.97-bookworm`, новый образ не создавался.
  Временный runtime container остановлен, удалён через `--rm`, отсутствие и
  закрытие порта проверяются. Тестовые данные этапа находятся в `./data`.
- G18 остаётся ACTIVE.

### 2026-09-28: G18 RFC 4013 USER identity mapping, scoped PARTIAL T342

- POP3 USER/PASS use SASLprep RFC 4013 query profile. New account identities are
  stored with the stored profile, and common local login / SMTP mailbox routing
  uses the same prepared key. Unit checks cover compatibility mapping, duplicate
  canonical keys, prohibited input, delivery route equality, and Postmaster.
- Acceptance bootstrap now generates 20 random bytes as 40 hex characters, so
  fresh credentials fit POP3 PASS's RFC 1939 maximum. Existing persisted secrets
  remain unchanged on repeated initialization: a pre-change fixture with 48-char
  secrets was re-initialized by the Linux binary with created=0/existing=4 and
  its credential-file SHA-256 stayed identical. These old passwords remain too
  long for USER/PASS until separately changed; AUTH PLAIN remains available.
- Independent Linux STARTTLS peer logged into canonical account `pop` by USER
  `ｐｏｐ` plus the valid 40-character PASS, then read STAT and QUIT. The same
  peer checked invalid UTF-8 credentials, UTF8 mode after USER, AUTH PLAIN retry,
  and the advertised `UTF8 USER` capability. This is not Litterkeep app interop.
- No legacy account/mailbox-key migration is provided when SASLprep changes the
  old stored identity. New account creation scans existing PHC/SCRAM keys and
  refuses a canonical collision without rewriting a legacy record. Such old
  identities need a separate safe migration procedure; therefore this
  checkpoint remains PARTIAL. Legacy charset conversion also remains open.
- Windows Rust 1.97.1 strict fmt/Clippy/all-target tests pass (940 library,
  1 CLI, 4 ignored). Linux Docker Rust 1.97.1 strict fmt/Clippy/all-target tests
  pass (1049 library, 1 CLI, 4 ignored) and release build passes. Runtime
  container used `--rm` and was verified absent; no image created. Artifacts are
  isolated under `./data/g18-pop3-saslprep-identity-linux` and
  `./data/g18-pop3-saslprep-identity-wire`.
- G18 остаётся ACTIVE.

### 2026-09-28: IMAP coverage documentation consistency checkpoint

- Сверена матрица IMAP с unit coverage `parses_every_base_rfc_9051_search_key`,
  SEARCH evaluator and UTF8 tokenizer tests. Исправлены устаревшие заявления,
  будто базовые SEARCH keys отсутствуют и UTF8=ACCEPT не реализован.
- Уточнено, что покрытие базовых ключей не означает полного SEARCH/ESEARCH
  профиля, а IMAP4rev2 и дополнительные extensions по-прежнему не заявлены.
- Счётчик charset labels синхронизирован с независимой SMTP -> IMAP wire
  проверкой: 42 labels. Windows Rust 1.97.1 `cargo test --lib imap::` прошёл:
  137 passed. Reactor session tests на Windows не запускались, потому что этот
  reactor-набор не входит в Windows lib-test target. Код протокола не менялся;
  этот checkpoint не является реализационным этапом и не закрывает IMAP4rev2.

### 2026-09-28: G18 RFC 5804 script-name validation and LISTSCRIPTS framing, T353 PARTIAL

- Store теперь проверяет script names по RFC 5804/Net-Unicode: управляющие C0/C1,
  U+2028/U+2029, начальный BOM и неназначенные Unicode 17.0.0 scalars запрещены;
  128 Unicode characters принимаются. Slash больше не запрещён произвольным
  filesystem-style правилом.
- `LISTSCRIPTS` сериализует имена как quoted strings с экранированием quote и
  backslash. Независимый TLS peer проверил Unicode/special-name round-trip,
  CRLF response injection rejection и границу 128/129 символов.
- Windows Rust 1.97.1 all-target tests: 968 library + 1 CLI, 4 ignored; fmt и
  strict Clippy прошли. Linux Rust 1.97.1 all-target tests: 1081 library + 1 CLI,
  4 ignored; strict Clippy и release build прошли. Litterkeep app не проверялось.
- Docker использовал существующий `rust:1.97-bookworm`; временные контейнеры
  удалены и отсутствие проверено, образ не создавался. Артефакты и bootstrap
  аккаунты этапа изолированы в `./data/g18-managesieve-script-names-linux`.
- NFC output recommendation и private-use guidance RFC 5198 остаются открыты;
  этап ограничен указанным именовым профилем, полный ManageSieve не объявляется.

### 2026-09-28: G18 RFC 5198 NFC ManageSieve script names, T354 PARTIAL

- Проверка имён и NFC-канонизация выделены в `src/store/sieve_script_name.rs`.
  Все операции Store разрешают входные варианты через Unicode 17 NFC; выдача
  `LISTSCRIPTS` и новые snapshot-файлы содержат канонические имена.
- Старые decomposed snapshot-файлы открываются с NFC-ключами. Если прежние
  имена схлопываются в один ключ, загрузка явно завершается ошибкой, а не
  перезаписывает скрипт. Unit-тесты проверяют aliases, migration, collision и
  повторное открытие.
- Независимый TLS-клиент загружает decomposed имя, получает скрипт через тот
  же decomposed alias и проверяет NFC-форму в `LISTSCRIPTS`.
- Windows Rust 1.97.1 `cargo test --locked --all-targets`: 971 library + 1 CLI
  прошли, 4 ignored; fmt и strict Clippy прошли. В Linux Rust 1.97.1 all-target
  тестах прошли 1084 library + 1 CLI, 4 ignored; strict Clippy и release build
  также прошли.
- Независимый STARTTLS клиент проверил decomposed upload, GETSCRIPT по alias,
  NFC listing и повторное чтение после перезапуска сервера. Runtime container
  остановлен и проверен отсутствующим; Rust image с исходным ID переиспользован,
  новые образы не создавались. Артефакты изолированы в
  `./data/g18-managesieve-script-names-linux`.
- Не закрыты private-use guidance RFC 5198, interoperability с приложением и
  полный профиль ManageSieve.

### 2026-09-28: G18 SCRAM-SHA-256 cryptographic foundations, T355 PARTIAL

- Без новых production dependencies добавлены собственные safe-Rust
  SHA-256, HMAC-SHA-256 и одноблочный PBKDF2-HMAC-SHA-256. Вычислительная
  стоимость KDF ограничена 200000 итерациями.
- Проверки используют SHA-256 vectors RFC 6234, HMAC vectors RFC 4231 и
  PBKDF2 vector RFC 7914 §11. Сверены пустое/короткое/многоблочное сообщение,
  границы padding, миллион октетов и HMAC ключ длиннее hash block.
- Windows Rust 1.97.1 all-target: 977 library + 1 CLI passed, 4 ignored;
  fmt и strict Clippy прошли. Linux Rust 1.97.1 all-target: 1090 library +
  1 CLI passed, 4 ignored; strict Clippy и release build также прошли.
- Использован существующий image `rust:1.97-bookworm` с ID
  `sha256:0e2bcaef56d041a486784e54104a81aebe0da44bd03019bd70bc0401e42e4a97`;
  контейнеры тестов одноразовые (`--rm`), новый image не создавался. Артефакты
  этапа оставлены только в `./data/g18-scram-sha256-foundation`.
- Это криптографическая основа, не поддержка SCRAM-SHA-256: verifier storage,
  state machine, протокольный wire acceptance и channel binding пока отсутствуют;
  механизм не рекламируется.

### 2026-09-28: G18 SCRAM-SHA-256 verifier and record, T356 PARTIAL

- Добавлены `ScramSha256Verifier` и независимый versioned
  `litterkeep-scram-sha256-v1` record. Пароль подготавливается SASLprep до KDF;
  SaltedPassword выдаётся bounded PBKDF2-HMAC-SHA-256 с локальным диапазоном
  4096..200000 итераций. Proof проверяется constant-time сравнением StoredKey;
  ServerKey формирует ответную подпись.
- Unit regression воспроизводит опубликованный RFC 7677 §3 SCRAM-SHA-256 пример:
  соль, client proof и server signature; отдельные проверки покрывают неверный
  proof, SASLprep equivalents, пределы password/cost, строгий parse и record
  encode/reopen round trip.
- Windows Rust 1.97.1 all-target: 984 library + 1 CLI passed, 4 ignored;
  fmt и strict Clippy прошли. Linux Rust 1.97.1 all-target: 1097 library +
  1 CLI passed, 4 ignored; strict Clippy и release build прошли. Артефакты
  этапа размещены в `./data/g18-scram-sha256-verifier`; использован прежний
  Docker image, временные контейнеры удалены, новый image не создавался.
- Отдельный record ещё не подключён к Accounts Store, ManageSieve command
  lifecycle или protocol capability. Сквозной wire exchange, TLS resumption
  policy и SCRAM-SHA-256-PLUS/channel binding не подтверждены; механизм не
  рекламируется.

### 2026-09-28: G18 SCRAM-SHA-256 Accounts owner storage, T357 PARTIAL

- Создание аккаунта сохраняет SHA-256 SCRAM verifier в отдельном sidecar рядом
  с действующими password и SCRAM-SHA-1 записями. При миграции старого аккаунта
  sidecar появляется только после успешной проверки пароля; неверный пароль его
  не создаёт. Ошибка создания очищает обе SCRAM-записи.
- Типизированный запрос bounded storage-worker channel загружает verifier через
  Accounts owner; Debug-представление запроса/ответа скрывает credential.
- Windows Rust 1.97.1 `cargo test --locked --all-targets`: 985 library + 1 CLI
  прошли, 4 ignored; fmt и strict Clippy прошли. Linux Rust 1.97.1 all-target:
  1098 library + 1 CLI прошли, 4 ignored; strict Clippy и release build прошли.
- Использован существующий Docker image `rust:1.97-bookworm`, ID
  `sha256:0e2bcaef56d041a486784e54104a81aebe0da44bd03019bd70bc0401e42e4a97`;
  disposable-контейнеры с `--rm` отсутствуют, новые images не создавались.
  Артефакты тестового этапа изолированы в `./data/g18-scram-sha256-accounts`.
- Это интеграция хранения, не поддержка wire-протокола: ManageSieve SASL state
  machine пока не подключена, механизм не рекламируется; PLUS/channel binding и
  независимый SCRAM клиент не проверялись.

### 2026-09-28: G18 ManageSieve SCRAM-SHA-256 TLS wire, T358 PASS

- SCRAM-SHA-256 подключён через typed ManageSieve AUTHENTICATE command, bounded
  initial/continuation framing и отдельные session transitions. Credential lookup
  проходит через typed request ограниченного Accounts owner worker-а.
- SHA-256 обмен формирует server-first nonce challenge, проверяет canonical
  Base64, `n,,` channel-binding input, точный nonce, 32-октетный client proof и
  mutual server signature. Ошибка proof возвращает server-final
  `e=invalid-proof`; отмена и невалидные кадры сбрасывают SASL state.
- TLS-only capability после TLS объявляет `PLAIN SCRAM-SHA-1 SCRAM-SHA-256`;
  до STARTTLS SASL список остаётся пустым. Независимый Linux implicit-TLS peer
  прошёл SHA-256 success, signature, invalid proof, UNAUTHENTICATE и NOOP recovery;
  SHA-1 peer также прошёл. Отдельный STARTTLS peer подтвердил capability
  transitions, но SHA-256 authentication поверх STARTTLS отдельно не запускал.
- Windows Rust 1.97.1 all-target: 988 library + 1 CLI passed, 4 ignored; fmt и
  strict Clippy прошли. Linux Rust 1.97.1 all-target: 1101 library + 1 CLI
  passed, 4 ignored; strict Clippy и release build прошли. Python peers прошли
  `py_compile` и wire acceptance.
- Переиспользован установленный Docker image `rust:1.97-bookworm` с ID
  `sha256:0e2bcaef56d041a486784e54104a81aebe0da44bd03019bd70bc0401e42e4a97`;
  временные контейнеры с `--rm` отсутствуют, новый image не создавался.
  Артефакты и runtime fixture находятся в `./data/g18-scram-sha256-managesieve`.
- Это acceptance независимого Python клиента, а не Litterkeep app. SCRAM-SHA-256
  PLUS/channel binding и фактический SHA-256 exchange через STARTTLS остаются
  открытыми; общий профиль ManageSieve и цель G18 остаются ACTIVE.

### 2026-09-28: G18 ManageSieve SCRAM-SHA-256 через STARTTLS, T359 PASS

- Независимый peer расширен режимом `--starttls`: до upgrade он проверяет
  отсутствие SASL механизмов, посылает STARTTLS и валидирует серверный
  сертификат; после upgrade проверяет secure greeting и полный SCRAM-SHA-256
  обмен. Клиент независимо рассчитывает proof и сверяет server signature.
- Linux runtime acceptance прошёл на существующем release binary Rust 1.97.1
  внутри установленного `rust:1.97-bookworm`; валидный proof, неверный proof,
  UNAUTHENTICATE и NOOP recovery подтверждены. `python -m py_compile` прошёл.
- Использована существующая runtime fixture `./data/g18-scram-sha256-managesieve`.
  Тестовый контейнер `litterkeep-g18-scram-sha256-starttls` остановлен и
  проверен отсутствующим; image не создавался. Другие запущенные контейнеры
  не изменялись.
- Это проверка независимого тестового клиента, а не приложения Litterkeep.
  SCRAM-SHA-256-PLUS/channel binding и application interoperability остаются
  неподтверждёнными; общий профиль ManageSieve и цель G18 остаются ACTIVE.

### 2026-09-28: G18 ManageSieve MAXREDIRECTS capability, T360 PASS

- RFC 5804 defines `MAXREDIRECTS` as the per-evaluation redirect-action limit.
  The evaluator's existing value 16 now has one exported constant shared by
  normal `redirect` and `redirect :copy`, and ManageSieve publishes the exact
  `"MAXREDIRECTS" "16"` capability in every capability block.
- A focused Rust boundary test proves that 16 actions execute and action 17
  fails with typed `RedirectLimit`. An independent Python STARTTLS peer confirms
  capability presence before TLS, after TLS, after PLAIN authentication, after
  UNAUTHENTICATE, and on explicit CAPABILITY; it also passes the existing TLS
  and authentication transitions.
- Windows Rust 1.97.1 all-target: 989 library + 1 CLI passed, 4 ignored; fmt and
  strict Clippy passed. Linux Rust 1.97.1 all-target: 1102 library + 1 CLI
  passed, 4 ignored; strict Clippy and release build passed. Python 3.14.7
  `py_compile` and `git diff --check` passed.
- Reused existing `rust:1.97-bookworm` image ID
  `sha256:0e2bcaef56d041a486784e54104a81aebe0da44bd03019bd70bc0401e42e4a97`
  and `./data/g18-scram-sha256-managesieve` build/runtime fixtures. Disposable
  build/runtime containers are absent; no image was created. Other running
  containers were not modified.
- This closes capability reporting and its boundary evidence only; broader
  Sieve/ManageSieve profiles and Litterkeep app interoperability remain open.
  G18 remains ACTIVE.

### 2026-09-28: G18 ManageSieve SCRAM-SHA-256-PLUS integration, T361 PASS

- `ServerTls` exposes the RFC 9266 `tls-exporter` value only after a completed
  TLS 1.3 handshake, using `EXPORTER-Channel-Binding`, empty context and 32-byte
  output. Other protocol versions and pre-handshake states return unavailable.
- A separate rustls client/server handshake independently derives the same
  exporter bytes; a pending ClientHello test verifies no binding is exposed
  before completion. ManageSieve now has typed SHA-256-PLUS command/FSM paths,
  advertises PLUS only when TLS exporter bytes are available, parses only
  `p=tls-exporter,,`, and validates canonical `c=` against the exact GS2 header
  plus exporter before proof verification. Unit coverage verifies valid proof,
  server signature and rejection with a different exporter.
- Windows Rust 1.97.1 all-target: 992 library + 1 CLI passed, 4 ignored; fmt
  and strict Clippy passed. Linux Rust 1.97.1 all-target: 1105 library + 1 CLI
  passed, 4 ignored; fmt, strict Clippy and release build passed. The existing
  `rust:1.97-bookworm` image ID is unchanged; the disposable container was
  removed with `--rm`, no image was created. Cargo target/cache live under
  `./data/g18-scram-sha256-managesieve/plus-target` and `cargo-home`.
- A separate Rustls client completed implicit-TLS ManageSieve against the Linux
  release server, verified the CA chain and TLS 1.3, checked PLUS advertisement,
  bound canonical `c=` to its RFC 9266 exporter, sent a valid proof, and verified
  the server signature. The peer reuses this crate's tested SHA/HMAC/PBKDF2
  helpers, so it is an independent transport peer, not an independent crypto
  oracle. The disposable runtime container is absent; no image was created.
- T361 is PASS for server-side PLUS and the independent live wire exchange.
  Litterkeep app interoperability remains unverified; G18 stays ACTIVE.

### 2026-09-28: G19 POP3 SCRAM-SHA-256, T362 PASS

- POP3 parses and advertises `SCRAM-SHA-256` only after TLS. Its typed AUTH
  flow reads the dedicated verifier through the bounded Accounts owner, checks
  the RFC 7677 proof, sends server-final, waits for acknowledgement, and only
  then requests the maildrop snapshot. Failed proof never authenticates.
- Windows Rust 1.97.1 all-target: 994 library + 1 CLI passed, 4 ignored; fmt,
  strict Clippy and `git diff --check` passed. Linux Rust 1.97.1 all-target:
  1107 library + 1 CLI passed, 4 ignored; fmt, strict Clippy and release build
  passed. Python 3.14 syntax check passed.
- Independent Python STARTTLS acceptance verifies CAPA before/after TLS and
  USER/transaction states, preserves SCRAM-SHA-1 invalid-proof/retry/lease
  scenarios, and completes SCRAM-SHA-256 with mutual proof, server signature,
  cancellation recovery, maildrop access and lease reuse. Legacy fixture
  verifier is provisioned by a successful USER/PASS login before testing. Existing `rust:1.97-bookworm`
  image reused; disposable runtime container removed and verified absent; no
  image created. Artifacts remain under `./data/g19-pop3-scram-linux`.
- T362 is PASS for POP3 SCRAM-SHA-256 and the tested STARTTLS exchange.
  POP3 PLUS, other mechanisms and Litterkeep app interoperability remain
  unverified; G19 stays ACTIVE.

### 2026-09-28: G19 POP3 SCRAM-SHA-256 implicit-TLS wire, T363 PASS

- A separate Python peer validates the server certificate against the local CA,
  then receives greeting only after implicit TLS, checks the TLS CAPA mechanism
  list, independently calculates SCRAM-SHA-256 client proof and server
  signature, accesses the maildrop with STAT and closes via QUIT. An old
  acceptance account's verifier is first created by normal USER/PASS over the
  same verified implicit-TLS listener.
- `python -m py_compile` passes. Live acceptance passes against the Linux Rust
  1.97.1 release server in the existing `rust:1.97-bookworm` image. The
  disposable listener container is absent, no image was created, and existing
  fixtures/build cache remain under `./data/g19-pop3-scram-linux`.
- T363 is PASS for this implicit-TLS exchange only. It does not establish
  Litterkeep app interoperability or POP3 SCRAM-SHA-256-PLUS support; G19 stays
  ACTIVE.

### 2026-09-28: G14 RFC 9394 PARTIAL SEARCH/FETCH checkpoint, T383 PASS

- IMAP now parses RFC 9394 oldest/newest rank ranges, returns ESEARCH PARTIAL
  with compact UID/sequence sets or NIL, applies SAVE to only returned matches
  (except the COUNT interaction), and applies UID FETCH PARTIAL after filtering
  the requested UID set. FETCH \Seen mutation is limited to returned messages.
  PARTIAL is advertised only after both SEARCH and UID FETCH wire paths exist.
- Windows Rust 1.97.1 full suite: 1004 library + 1 CLI passed, 4 ignored;
  strict all-target Clippy, formatting and Python 3.14 syntax checks pass.
  Linux Rust 1.97.1 Docker suite: 1124 library + 1 CLI passed, 4 ignored;
  strict Clippy and release build pass.
- Independent `tests/blackbox/imap_partial.py` STARTTLS acceptance verified
  capability, positive/reverse/negative ranges, NIL, partial SAVE and UID FETCH
  Seen behavior against the Linux server. Existing Rust image was reused; both
  temporary containers were removed and absence verified; no image was created.
  Runtime and build artifacts are under `./data/g22-imap-partial-live` and
  `./data/g22-imap-partial-linux`.
- T383 covers the tested RFC 9394 semantics only. Full RFC 9051 compatibility
  and Litterkeep app interoperability remain unverified; G14 stays RUNNING.

### 2026-09-28: G14 RFC 9755 UTF8=ACCEPT capability discovery, T384 PASS

- Advertised `UTF8=ACCEPT` in all IMAP CAPABILITY states after auditing the
  implemented mailbox-name, internationalized APPEND, FETCH ENVELOPE and
  mode-gated UTF-8 response paths. Capability discovery does not imply
  `UTF8=ONLY`, IMAP4rev2, or full RFC 9755 conformance.
- Independent STARTTLS acceptance checks capability before STARTTLS, after TLS
  and LOGIN, and after ENABLE; APPEND with an internationalized header is
  refused before ENABLE and accepted after it. The same test checks UTF-8
  mailbox CREATE/LIST and FETCH ENVELOPE projection. Existing APPEND acceptance
  was updated to require the capability and retain its legacy/enabled checks.
- Windows Rust 1.97.1 full suite: 1004 library + 1 CLI passed, 4 ignored;
  strict Clippy/fmt and Python syntax pass. Linux Rust 1.97.1 Docker suite:
  1124 library + 1 CLI passed, 4 ignored; strict Clippy and release build pass.
- Linux runtime uses `./data/g22-imap-utf8-capability`; test/release artifacts
  reuse `./data/g22-imap-partial-linux`. Existing Rust image reused; temporary
  containers removed and verified absent; no image created.
- T384 proves capability discovery and the listed extension paths only.
  Remaining RFC 9755 requirements, IMAP4rev2 and Litterkeep app interoperability
  remain unverified; G14 stays RUNNING.

### 2026-09-29: G18 Sieve syntax case-insensitivity, T403 PASS

- RFC 5228 §2.4.1 requires non-string tokens to ignore ASCII case and quoted or
  multiline strings to remain case-sensitive. Sieve commands, tests,
  capabilities, match/address/size tags and comparator identifiers now pass
  through typed enums before AST construction. User string values are retained
  unchanged.
- Regression tests parse and execute mixed/upper-case HEADER, FILEINTO and
  ADDRESS paths and preserve exact `Invoices/2026` folder spelling.
- Windows Rust 1.97.1 full suite: 1045 library + 1 CLI passed, 4 ignored;
  focused parser tests, strict all-target Clippy, rustfmt and diff check pass.
- Follow-up Linux acceptance: an independent Python ManageSieve peer verifies
  STARTTLS, PLAIN auth, CHECKSCRIPT acceptance for mixed-case syntax and
  rejection of an unknown required extension against the Linux release server.
  Windows Rust 1.97.1 all-target suite passes with 1045 library + 1 CLI tests
  (4 ignored); Linux Rust 1.97.1 all-target suite passes with 1166 library + 1
  CLI tests (4 ignored), strict Clippy and rustfmt.
- Linux acceptance artifacts remain under
  `./data/g27-sieve-case-insensitive`; temporary build/init/listener/test
  containers were removed, the existing Rust image was reused, and no image was
  created. Litterkeep app interoperability and full RFC 5228 coverage remain
  unverified; G18 stays ACTIVE.

### 2026-09-29: G18 Sieve runtime match capture state, T422 PARTIAL

- The bounded condition evaluator now carries per-script byte captures from a
  successful `:matches` through nested command branches. Capture zero stores the
  matched input; later entries preserve wildcard order. Failed comparisons do
  not replace prior state, and `allof`/`anyof` retain left-to-right
  short-circuit behavior so skipped tests have no capture side effects.
- Regression tests cover a decoded Subject wildcard capture, preservation on a
  failed comparison, and the absence of captures from an `anyof` test skipped
  after an earlier success.
- Windows Rust 1.97.1 all-target: 1088 library tests + 1 CLI passed, 4 ignored;
  strict Clippy, rustfmt and `git diff --check` pass. Linux Rust 1.97.1
  all-target: 1214 library + 1 CLI passed, 4 ignored; optimized release build
  passes. Existing `rust:1.97-bookworm`, `./data/g23-cargo-home`, and
  `./data/g18-relayed-linux-target` reused. Disposable containers used `--rm`
  and were removed; no image was created. Linux Clippy and rustfmt are not
  installed in this image's toolchain and were not run.
- This is runtime capture state only. Sieve `set`, interpolation, modifiers,
  string test, advertised Variables capability, and full RFC 5229 conformance
  remain unimplemented; G18 stays ACTIVE.

---

[GOAL.md](../../GOAL.md) · [Навигация по документации](../README.md)
