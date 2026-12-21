# Итоговая приёмка

> **О документе.** Итоговая приёмка по задачам: что подтверждено и чем. Машинно-читаемая матрица - в acceptance.tsv.
>
> Навигация по документации - [docs/ru/README.md](README.md), сводная готовность - [STATUS.md](./STATUS.md).

## Формат матрицы

Полная приёмка лежит в [`acceptance.tsv`](../acceptance.tsv) - это TSV без
экранирования, 472 строки данных плюс заголовок колонок:

| Колонка | Значение |
|---|---|
| `id` | Идентификатор задачи, например `T383` |
| `status` | Итог задачи, см. список значений ниже |
| `layer` | Слой проверки: RFC-профиль, wire-приёмка, хранилище, lifecycle |
| `evidence` | Чем именно подтверждён результат: команды, версии, объём прогонов и границы, которые остались непроверенными |

Значения `status` и их фактическое количество в текущей матрице:

| Статус | Сколько | Значение |
|---|---:|---|
| `PASS` | 359 | Проверка выполнена и подтверждена независимым наблюдением |
| `PARTIAL` | 101 | Подтверждена только часть границы, остальное названо явно в `evidence` |
| `SUPERSEDED` | 8 | Ранняя контрольная точка, заменена более поздней проверкой |
| `BLOCKED` | 1 | Проверка не могла быть выполнена по внешней причине |
| `FAIL` | 1 | Проверка выполнена и не прошла |
| `GAP` | 1 | Зафиксированный пробел без попытки проверки |
| `NOT RUN` | 1 | Подготовлено, но не запускалось |

Колонка `evidence` всегда содержит и подтверждение, и явно названные
ограничения. Строка со статусом `PARTIAL` не означает, что задача не выполнена:
она означает, что выполненная часть подтверждена, а неподтверждённая граница
перечислена явно.

Разделы ниже разбирают приёмку по темам.

## RFC 3461 SMTP DSN negotiation

T405: после включения RFC 3461 wire capability независимые Python raw-socket
клиенты проверяют `250-DSN` в EHLO, принятие `MAIL RET=HDRS ENVID=...` и
`RCPT NOTIFY=FAILURE ORCPT=...`, завершённую DATA транзакцию, а также отказ тех
же параметров после HELO. Запускались
`tests/blackbox/smtp_dsn_negotiation.py` и
`tests/blackbox/smtp_dsn_refusal.py` против Linux Rust 1.97.1 release сервера
в отдельном Store. Это доказывает ESMTP negotiation и envelope acceptance,
не отправку итоговых DSN через сеть, не downstream relay и не взаимодействие
с Litterkeep app. Более ранние T349/T350 фиксируют старое состояние отказа до
включения capability и не описывают текущий сервер.

T406: собственная реализация теперь публикует failure DSN внешнему исходному
отправителю через durable outbound job с пустым reverse-path. Linux-only тест
проверяет permanent RCPT отказ, сохранённость задания после reopen, второе
SMTP соединение, multipart/report и отсутствие исходного тела при RET=HDRS.
Windows full suite (1053 library + 1 CLI, 4 ignored), strict Clippy и rustfmt
прошли. Сам Linux тест пока не компилировался: доступный Rust container не
содержит рабочего `cc` linker. Следовательно, T406 остаётся PARTIAL, а не
сетевой PASS; Litterkeep app не подключался.

Машиночитаемая матрица находится в `docs/acceptance.tsv`. Статус G12 не
завышается: 44 G12 checks имеют PASS, T23 имеет NOT RUN, T25 имеет BLOCKED.
Отдельный G17 T28 добавлен в ту же матрицу и не меняет оценку G12.

G17 vacation acceptance использовал отдельный Linux Store `data/g17-sieve-vacation-rfc45`.
Независимый клиент установил active vacation script через ManageSieve, передал
три исходных сообщения SMTP и проверил после restart через IMAP, что все три
остались в Bob INBOX. Linux `queue-drain` передал ровно один автоответ
независимому SMTP peer: второй отвечаемый адрес был подавлен по истории, а
письмо с чужим To не вызвало ответ. Peer проверил `MAIL FROM:<>`, RCPT и
Auto-Submitted/To/Subject. Это серверный протокольный acceptance, не проверка
Litterkeep app и не third-party MTA interoperability.

T82 проверяет устаревшую форму SMTP source-route из RFC 5321 §4.1.2 отдельно
для MAIL FROM и RCPT TO. Независимый STARTTLS peer передал quoted локальные
адреса с route-элементами, а независимый IMAP STARTTLS peer подтвердил оба
сообщения в INBOX Bob. Проверка доказывает локальную доставку конечному mailbox;
внешняя пересылка по source-route не выполняется. Это не проверка
взаимодействия с Litterkeep app.

T83 проверяет IPv4 и зарегистрированную tagged IPv6 форму в MAIL FROM и
RCPT TO. Независимый STARTTLS клиент различает malformed literal (`501`) и
синтаксически корректный, но не локальный адрес (`553` для sender и `550` для
recipient); это подтверждает прохождение parser-а без ослабления локальной
маршрутизации или включения relay. В тех же запусках source-routed доставка и
чтение обычного письма Bob через IMAP STARTTLS остаются рабочими. Сценарий:
`tests/blackbox/smtp_mailbox_syntax.py`.

T98 проверяет RFC 5321 §4.2.2: неизвестные SMTP-команды получают 500,
аргумент у распознанной DATA - 501; NOOP после отказов остаётся синхронизирован
в том же соединении. Повторяемый сценарий:
`tests/blackbox/smtp_unknown_command.py`. Проверка независимым raw-TCP клиентом,
не приложением Litterkeep.

G17 outbound SMTP reply parser принимает bare reply code и пустой reply text
по RFC 5321 §4.2. Unit-покрытие проверяет форматы строк; независимый TCP peer
провёл всю delivery транзакцию с пустыми текстами greeting, EHLO, MAIL, RCPT,
DATA, completion и QUIT. Это не тест с Litterkeep или внешним MTA.

T100 проверяет RFC 2045 §6.7: буквальные SP/TAB перед завершающим `=` soft
break сохраняются как содержимое `qp-segment`, а transport-padding перед hard
CRLF удаляется. Независимые SMTP STARTTLS -> IMAP STARTTLS BINARY.PEEK и
ManageSieve STARTTLS CHECKSCRIPT подтвердили точные octets и приём корректной
MIME-формы. Это тесты независимого клиента, не Litterkeep.

T292 проверяет RFC 5322 obs-qp в domain-literal: unit test покрывает диапазоны
obs-NO-WS-CTL, quoted/unquoted NUL/CR/LF; независимый imaplib-клиент
помещает через APPEND тестовое сообщение с quoted NUL и читает ENVELOPE.
Ответ использует IMAP synchronizing literal; его 11 октетов содержат decoded
host без семантически невидимого quoting backslash. Первоначальная проверка
ошибочно считала backslash частью адреса и была исправлена. Это один контрольный
символ и один ENVELOPE путь без комментариев. Дополнительная parser regression
проверяет escaped closer в адресе с trailing comment. Это не полное
interoperability доказательство RFC 5322/9051.

## Чистый G12 прогон

На новом container-local `/data` bootstrap создал четыре аккаунта. Повтор не
изменил passwords, PHC или CA. Seed дал `created=35 existing=0`, повтор и повтор
после process restart дали `created=0 existing=35`. Независимый Python-клиент
подтвердил 35 fixture IDs и SHA-256 восьми decoded attachments.

После Android-отправки независимый STARTTLS IMAP-клиент с полным login Bob нашёл
ровно одно письмо `G12-Litterkeep-UI`. После остановки writer `check` сообщил
5 mailboxes, 37 links, 36 referenced blobs, 0 orphans и 0 pending deliveries.
Финальный backup скопировал 63 файла и 14,381,601 bytes; восстановленная копия
прошла checker. Предыдущий clean backup также подтвердил одинаковые SHA-256
secret-файла и CA.

## Слои evidence

- `server-protocol`: Rust tests и независимые Python wire clients.
- `client-integration`: физический TECNO CH6i и установленный litterkeep.
- `manual-device`: UI-наблюдение без очистки существующих app data/cache.

Litterkeep действительно проверил TLS/CA, подключил Alice, получил каталог
папок и отправил plain message Bob. Attachment UI отсутствовал, а Bob setup не
завершился, поэтому получение и скачивание вложения приложением не заявлены.

## Не выполнено

T23 не запускался, потому что отдельный third-party MTA не был настроен. T25
заблокирован текущим клиентским UI/вторым account setup, а не серверным Python
тестом. Сырые локальные измерения сохранены под `data/g12-clean` и не входят в
Git, поскольку содержат локальный PKI и runtime artifacts.

## Обновление RFC 3461/3464, T412-T413

Старые строки T385/T404 в `acceptance.tsv` являются историческими checkpoint-
ами. Текущее состояние отличается: SMTP DSN negotiation независимо проверена
в T405, а Store и failure serializer сохраняют и выводят отдельную recipient-
группу для каждого eligible исходного RCPT. T412 проверяет две такие группы
unit-регрессией и полным Windows/Linux Rust gate. Независимый сетевой сценарий
с несколькими report-группами ещё не запускался; это не проверка приложения
Litterkeep. В T413 независимые TCP peers подтвердили forwarding MAIL/RCPT DSN
параметров для одного source recipient и Deferred multi-origin до MAIL/RCPT.
RFC 6533 UTF-8 ORCPT кодируется как 7-bit-safe unitext. Реакция на peer без DSN,
downstream SUCCESS/DELAY reports и multi-origin forwarding policy остаются
неполными.

## Подсистемы волн 1-6, T451-T462

T451-T462 фиксируют подсистемы волн 1-6, которых раньше не было в матрице:
реестр и офлайн-CLI администрирования, парсер `server.conf`, PEM-материал и
ротация TLS, политика журнала и команды жизненного цикла, протокол хуков v1 с
карантином, подпись DKIM, входящий MX-слушатель, исходящая MX-маршрутизация,
IMAP QUOTA, IMAP METADATA, Sieve `imap4flags` с `fileinto :create` и решение
волны 6 не рекламировать Sieve `variables`. Строки описывают состояние волны 6:
T453 и T454 стали PASS на шаге 2, T462 помечена SUPERSEDED, потому что шаг 4
рекламирует `variables` (T471), а остальные строки имеют статус `PARTIAL`.
Поведение этих строк было покрыто unit-тестами и тестами реактора и прогоном
волны 6, а граница, которую не наблюдали независимо, названа в `evidence`.

## Эксплуатационная готовность на чистом systemd-хосте, T453-T454 и T463-T466

Шаг 2 эксплуатационного плана закрыл границу на чистой podman-машине Fedora
Linux 44 с systemd и локальным CA; четыре независимых Python-клиента записаны
в `tests/blackbox/operations_tls_acceptance.py` (61 проверка),
`operations_abuse_acceptance.py` (36), `operations_lifecycle_acceptance.py` (42)
и `operations_backup_acceptance.py` (46), всего 185 проверок и 0 отказов. T453 и
T454 стали PASS: ротация при четырёх параллельных потоках TLS-проб с
установленной SMTP TLS-сессией сохранила старый сертификат существующей сессии
и выдала новый leaf новым handshake, а systemd-юнит запустился, перезагрузился,
перезапустился после SIGKILL и корректно остановился при активных сессиях SMTP,
IMAP и ManageSieve. T463 фиксирует публичный TLS-фронтенд и антиабуз-политику
(допуск соединений, лимиты сессий на адрес, частоту подключений и блокировку
неудачных входов) и 12 unit-тестов в `src/abuse_tests.rs`; T465 фиксирует
экспозицию метрик и рекомендуемые пороги алертов, причём развёртывание
Alertmanager явно не входило в прогон; T466 фиксирует онлайн-бэкап и
восстановление 303 связей сообщений с проверкой содержимого. T464 остаётся
PARTIAL: жизненный цикл systemd проверен, но фактическую перезагрузку не
выполняли, так как общая podman-машина запускает чужой контейнер, поэтому
автозапуск подтверждён только `systemctl enable`, `is-enabled` и симлинком
`wants` в `multi-user.target`. Хост был офлайн, поэтому использовался локальный
CA из `tests/blackbox/operations_pki.py`, а публичный CA и сторонний почтовый
клиент не участвовали. Чек-лист развёртывания находится в
[`operations.md`](operations.md#чек-лист-развёртывания).

## Профили IMAP4rev2 и UTF8=ONLY, T467-T468

Шаг 3 эксплуатационного плана добавил два процессных профиля IMAP и их сетевую
приёмку. Стандартный профиль (по умолчанию, `imap_utf8_only = false`) объявляет
`IMAP4rev1`, `IMAP4rev2` и `UTF8=ACCEPT`; `ENABLE IMAP4rev2` переводит сессию в
семантику rev2, где `CHECK` получает tagged BAD, legacy `SEARCH` становится
`ESEARCH` с обязательным `COUNT`, явный `CHARSET` разрешён, `SELECT`/`EXAMINE`
имени не в NFC добавляют extended data item `OLDNAME`, `MOVE`/`UID MOVE` шлют
untagged `* OK [COPYUID ...]` до `EXPUNGE`, а `LIST` принимает multi-pattern
mailbox list по RFC 5258. Строгий профиль (`imap_utf8_only = true`) объявляет
только `IMAP4rev1` и `UTF8=ONLY` и после аутентификации отвечает
`NO [CANNOT] ENABLE UTF8=ACCEPT required` на mailbox-, search- и fetch-команды до
`ENABLE UTF8=ACCEPT`; синхронный APPEND literal до `ENABLE` отклоняется без
continuation.

Живой прогон 2026-12-20 использовал release-бинарник из дерева на общей
podman-машине Fedora Linux 44 и локальный CA из
`tests/blackbox/operations_pki.py`: запускались два `serve-starttls` слушателя на
127.0.0.1:25251/21143 и 127.0.0.1:25252/21144, каждый со своим каталогом данных
и `server.conf` (`imap_utf8_only = false` и `true`), а
`tests/blackbox/imap_rev2_utf8_only_acceptance.py` выполнялся с
`--profile standard` и `--profile utf8-only`. Оба профиля прошли. T467 и T468
остаются PARTIAL: сетевой прогон подтверждает перечисленные шаги профиля, но
OLDNAME для CREATE/DELETE/RENAME/APPEND не реализован, устаревшие rev1-ответы
сохранены для совместимости с обоими клиентами, гейт строгого профиля
включается после аутентификации, а сторонний IMAP-клиент не проверялся. Матрица
профиля находится в
[`imap-profile.md`](imap-profile.md#матрица-команд-по-состояниям-сессии).

## Метаданные ящика Sieve, T469

Шаг 4 плана работ добавил во внутренний профиль Sieve capability RFC 5490
`mboxmetadata` и её рекламу в ManageSieve. Тест `metadata` принимает
необязательные match type и comparator, ящик, имя аннотации и список ключей;
по умолчанию действуют `:is` и `i;ascii-casemap`, а успешный `:matches`
обновляет захваты RFC 5229. `metadataexists` истинно, только когда существуют
все перечисленные аннотации. Оба теста читают каталог папок и долговечные
metadata Store через типизированный порт `MailboxQueries`, отвергают
небезопасные значения ящика и аннотации и раскрывают переменные RFC 5229,
когда скрипт требует `variables`. Имена entry подчиняются общему контракту
RFC 5464 (`/private/` или `/shared/`, без wildcard) в
`src/metadata_entry.rs`. Рекламируемая capability `SIEVE` теперь равна
`fileinto subaddress envelope copy vacation vacation-seconds imap4flags mailbox mboxmetadata`.

Проверочный прогон 2026-12-20 выполнил `cargo fmt --check`, строгий
`cargo clippy --locked --all-targets -- -D warnings` и полный библиотечный
набор на Windows Rust 1.97.0: 1331 passed, 4 ignored. T469 остаётся PARTIAL:
разбор, валидация, ограниченное исполнение и доставка через Store покрыты
тестами, тогда как независимый ManageSieve wire-прогон
metadata-скрипта, сторонний клиент и capability `servermetadata` из RFC 5490
не проверялись.

## Special-use в Sieve, T470

Шаг 4 плана работ добавил capability RFC 8579 `special-use` во внутренний
профиль Sieve и её рекламу в ManageSieve. `specialuse_exists` принимает
необязательный ящик и список use-attr атрибутов: с ящиком он истинен, только
когда ящик несёт все перечисленные атрибуты, без ящика - только когда каждый
перечисленный атрибут принадлежит хотя бы одному ящику учётной записи.
`fileinto :specialuse` разрешает атрибут через типизированный каталог папок
Store, обязан использовать позиционный ящик по умолчанию, если атрибут
назначен ему, иначе берёт первый ящик каталога с этим атрибутом, а после
отката назначает атрибут ящику, созданному через `:create`, когда атрибут
входит в типизированные значения. Постоянные литералы атрибута проверяются
при загрузке, шаблон, подставленный при `variables`, проверяется во время
выполнения. Рекламируемая capability `SIEVE` теперь равна
`fileinto subaddress envelope copy vacation vacation-seconds imap4flags mailbox mboxmetadata special-use`.

Покрыто `src/sieve/special_use_tests.rs` (5 тестов),
`src/store/sieve_special_use_tests.rs` (4 теста через реальный путь доставки),
обновлённым тестом capability ManageSieve и затронутым parser suite. Проверочный
прогон 2026-12-20 выполнил `cargo fmt --check`, строгий
`cargo clippy --locked --all-targets -- -D warnings` и полный библиотечный
набор на Windows Rust 1.97.0: 1340 passed, 4 ignored. T470 остаётся PARTIAL:
поле отката на уровне плана покрыто, тогда как созданную Sieve папку с
известным атрибутом нельзя достичь через публичный Store, потому что
стандартные учётные записи пересоздают пять special-use папок; путь
`create_special_folder` покрыт существующими Store-тестами. Независимый
ManageSieve wire-прогон special-use скрипта и сторонний клиент не
проверялись; ожидания capability в blackbox Python обновлены, но не
исполнялись.

## Variables и encoded-character в Sieve, T471

Шаг 4 плана работ завершил byte-exact профиль RFC 5229 `variables` и
декодирование RFC 5228 `encoded-character` и включил рекламу обоих в
ManageSieve. Per-script `VariableStore` хранит и раскрывает октеты без lossy
UTF-8: `set` проверяет константное имя, однократно раскрывает текущие
значения, применяет шесть modifier-ов в RFC precedence и сохраняет результат;
`:length` и обрезание значения считают валидный UTF-8 scalar value одним
символом, а каждый некорректный октет - одним символом. Неизвестные имена и
недоступные индексы captures раскрываются в пустую строку, некорректные
ссылки остаются буквальными, а неподдерживаемый namespace отвергается при
загрузке скрипта; decimal-ссылка на capture, переполняющая машинный индекс,
отвергается при загрузке. Условия и действия повторно проверяют раскрытые
значения mailbox, redirect, MIME и селекторов; строгий UTF-8 нужен только на
текстовых границах выполнения, таких как ящики, адреса, имена заголовков и
аннотаций, а также subject и отправитель `vacation`, тогда как `set`, reason и
handle `vacation`, ключи matcher-а и строки `encoded-character` сохраняют
произвольные октеты.
Декодирование hex и Unicode идёт после quoted escape и dot-unstuffing и до
раскрытия переменных; раскодированное не-UTF-8 значение для текстового поля
даёт parse error. Рекламируемая capability `SIEVE` теперь равна
`fileinto subaddress envelope copy vacation vacation-seconds imap4flags mailbox mboxmetadata special-use variables encoded-character`.

Покрыто `src/sieve/variables_tests.rs` (15 тестов),
`src/sieve/execution_variables_tests.rs` (22 теста),
`src/sieve/execution_vacation_variables_tests.rs` (4 теста),
`src/sieve/encoded_character_tests.rs` (9 тестов), vacation-наборами,
обновлённым тестом capability ManageSieve и blackbox-ожиданиями capability на
Python. Проверочный прогон 2026-12-20 выполнил `cargo fmt --check`, строгий
`cargo clippy --locked --all-targets -- -D warnings` и полный библиотечный
набор на Windows Rust 1.97.0: 1347 passed, 4 ignored. T471 остаётся PARTIAL:
независимый ManageSieve wire-прогон со скриптом variables или
encoded-character и сырыми октетами, сторонний клиент и формальный
conformance corpus RFC 5228 не выполнялись; blackbox-ожидания capability на
Python обновлены, но не исполнялись.

## body в Sieve, T472

Шаг 4 плана работ добавил тест RFC 5173 `body` во внутренний профиль Sieve и
его рекламу в ManageSieve. Парсер принимает match-tags и transform-tags в любом
порядке с `:raw`, `:text` и `:content` и отвергает повторный transform,
неизвестный тег и пустой список content types. `:raw` ищет в необработанных
октетах после первой пустой строки, найденной без строгого CRLF-парсера
заголовков; `:text` - подмножество `:content "text"`, а `:content` фильтрует
MIME-части по типу или паре type/subtype с раскрытием `variables` в ключах,
content types и comparator. Совпадения не переходят границу части;
multipart-часть ищется в prologue и epilogue, `message/rfc822` или
`message/global` - в заголовке вложенного письма, а остальные leaf-части - в
декодированных по transfer encoding байтах с приведением `text/*` к UTF-8
(недекодируемая часть локально откатывается на свои байты). Wildcard-ы не
обновляют match variables. MIME-дерево кэшируется на одно исполнение и
ограничено 16 уровнями и 256 частями; у исполнения есть бюджет сканирования в 8
размеров письма с границами 16-256 MiB и 16 миллионов общих glob-шагов, а его
исчерпание завершает скрипт ошибкой `matcher-work-limit` и implicit keep.
Рекламируемая capability `SIEVE` теперь равна
`fileinto subaddress envelope copy vacation vacation-seconds imap4flags mailbox mboxmetadata special-use variables encoded-character body`.

Покрыто `src/sieve/body_tests.rs` (10 тестов), parser-тестами
`body_requires_capability_and_valid_transform_tags` и
`body_validates_variable_namespaces_and_dynamic_comparator`, тестом общего
glob-бюджета в `src/sieve/matching.rs`, Store delivery-тестом в
`src/store/sieve_body_tests.rs`, обновлённым тестом capability ManageSieve и
blackbox-ожиданиями capability на Python. Проверочный прогон 2026-12-20
выполнил `cargo fmt --check`, строгий
`cargo clippy --locked --all-targets -- -D warnings` и полный библиотечный
набор на Windows Rust 1.97.0: 1361 passed, 4 ignored. T472 остаётся PARTIAL:
независимый ManageSieve wire-прогон со скриптом body, сторонний клиент и
формальный conformance corpus RFC 5173 не выполнялись; blackbox-ожидания

## reject и ereject в Sieve, T473

Шаг 4 плана работ добавил действия RFC 5429 `reject` и `ereject` во
внутренний профиль Sieve и его рекламу в ManageSieve. Оба действия принимают
одну строковую причину, не имеют tagged arguments и требуют capability с тем же
именем. Литеральная причина обязана быть валидным UTF-8, кроме случая, когда
требуется `variables` и причина содержит шаблон; раскрытая причина проверяется
на UTF-8 во время выполнения. В скрипте допускается не более одного действия
reject или ereject, это проверяется при загрузке, и ни одно из них не
разрешено с `vacation`; повторный отказ в сконструированном AST возвращает
`reject-limit`. Исполнение отказа отменяет implicit keep и все delivery actions;
`set` и `stop` сохраняют обычный порядок.

Когда отказались все получатели и каждая причина допустима для протокола, Store
ничего не записывает, а SMTP возвращает 550 с enhanced status 5.7.1 на каждой
строке; причина, разделённая CRLF, становится многострочным ответом RFC 5321.
`ereject` заменяет не-ASCII причину на ASCII fallback `message refused by
recipient policy` для SMTP-отказа. Частичный отказ при нескольких получателях
или не-ASCII причина `reject` приводят к принятию письма и публикации failure
DSN на reverse-path с причиной и `Action: failed`, `Status: 5.7.1`; пустой
reverse-path и NOTIFY без FAILURE его подавляют, а ошибка публикации DSN без
принятого письма возвращает ошибку вместо молчаливого SMTP success.
Рекламируемая capability `SIEVE` теперь равна
`fileinto subaddress envelope copy vacation vacation-seconds imap4flags mailbox mboxmetadata special-use variables encoded-character body reject ereject`.

Покрыто `src/sieve/reject_tests.rs` (7 тестов), `src/store/sieve_reject_tests.rs`
(4 теста), `src/storage_worker/reject_reply_tests.rs` (5 тестов),
`src/storage_worker/sieve_reject_tests.rs` (5 тестов), Linux reactor-тестом
`src/reactor/smtp_hook_tests.rs` (2 теста), обновлённым тестом capability
ManageSieve и blackbox-ожиданиями capability на Python. Проверочный прогон
2026-12-20 выполнил `cargo fmt --check` и строгий
`cargo clippy --locked --all-targets -- -D warnings` на Windows и в Linux
контейнере; полный библиотечный набор на Windows Rust 1.97.0 прошёл: 1382
passed, 4 ignored, а Linux контейнер прогнал два теста smtp_hook. T473 остаётся
PARTIAL: независимый ManageSieve wire-прогон со скриптами reject или ereject,
SMTP-приёмка отказа со сторонним клиентом и формальный conformance corpus RFC
5429 не выполнялись; blackbox-ожидания capability на Python обновлены, но не
исполнялись; семантический MDN fallback RFC 5429 и negotiation UTF-8 SMTP
response не реализованы, DSN отказа является failure DSN.

## mailboxid в Sieve, T474

Шаг 4 плана работ добавил расширение RFC 9042 `mailboxid` во внутренний профиль
Sieve и его рекламу в ManageSieve. Сервер генерирует MAILBOXID RFC 8474 папки из
учётной записи и стабильного числового ID папки (`M` + hex(байты account) + `_` +
decimal ID папки), поэтому значение переживает переименование, не
переиспользуется после удаления и различается у разных учётных записей без
нового поля в журнале каталога папок. `fileinto :mailboxid` доставляет в ящик с
совпавшим ID и откатывается на позиционный ящик, если совпадения нет; с
`:create` откат создаёт позиционный ящик с новым серверным ID, а при совпавшем
ID `:create` игнорируется. `mailboxidexists` требует, чтобы каждый ID списка
принадлежал существующей папке учётной записи. Совместное `:mailboxid` и
`:specialuse` отвергается при загрузке, постоянные литералы objectid проверяются
при загрузке, а шаблоны переменных проверяются во время выполнения.
Офлайн-команда `mailbox-ids <data-dir> <account>` печатает имена папок и их
MAILBOXID в TSV. Рекламируемая capability `SIEVE` теперь равна
`fileinto subaddress envelope copy vacation vacation-seconds imap4flags mailbox mboxmetadata special-use variables encoded-character body reject ereject mailboxid`.

Покрыто `src/mailbox_id_tests.rs` (2 теста), `src/sieve/mailbox_id_tests.rs`
(3 теста), `src/store/sieve_mailbox_id_tests.rs` (2 теста), CLI-тестом в
`src/main_mailbox.rs` (1 тест), обновлённым тестом capability ManageSieve и
blackbox-ожиданиями capability на Python. Проверочный прогон 2026-12-20 выполнил
`cargo fmt --check`, строгий `cargo clippy --locked --all-targets -- -D warnings`
и полный библиотечный набор на Windows Rust 1.97.0: 1389 passed, 4 ignored;
тесты бинарника прошли: 2 passed. T474 остаётся PARTIAL: IMAP OBJECTID (RFC 8474)
не реализован и не рекламируется, поэтому клиент не может получить MAILBOXID по
IMAP; независимый ManageSieve wire-прогон со скриптом mailboxid, живой
офлайн-прогон `mailbox-ids` и сторонний клиент не выполнялись; blackbox-ожидания
capability на Python обновлены, но не исполнялись.

## Веб-почта Roundcube, T475

Шаг 5 плана работ добавил Roundcube отдельным compose-сервисом
(`deploy/roundcube/`) к нативному серверу: IMAP на 143 по STARTTLS, SMTP
submission на 25 по STARTTLS и ManageSieve на 4190 по STARTTLS, все с проверкой
сертификата и имени по CA, смонтированному в `/run/litterkeep/ca.pem`. Образ -
`roundcube/roundcubemail:1.7.7-apache`, база SQLite лежит в томе `roundcube-db`,
HTTP-порт по умолчанию привязан к loopback, сервис имеет
`restart: unless-stopped`, а `compose.same-host.yaml` отображает `MAIL_HOST` на
`host-gateway`. Compose-файлы проверены с `podman-compose` 1.6.0 на podman
6.2.0-rc1 (синтаксис обязательных переменных, политика рестарта в
`podman inspect`, `extra_hosts` как `--add-host`). Живой прогон 2026-12-20 поднял
оба сервиса через `podman-compose up -d` и запустил
`tests/blackbox/roundcube_webmail_acceptance.py`: `webmail: passed=47 failed=0`. Проверки
охватывают форму входа и cookies, окружение задачи mail, AJAX-список против IMAP
EXISTS и UID, просмотр и framed preview, compose и отправку с кириллицей,
проверенные независимым читателем IMAP, копию в Sent, страницу фильтров
ManageSieve и флаги special-use в IMAP LIST.

Зафиксированы две находки. Сервер отвергает high-bit октеты тела без
`BODY=8BITMIME` (RFC 6152) ответом `552 5.3.4 message too large`, поэтому для
Roundcube 1.7.7, который шлёт 8bit без этого MAIL-параметра, в `roundcube.inc.php`
включён `force_7bit = true`; поведение сервера остаётся как в
`tests/blackbox/smtp_size_declaration.py`. Roundcube показывает только
подписанные папки. На стенде T475 подписанной была `Sent`, поэтому Roundcube
показывал INBOX и Sent; остальные папки появляются после подписки в Settings >
Folders. При создании учётной записи список подписок пуст (подтверждено на
свежем стенде в T477: `LSUB` и `LIST (SUBSCRIBED)` не вернули ни одной записи
для alice, bob и qa). Сервер же отдаёт все папки учётной записи с флагами
special-use на `LIST "" "*"`, добавляет `\Subscribed` только подписанным папкам
на `LIST "" "*" RETURN (SUBSCRIBED)`, а `LIST (SUBSCRIBED)` и `LSUB` возвращают
только подписанные папки.

Не проверялись: сертификат публичного CA, TLS reverse proxy и удалённый доступ
из браузера, загрузка и скачивание вложений через Roundcube, бэкап и
восстановление тома `roundcube-db`, сохранение или активация скрипта Sieve через
плагин ManageSieve в Roundcube и Docker Compose (проверялся только
podman-compose).

## Совместимость клиентов, T476

В прогоне T476 единственным сторонним почтовым клиентом, проверенным против
сервера, была веб-почта Roundcube 1.7.7 из T475, которая работает с IMAP, SMTP
submission и фильтрами ManageSieve через используемые ею PHP-библиотеки, включая
PEAR Net_IMAP и Net_SMTP. Ранний прогон на TECNO CH6i использовал собственный
Android-клиент проекта (чистый прогон G12) и не является свидетельством
совместимости стороннего клиента. Thunderbird 162.0 установлен на
Windows-рабочей станции, но прогон T476 его не задействовал: на станции уже была
открыта сессия Thunderbird, а попытка без `-no-remote` завершилась без
инициализации отдельного профиля. Совместимость Thunderbird 162.0 по IMAP
проверена позже в изолированном профиле в T477 (см. ниже). Сторонние мобильные
клиенты не проверялись, потому что Android-устройство не подключено. Других
расхождений клиента, кроме двух находок T475, не найдено. T476 остаётся PARTIAL:
сторонние мобильные клиенты остаются непроверенными.

## Совместимость с Thunderbird, T477

Thunderbird 162.0 (Windows release build 20261203224436) проверен против
Linux-релиза сервера, собранного из текущего HEAD, по STARTTLS в изолированном
временном профиле, запущенном с `-no-remote -headless -profile`. Скрипт
`tests/blackbox/thunderbird_acceptance.py` засевает письмо с кириллической темой
и телом по SMTP, подтверждает его по IMAP независимым читателем, инициализирует
профиль, импортирует тестовый CA в `cert9.db` через NSS API установленного
Thunderbird, пишет SDR-шифрованные логины для `imap://127.0.0.1` и
`smtp://127.0.0.1` в `logins.json` и запускает Thunderbird с протокольным
журналом IMAP и SMTP. Живой прогон 2026-12-20 завершился результатом
`thunderbird: passed=22 failed=0`.

Протокольный журнал показывает STARTTLS, AUTHENTICATE PLAIN, `ID ("name"
"Thunderbird" "version" "162.0")`, `ENABLE UTF8=ACCEPT`, `LIST (SUBSCRIBED) ""
"*" RETURN (SPECIAL-USE)`, `SELECT "INBOX"`, `UID FETCH 1:* (FLAGS)`, UID FETCH
`BODY.PEEK[HEADER.FIELDS (...)]` и `BODY.PEEK[]`, а также `NAMESPACE`; все tagged
ответы OK (BAD=0, NO=0). Локальный mbox `ImapMail/127.0.0.1/INBOX` содержит
засеянные тему и тело, а `INBOX.msf` содержит тему. У свежей учётной записи не
было подписок (`LSUB` и `LIST (SUBSCRIBED)` не вернули ни одной записи для alice,
bob и qa); Thunderbird принял пустой список без ошибок.

Не проверялись: SMTP submission через Thunderbird, плагин ManageSieve,
UI-действия (флаги, перемещение, удаление, поиск), вложения и сторонние мобильные
клиенты. T476 остаётся PARTIAL из-за мобильных клиентов.

---

[Навигация по документации](README.md) · [Статус проекта](./STATUS.md) · [README](../../README.md)
