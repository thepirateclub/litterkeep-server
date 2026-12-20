# Goal ledger, часть 8 из 27

Фрагмент хронологического журнала [GOAL.md](../../GOAL.md): записи 188-216
в исходном порядке файла. Записи отражают состояние на дату записи.

### 2026-09-27: G17 full ISO-8859-13 MIME charset, scoped PASS T216

- Реализована typed таблица ISO-8859-13 с IANA alias `csISO885913`.
  Проверен полный диапазон 256 octets, включая Baltic letters, punctuation,
  changed quote positions и C1 controls.
- Windows Rust 1.97: 738 library tests и 1 CLI test прошли; 1 внешний Unicode
  corpus ignored без fixture path. fmt, strict Clippy, diff check прошли.
- Linux Docker Rust 1.97: release build, strict Clippy, 822 library tests и
  1 CLI test прошли; 1 внешний Unicode corpus ignored без fixture path.
  Временный image удалён, отсутствие проверено; wire acceptance и Litterkeep
  client compatibility не заявляются.
- G17 остаётся active: ISO-8859-14..-16 и другие protocol gaps остаются.

### 2026-09-27: G17 TIS-620 / ISO-8859-11 MIME mapping, scoped PASS T215

- Реализован typed TIS-620 profile с alias ISO-8859-11, NBSP, Thai characters
  и строгим отказом для undefined DB..DE и FC..FF. Проверены все assigned
  старшие позиции и C1 controls.
- Windows Rust 1.97: 734 library tests и 1 CLI test прошли; 1 внешний Unicode
  corpus ignored без fixture. fmt, strict Clippy, diff check прошли.
- Linux Docker Rust 1.97: release build, strict Clippy, 818 library tests и
  1 CLI test прошли; 1 внешний Unicode corpus ignored без fixture. Временный
  image удалён, отсутствие проверено; wire acceptance и Litterkeep client
  compatibility не заявляются.
- G17 остаётся active: ISO-8859-13..-16 и другие protocol gaps остаются.

### 2026-09-27: G17 full ISO-8859-10 MIME charset, scoped PASS T214

- Добавлена отдельная таблица ISO-8859-10 и typed `Charset`; распознаются IANA
  aliases `latin6`/`l6`. Проверены все 256 octets, Nordic text и C1 controls.
- Windows Rust 1.97: 730 library tests и 1 CLI test прошли; 1 внешний Unicode
  corpus test ignored без fixture path. fmt, strict Clippy и diff check прошли.
- Linux Docker Rust 1.97: release build, strict Clippy, 814 library tests и
  1 CLI test прошли; 1 внешний Unicode corpus test ignored без fixture path.
  Временный image удалён и отсутствие проверено; wire acceptance и
  совместимость с приложением Litterkeep не заявляются.
- G17 остаётся active: ISO-8859-11, -13..-16 и другие protocol gaps остаются.

### 2026-09-27: G17 full ISO-8859-9 MIME charset, scoped PASS T213

- Добавлена отдельная таблица ISO-8859-9 и typed `Charset`; IANA aliases
  `latin5`/`l5` распознаются. Проверены все 256 octets, шесть турецких
  замен и сохранение C1 controls.
- Windows Rust 1.97: 726 library tests и 1 CLI test прошли; 1 внешний Unicode
  corpus test ignored без fixture path. fmt, strict Clippy и diff check прошли.
- Linux Docker Rust 1.97: release build, strict Clippy, 810 library tests и
  1 CLI test прошли; 1 внешний Unicode corpus test ignored без fixture path.
  Временный образ удалён, отсутствие проверено; wire acceptance и
  совместимость с приложением Litterkeep не заявляются.
- G17 остаётся active: ISO-8859-10, -11, -13..-16 и другие protocol gaps
  не реализованы.

### 2026-09-27: G17 full ISO-8859-8 MIME charset, scoped PASS T212

- Реализован отдельный typed MIME decoder ISO-8859-8 для базового visual-order
  профиля. Проверены Hebrew text, LRM/RLM, ASCII/C1, все назначенные старшие
  байты и строгий отказ на undefined positions. RFC 1556 -i/-e не aliases:
  эти отдельные directionality-профили остаются вне реализации.
- Windows Rust 1.97: 723 library tests и 1 CLI test прошли; 1 внешний Unicode
  corpus test пропущен, потому что fixture path не задан. fmt, strict Clippy,
  diff checks прошли.
- Linux Docker Rust 1.97: release build, strict Clippy, 807 library tests и
  1 CLI test прошли; 1 внешний Unicode corpus test ignored без fixture path.
  Временный image `litterkeep-iso8859-8-20260927:gate` удалён и его отсутствию
  выполнена проверка. Протокольный wire acceptance и подключение приложения
  Litterkeep этим изменением не проверялись.
- G17 остаётся активной: следующие зарегистрированные таблицы ISO-8859 и
  прочие оставшиеся пункты протокольной полноты ещё не реализованы.

### 2026-09-27: G17 full ISO-8859-7 MIME charset, scoped PASS T211

- Добавлена отдельная таблица modern ISO-8859-7 и typed вариант `Charset`.
  Greek, Euro и final sigma декодируются; undefined AE, D2 и FF отклоняются.
  Проверены все назначенные байты, ASCII/C1 range и registered MIME label.
- Windows Rust 1.97: 719 library passed, 1 внешний Unicode fixture ignored,
  1 CLI passed и doctests; 29 charset tests, strict Clippy, fmt и diff check
  прошли. Linux Docker Rust 1.97: release build, strict Clippy, 803 library
  passed, 1 ignored, 1 CLI passed и doctests.
- Linux test image удалён, отсутствие тега проверено. Нового network acceptance
  и Litterkeep app compatibility нет; ISO-8859-8 и последующие профили остаются
  неполными. T211 scoped PASS; G17/root ACTIVE.

### 2026-09-27: G17 full ISO-8859-6 MIME charset, scoped PASS T210

- Добавлена самостоятельная разреженная таблица ISO-8859-6 и typed вариант
  `Charset`. Арабские буквы и punctuation декодируются, ASCII/C1 сохраняются,
  undefined high-bit octets отклоняются. Проверены строка «الاسلام» и все
  undefined позиции таблицы.
- Windows Rust 1.97: 715 library passed, 1 внешний Unicode fixture ignored,
  1 CLI passed и doctests; 25 MIME charset tests, strict Clippy, fmt и diff
  check прошли. Linux Docker Rust 1.97: release build, strict Clippy,
  799 library passed, 1 ignored, 1 CLI passed и doctests.
- Test image удалён, отсутствие image tag проверено. Сетевое acceptance и
  Litterkeep app не проверялись; ISO-8859-7 и более поздние таблицы остаются
  неполными. T210 scoped PASS; G17/root ACTIVE.

### 2026-09-27: G17 full ISO-8859-5 MIME charset, scoped PASS T209

- Добавлена отдельная таблица ISO-8859-5 и typed вариант `Charset`. Проверены
  кириллические байты, отличия от Windows-1251, C1 control mapping и все 256
  октетов без undefined positions.
- Windows Rust 1.97: 711 library passed, 1 внешний Unicode fixture ignored,
  1 CLI passed и doctests; focused charset tests, strict Clippy, fmt и diff check
  прошли. Linux Docker Rust 1.97: release build, strict Clippy, 795 library
  passed, 1 ignored, 1 CLI passed и doctests.
- Созданный Linux test image удалён, отсутствие тега подтверждено. Нового socket
  acceptance и проверки приложения Litterkeep не проводилось; ISO-8859-6 и
  последующие таблицы ещё неполны. T209 scoped PASS; G17/root ACTIVE.

### 2026-09-27: G17 full ISO-8859-4 MIME charset, scoped PASS T208

- Добавлена самостоятельная таблица ISO-8859-4 и typed вариант `Charset`.
  Все назначенные позиции A0..FF декодируются; undefined A5, AE, BE, C3, D0,
  E3 и F0 возвращают ошибку. Проверены Latin-4 символы, C1 prefix, полный набор
  89 назначенных байтов и выбор charset по registered label.
- Windows Rust 1.97: 707 library passed, 1 внешний Unicode fixture ignored,
  1 CLI passed, doctests; strict Clippy, форматирование и diff check прошли.
  Linux Docker Rust 1.97: release build, strict Clippy, 791 library passed,
  1 ignored, 1 CLI passed и doctests.
- Временный Linux test image удалён, отсутствие проверено. Нет нового socket
  acceptance или проверки Litterkeep app; прочие ISO-8859 high-bit таблицы
  остаются неполными. T208 scoped PASS; G17/root ACTIVE.

### 2026-09-27: G17 full ISO-8859-3 MIME charset, scoped PASS T207

- Добавлена самостоятельная таблица ISO-8859-3 и typed вариант `Charset`.
  Все назначенные позиции A0..FF декодируются; undefined A5, AE, BE, C3, D0,
  E3 и F0 возвращают ошибку вместо replacement character. Проверены контрольные
  символы, определённые байты и выбор charset по registered label.
- Windows Rust 1.97: 703 library passed, 1 внешний Unicode fixture ignored,
  1 CLI passed и doctests; charset tests, strict Clippy, fmt и diff check прошли.
  Linux Docker Rust 1.97: release build, strict Clippy, 787 library passed,
  1 ignored, 1 CLI passed и doctests.
- Созданный Linux test image удалён, отсутствие тега проверено. Нового socket
  acceptance или проверки Litterkeep app не было; остальные ISO-8859 high-bit
  таблицы остаются неподдержанными. T207 scoped PASS; G17/root ACTIVE.

### 2026-09-27: G17 full ISO-8859-2 MIME charset, scoped PASS T206

- Добавлена отдельная полная таблица ISO-8859-2 и typed вариант `Charset`;
  тестируется весь диапазон A0..FF и польская строка. RFC 2047 Sieve `header`
  также сравнивает ASCII key с декодированным high-bit байтом `ł`.
- Windows Rust 1.97: 699 library passed, 1 внешний Unicode fixture ignored,
  1 CLI passed, doctests; targeted charset/Sieve tests, strict Clippy, fmt и
  diff check прошли. Linux Docker Rust 1.97: release build, strict Clippy,
  783 library passed, 1 ignored, 1 CLI passed и doctests.
- Созданный test image удалён, отсутствие image tag проверено. Нет нового
  socket acceptance или проверки с приложением Litterkeep; другие ISO-8859
  high-bit таблицы всё ещё отсутствуют. T206 scoped PASS; G17/root ACTIVE.

### 2026-09-27: G17 Sieve RFC 5228 ISO-8859 ASCII subset, scoped PASS T205

- RFC 5228 §2.7.2 требует conversion capability для US-ASCII subset ISO-8859-*.
  `Charset` теперь распознаёт зарегистрированные preferred MIME labels
  ISO-8859-2..11 и 13..16, декодируя только ASCII bytes; high-bit bytes остаются
  ошибкой, без предположения о неизвестной code table. RFC 2047 `header` test
  подтверждает ASCII Q-word сравнение с обычным Sieve ключом.
- Windows: 695 library passed, 1 отсутствующий внешний Unicode fixture ignored,
  1 CLI passed, doc-tests, targeted charset/Sieve tests, strict Clippy и fmt.
  Linux Docker Rust 1.97: 779 library passed, 1 external Unicode fixture ignored,
  1 CLI passed, doc-tests, strict Clippy и release build. Временный test image
  удалён, отсутствие проверено; runtime container не создавался.
- High-bit части большинства ISO-8859 charset, полная конверсия, wire-клиент и
  Litterkeep acceptance этим не подтверждены. T205 scoped PASS; G17/root ACTIVE.

### 2026-09-27: G17 RFC 6532 SMTPUTF8 coverage wording reconciled, scoped PASS T204

- Уточнена текущая матрица: старый T84 forced-extension delivery был до T195 и
  больше не описывает advertisement; T195 проверил conforming EHLO SMTPUTF8,
  STARTTLS delivery U-label адреса и побайтное извлечение MIME-вложения.
- Удалено ошибочное описание UTF-8 field names как возможной части RFC 6532:
  §3 явно сохраняет ASCII-only syntax для имён заголовков. Оставшийся scope
  сформулирован как неполная грамматика UTF-8 в structured field values и
  непроверенная совместимость с Litterkeep app. Проверено по первичному RFC,
  семи MIME header parser tests и ранее записанному T195 wire acceptance.
- Документы прошли `cargo fmt --check` и `git diff --check`; source/tests не
  менялись. Это исправление инвентаризации, не новый network acceptance и не
  закрытие RFC 6532 целиком. G17/root остаются ACTIVE.

### 2026-09-27: G17 Sieve RFC 6131 vacation-seconds, scoped PASS T203

- Добавлена typed capability `vacation-seconds`, typed `VacationInterval`, разбор
  RFC-диапазона `0..2^31-1` и запрет совместного `:days`/`:seconds`. Capability
  рекламируется в ManageSieve; она может использоваться без явного `vacation`.
- Store suppression принимает унифицированный интервал секунд. Локальная политика
  ограничивает значения 60 секундами..365 днями и сохраняет default семь дней;
  значение `:seconds 0` проходит синтаксис, но clamp-ится до 60 секунд. Сквозной
  Store test переводит активный script на `:seconds 60` и проверяет durable
  suppression после reopen.
- Финальный Linux Docker Rust 1.97 gate прошёл: strict Clippy, 777 library tests,
  1 CLI test и doc-tests; один внешний Unicode fixture-test ignored, поскольку
  UCD-файл не предоставлен. Windows полный набор до последних parser guards
  дал 692 pass + 1 ignored, после guards прошли все 30 vacation tests, strict
  Clippy и fmt. Docker image удалён, проверка отсутствия тега успешна.
- Доказательства ограничены unit/Store/CAPABILITY coverage. Независимый сетевой
  ManageSieve client и Litterkeep app не запускались; T203 scoped PASS, G17/root
  остаются ACTIVE.

### 2026-09-27: G17 EHLO timeout defect discovered, checkpoint T201 FAIL

- Расширенный независимый peer первоначально прошёл greeting, затем завис на
  EHLO дольше 15 секунд, хотя `LITTERKEEP_SMTP_COMMAND_TIMEOUT_SECONDS=1`.
  Проверка остановилась по внешнему watchdog до MAIL/RCPT/DATA. Причина была в
  том, что оба outbound client сохраняли greeting read timeout при чтении EHLO.
- T201 намеренно оставлен FAIL в матрице как диагностический результат, а не
  переименован в PASS после исправления. Production fix и повторный полный прогон
  зарегистрированы отдельно в T202.

### 2026-09-27: G17 outbound SMTP EHLO command deadline, scoped PASS T202

- Plaintext и implicit-TLS transports переключают socket read timeout на обычный
  command deadline после greeting и до отправки EHLO. Создание plaintext channel
  вынесено в отдельный `src/outbound_connect.rs`; `src/outbound.rs` теперь 290
  строк. Добавлен отдельный implicit-TLS rustls peer, который при greeting limit
  2 s и command limit 100 ms удерживает TLS канал открытым: тест получил timeout
  после 0,11 s.
- Linux Rust 1.97 project Docker test stage прошёл strict Clippy, 772 library +
  1 CLI test, один внешний Unicode corpus ignored без файла. Runtime wire suite
  прошёл greeting, EHLO, MAIL, RCPT, DATA 354 и final DATA wait, каждый peer
  удерживал соединение открытым до выбранного timeout. Python `py_compile` и
  `cargo fmt --check` прошли. Уникальные Docker images удалены, containers
  запускались с `--rm`; fixture `./data/acceptance-outbound-timeout-20260927`.
- Независимый peer не является Litterkeep app; QUIT, BDAT и реальные минуты RFC
  на wall clock не проверялись. T202 scoped PASS; G17/root остаются ACTIVE.

### 2026-09-27: G17 outbound SMTP phase timeout wire checks, scoped PASS T200

- Добавлен отдельный независимый peer `tests/blackbox/smtp_outbound_phase_timeout.py`.
  С короткими environment overrides он удерживает TCP соединение открытым и
  проверяет завершение клиента на greeting, ожидании `354` и финальном ответе
  после DATA terminator. Для последней фазы peer отдельно подтвердил получение
  terminator до начала молчания; ожидание FIN/ошибки вместо timeout не засчитывается.
- Python `py_compile` и три wire cases прошли. Runtime собран из текущего source
  существующим `docker/Dockerfile.linux-test`, контекст 24.94 KiB содержит только
  заявленные Dockerfile пути; уникальный image tag удалён после проверки, все
  контейнеры использовали `--rm`. Fixture: `./data/acceptance-outbound-timeout-20260927`.
- Rust source не менялся в этом checkpoint, Rust gates не перезапускались. Проверен
  только outbound runtime на независимом TCP peer, не Litterkeep app и не все SMTP
  timeout фазы. T200 scoped PASS; G17 и root остаются ACTIVE.

### 2026-09-27: G17 RFC 5321 DATA line boundary for 7BIT and 8BITMIME, scoped PASS T199

- Расширен independent STARTTLS wire acceptance точной границы RFC 5321
  §4.5.3.1.6 для обоих BODY-профилей. После снятия transparency сервер
  принимает 1000 октетов вместе с CRLF и сохраняет точные байты; 8BITMIME
  fixture содержит high-bit octet. 1001 октет отклоняется кодом 552.
- IMAP read-back подтвердил точные unstuffed bytes обоих принятых граничных
  сообщений и отсутствие обоих overlong сообщений. `NOOP` вернул 250 после
  каждого отказа. Скрипт прошёл `py_compile` и содержит 220 строк.
- Rust source не менялся после T198: полный Rust suite и Clippy в этом
  wire-only checkpoint не перезапускались. Использованы ранее gate-verified
  Rust 1.97 и существующий `rust:1.97-bookworm` image. Fixture
  `./data/acceptance-rfc5321-line-bound-20260927`; runtime container удалён,
  новый image не создавался. T199 scoped PASS; G17/root ACTIVE.

### 2026-09-27: G17 RFC 2045 canonical CRLF in SMTP DATA, scoped PASS T198

- DATA validator теперь отвергает NUL и непарные CR/LF отдельной причиной
  invalid octets; RFC 2045 7bit/8bit требует CRLF-пары. SMTP завершает такое
  письмо ответом `554 5.6.0`, сохраняя `552 5.3.4` для size limit. Правило
  действует на headers и body, не нормализует полученные октеты. BINARYMIME
  остаётся opaque и использует отдельный BDAT путь.
- Linux Rust 1.97 полный набор: 769 library + 1 CLI прошли, один внешний
  Unicode corpus-тест ignored без fixture; strict Clippy и rustfmt прошли.
  Независимый Python STARTTLS peer проверил одиночные CR и LF в DATA для
  профилей без BODY и `BODY=8BITMIME`: четыре 554 5.6.0, четыре NOOP 250,
  затем корректная доставка. IMAP подтвердил, что принято только валидное
  письмо. Отдельный BINARYMIME regression сохранил arbitrary octets.
- Fixture `./data/acceptance-rfc2045-crlf-20260927`; build cache переиспользован
  из локального `./data/acceptance-rfc2045-nul-20260927`. Runtime container
  остановлен и удалён, образ не создавался. T198 scoped PASS; G17 и root ACTIVE.

### 2026-09-27: G17 RFC 2045 rejects NUL in SMTP DATA, scoped PASS T197

- SMTP DATA отдельно помечает NUL как запрещённый content octet в режимах
  7BIT и 8BITMIME. После dot terminator сервер отвечает `554 5.6.0`; превышение
  размера остаётся самостоятельным `552 5.3.4`. Причины отказа разделены enum.
- Linux Rust 1.97 проверки: целевой parser unit test прошёл; полный набор
  `cargo test --locked`: 765 library + 1 CLI прошли, 1 внешний Unicode corpus
  ignored без fixture; строгий Clippy и `cargo fmt --check` прошли. Независимый
  Python STARTTLS peer отправил DATA с NUL и без BODY/с `BODY=8BITMIME`; обе
  транзакции получили `554 5.6.0`, после каждой `NOOP` получил 250. Следующее
  корректное письмо доставлено, IMAP подтвердил его наличие и отсутствие обеих
  отвергнутых копий. Litterkeep app не проверялось.
- Кэш сборки использовал `./data/acceptance-rfc2045-nul-20260927`. Временные
  Docker containers удалены и отсутствие проверено; новый образ не создавался,
  использован существующий `rust:1.97-bookworm`. Скрипт
  `tests/blackbox/smtp_data_nul_rejection.py` прошёл. T197 scoped PASS;
  G17 и root остаются ACTIVE.

### 2026-09-27: G17 BINARYMIME acceptance aligned with SMTPUTF8 capability, scoped PASS T196

- Исправлен устаревший independent `smtp_binarymime_delivery.py`: он ошибочно
  падал при наличии EHLO SMTPUTF8, хотя текущий сервер обязан объявлять эту
  capability вместе с 8BITMIME. Проверка теперь требует CHUNKING, BINARYMIME,
  8BITMIME и SMTPUTF8 и всё ещё отдельно доказывает, что UTF-8 headers требуют
  MAIL-параметр SMTPUTF8, а не одного лишь наличия capability.
- Скрипт запускается на свежем Rust 1.97 Linux runtime image с implicit TLS:
  DATA отказ для BODY=BINARYMIME, noncanonical text rejection с RSET recovery,
  точные binary payload octets через BDAT/IMAP, отказ UTF-8 headers без MAIL
  SMTPUTF8 и успешная доставка с ним. Результат: `Inbound SMTP BINARYMIME ->
  IMAP exact payload and SMTPUTF8 guard passed`. Это независимый Python peer,
  не Litterkeep app.
- Fixture `./data/acceptance-g17-rfc3030-smtputf8-regression-20260927`
  сохранена; созданный runtime container и image tag удалены и их отсутствие
  проверено. Исправлена только acceptance harness, Rust source не менялся.
  T196 scoped PASS; полный RFC 3030, приложение Litterkeep и G17 остаются
  непроверенными/ACTIVE.

### 2026-09-27: G17 inbound SMTPUTF8 with IDNA U-label routing, scoped PASS T195

- SMTP EHLO теперь объявляет `SMTPUTF8` вместе с `8BITMIME`. Входящий parser
  принимает U-label домен только при корректном MAIL параметре SMTPUTF8,
  преобразует его в A-label до local-route lookup и сбрасывает SMTPUTF8 marker
  при RSET. Domain aliases ограничены текущим локальным тестовым route policy.
- Независимые Rust проверки Windows прошли: SMTP address 14, command 15,
  локальная маршрутизация 7; полный набор: 685 library passed, 1 ignored
  внешний Unicode corpus, 1 CLI passed, strict Clippy и fmt. Linux Docker
  Rust 1.97 образ прошёл strict Clippy, 764 library tests, 1 CLI test и
  doctests; один внешний Unicode corpus test требует отсутствующий fixture.
- Conforming Python STARTTLS клиент подтвердил EHLO SMTPUTF8/8BITMIME,
  SMTP policy/RSET, а затем отправил MIME письмо от Alice на
  `пользователь@bücher.test`; независимый IMAP STARTTLS клиент прочитал
  attachment. Исходные и извлечённые байты совпали, SHA-256
  `7f4e114fb71bb6cf784bda9f0d77d06e3ccb15cfdc667bbad322dcef81da20f8`.
  Проверялась независимая Python harness, не Litterkeep app.
- Docker test/runtime images и запущенный контейнер удалены; отсутствие
  созданных тегов проверено. Данные acceptance сохранены в
  `./data/acceptance-g17-smtputf8-idna-20260927`. DNS/MX discovery, внешняя
  доставка и RFC 6532 UTF-8 field names не проверялись. T195 scoped PASS;
  G17 и root остаются ACTIVE.

Root Goal ID: `01a0ba65-3922-7d21-ac75-0963ef79819a`
Root status: ACTIVE  
Current subgoal: G17

### 2026-09-27: G17 IDNA domain validation and A-label round-trip, scoped PASS T194

- Входящие SMTP ASCII домены теперь валидируют `xn--` как A-label, а не как
  непрозрачный LDH-текст: метка lower-case нормализуется, декодируется,
  проверяется как U-label и повторно кодируется с обязательным совпадением.
  `to_alabel_domain` преобразует смешанные Unicode/ASCII домены в DNS A-label
  form и ограничивает encoded имя 253 октетами.
- RFC 5893 activation учитывает R/AL/AN и, когда одна метка делает домен Bidi,
  проверяет каждую соседнюю метку, включая ASCII LTR labels. Исправлен прежний
  acceptance ошибочного standalone U-label `١٢`: AN сам делает label RTL.
  RFC 5891 leading combining-mark запрет проверяется по Unicode 17 Mn/Mc/Me;
  закреплённый UnicodeData.txt генератор создаёт 327 ranges в двух shards.
- Windows: 27 IDNA и 13 SMTP address тестов, full suite 684 library + 1 CLI
  passed, 1 внешний NFC corpus ignored без fixture, strict Clippy и fmt прошли.
  Linux Docker Rust 1.97 release + strict Clippy + 762 library + 1 CLI passed,
  1 внешний NFC corpus ignored, doctests прошли. Созданный image удалён и tag
  отсутствует. SMTP parser принимает только ASCII wire-домены; U-label mailbox
  parsing/SMTPUTF8 и DNS resolution не входят в эту проверку. T194 scoped PASS;
  G17 и root остаются ACTIVE.

### 2026-09-27: G17 Unicode 17 IDNA Bidi Rule, scoped PASS T193

- U-label validation применяет RFC 5893 §2 к меткам, содержащим классы R или
  AL: начальный класс, допустимое множество, финальный класс с завершающими
  NSM и запрет смешения EN/AN в RTL label. Таблица всех Unicode 17
  Bidi_Class ranges сгенерирована из официального DerivedBidiClass.txt; SHA-256
  `4867B4B7F0731ED1BFCD34CC6251211FF1542541FCE0734B6FBDA139EE80B3A4`.
- Искусственные class-векторы покрывают RTL/LTR правила, допустимые окончания,
  недопустимые классы и смешение цифр; U-label тесты проверяют арабский пример,
  смешение европейских и арабских цифр и LTR/RTL классов. Windows: 18 IDNA
  тестов, strict Clippy, fmt и полный набор (674 library passed, 1 внешний NFC
  corpus ignored без fixture, 1 CLI и doctests). Linux Docker Rust 1.97 release,
  strict Clippy и полный набор: 752 library passed, 1 такой corpus ignored,
  1 CLI и doctests. Файлы не превышают 300 строк. Образ удалён, tag отсутствует.
- Проверка вызывается на отдельной U-label: конвертер пока не получает весь
  domain, поэтому не активирует RFC 5893 для ASCII/LTR sibling labels в домене,
  где другая метка RTL. SMTP parser и SMTPUTF8 по-прежнему не интегрированы;
  входящая A-label validation отсутствует. T193 scoped PASS, G17/root ACTIVE.

### 2026-09-27: G17 Unicode 17 IDNA CONTEXTJ rules

- Завершены RFC 5892 Appendix A.1/A.2 правила Join Controls: U+200D требует
  непосредственно предшествующий Canonical_Combining_Class=Virama; U+200C
  допускает тот же virama либо `(L|D) T* U+200C T* (R|D)`. Unicode 17
  `DerivedJoiningType.txt` и `UnicodeData.txt` закреплены SHA-256; генератор
  создаёт 542 joining ranges в трёх shards по 255/255/47 строк и 58 virama
  ranges в 61-строчном source table.
- Семь CONTEXTJ U-label vectors покрывают virama-based ZWNJ/ZWJ, Arabic
  joining context, пропуск Transparent mark и неверные контексты. Отдельные
  тесты проверяют joining lookup и virama классы. Windows Rust 1.97 targeted
  IDNA tests (12), strict Clippy и fmt прошли. Linux Docker Rust 1.97 release
  build, strict Clippy, full suite (746 library pass, 1 внешний NFC corpus
  ignored без fixture, 1 CLI и doctests) и отдельные 12 IDNA tests прошли.
  `git diff --check` пройден, созданный image удалён и tag отсутствует.
- Bidi, входящие A-label, whole-domain conversion и SMTP parser integration
  остаются незавершёнными. SMTPUTF8 не рекламируется.
  T192 является scoped PASS; G17 и корневая цель остаются ACTIVE.

### 2026-09-27: G17 Unicode 17 IDNA CONTEXTO rules

- U-label converter теперь применяет все шесть RFC 5891 §4.2.3.1 CONTEXTO
  условий: Catalan middle dot, Greek lower numeral sign, Hebrew punctuation,
  Japanese middle dot и запрет смешения Arabic-Indic наборов цифр. Script
  ranges для Greek/Hebrew/Hiragana/Katakana/Han собраны из официального
  Unicode 17 Scripts.txt (SHA-256 закреплён генератором), отсортированы для
  binary search и занимают 129 строк.
- Пять тестов U-label и два теста Script проверяют допустимые/запрещённые
  контексты и распознавание скриптов. Windows Rust 1.97 targeted IDNA tests
  (10), strict Clippy и fmt прошли. Linux Docker Rust 1.97 release build,
  strict Clippy, полный набор (744 library pass, 1 внешний NFC corpus ignored
  без fixture, 1 CLI и doctests) и отдельные 10 IDNA tests прошли.
  `git diff --check` пройден, созданный image удалён и его tag отсутствует.
- CONTEXTJ, bidi, входные A-label validation, whole-domain conversion и
  SMTP parser integration остаются открытыми; SMTPUTF8 не рекламируется.
  T191 зарегистрирован как scoped PASS, G17 и корневая цель остаются ACTIVE.

### 2026-09-27: G17 scoped PVALID-only U-label to A-label conversion

- Реализована отдельная `smtp::idna17::to_alabel`: проверяет NFC, свойства
  Unicode 17, leading/trailing/reserved hyphens, RFC 3492 conversion и длину
  готового `xn--` label не более 63 ASCII октетов. Четыре новых теста включают
  multilingual vectors, non-NFC/disallowed/hyphen cases, отказ на CONTEXTJ/O и
  расширение за DNS label limit.
- Windows Rust 1.97.1 targeted SMTP IDNA tests (7) и strict all-target Clippy
  прошли. Linux Docker Rust 1.97 release build, strict Clippy, 741 library
  tests, 1 CLI test и doctests прошли; один внешний normalization corpus test
  пропущен без fixture. Семь targeted IDNA tests прошли и на Linux. `cargo fmt
  --check` и `git diff --check` прошли; созданный Docker image удалён и его tag
  отсутствует. Ошибка первой версии одного test vector была исправлена: его
  Punycode output не пересекал 63-октетную границу.
- Функция намеренно не принимает контекстные code points до реализации всех
  RFC 5891 rules; bidi и A-label validation отсутствуют. SMTP address parser
  её не использует, capability SMTPUTF8 остаётся снятой. Это промежуточный
  conversion building block, не IDNA conformance и не клиентская acceptance.
  T190 записан как scoped PASS; G17 и корневая цель остаются ACTIVE.

### 2026-09-27: G17 Unicode 17 RFC 5892 derived-property lookup

- Добавлен собственный классификатор Unicode 17 IDNA2008 Derived Property с
  типами PVALID, CONTEXTJ, CONTEXTO и DisallowedOrUnassigned. Диапазоны
  сгенерированы из закреплённого официального Idna2008.txt; generator проверяет
  SHA-256, shards не превышают 300 строк. Три теста покрывают все типы на
  представительных code points. Таблица содержит 1 244 включительных диапазона.
- Windows Rust 1.97.1: targeted tests и strict all-target Clippy прошли;
  Linux Docker Rust 1.97 release build, strict Clippy, 737 library tests,
  1 CLI test и doctests прошли; один внешний normalization corpus test
  пропущен без fixture. Linux targeted property tests также прошли. `cargo fmt
  --check` и `git diff --check` прошли. Созданный image удалён, его tag
  отсутствует; fixture `./data/g40-idna17/Idna2008.txt` сохранена для
  воспроизводимой генерации. Источник и лицензия описаны в
  `docs/unicode-data.md`.
- Это property lookup, не IDNA label validator. Не реализованы NFC/hyphen/
  contextual/bidi правила, A-label round-trip, DNS conversion и подключение к
  SMTP parser; SMTPUTF8 не рекламируется. T189 является scoped PASS; G17 и
  корневая цель остаются ACTIVE.

### 2026-09-27: G17 RFC 3492 bounded Punycode codec foundation

- Добавлен собственный encoder/decoder Punycode Bootstring с checked arithmetic,
  входным лимитом 1024 bytes, декодированием ASCII digits без учёта регистра,
  правильным delimiter после basic code points и отдельным типом ошибок.
  RFC 3492 §7.1 Chinese/Japanese vectors, round-trip multilingual strings,
  malformed input и size boundary проверяются unit-тестами.
- Windows Rust 1.97.1: strict Clippy, fmt, 656 library + 1 CLI test pass,
  1 официальный Unicode normalization corpus test ignored без fixture. Linux
  Docker Rust 1.97: release build, strict Clippy, 734 library + 1 CLI tests,
  doctests и exact Punycode test group pass. Test image удалён, отсутствие
  проверено; runtime containers не создавались.
- Codec реализует RFC 3492 encoding, а не IDNA2008 profile. Он пока не соединён
  с SMTP address parser: U-label/A-label checks, RFC 5890/5891/5893 validity,
  DNS conversion, SMTPUTF8 EHLO и Litterkeep acceptance остаются открытыми.
  T188 зарегистрирован как scoped PASS; G17 и корневая цель остаются ACTIVE.

---

[GOAL.md](../../GOAL.md) · [Навигация по документации](../README.md)
