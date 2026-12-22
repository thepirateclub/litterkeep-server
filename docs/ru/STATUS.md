# Статус проекта

Страница отвечает на три вопроса: насколько сервер готов, что уже работает и
проверено, а что ещё запланировано. Детальные протокольные профили остаются в
[`docs/ru/`](README.md), машинно-читаемая матрица приёмки - в
[`docs/acceptance.tsv`](../acceptance.tsv).

> **Коротко:** это самостоятельный почтовый сервер на Rust с собственными
> протокольными парсерами, MIME/Sieve-разбором и файловым хранилищем. Реализованы
> и проверены SMTP submission, IMAP4rev1, POP3 и ManageSieve на уровне
> wire-профиля. Проект не претендует на полноту RFC. Единственный сторонний
> Два сторонних клиента подтверждены живыми прогонами: веб-почта Roundcube
> 1.7.7 (T475) и Thunderbird 162.0 по IMAP в изолированном профиле (T477);
> сторонние мобильные клиенты не проверялись (T476).

**Английская версия этой страницы - [STATUS.md](../../STATUS.md).**

## Как читать этот документ

Обозначения взяты из проектной конвенции и используются одинаково во всех
доках:

| Обозначение | Значение |
|---|---|
| **PASS** | Есть типизированный парсер, переход состояния реактора или исполнения и профильный тест. Функция подтверждена независимой wire-проверкой. |
| **PARTIAL** | Намеренно ограниченная семантика. `CAPABILITY` не выдаёт её за более широкое расширение. Граница названа явно. |
| **NOT STARTED** | Не реализовано и не рекламируется. |

Дата сверки: **2026-12-20**. Источники: `README.md`, `docs/ru/imap-profile.md`,
`docs/ru/protocol-coverage.md`, `docs/ru/sieve-extension-audit.md`,
`docs/ru/sieve-coverage.md`, `docs/ru/sieve-vacation.md`, `docs/ru/operations.md`,
`docs/ru/webmail.md`, `docs/ru/acceptance.md`.

## Сводная готовность

| Подсистема | Статус | Что подтверждено | Детали |
|---|---|---|---|
| SMTP submission | **PASS** | Implicit TLS и STARTTLS, `AUTH PLAIN`, `DSN` через EHLO, `MAIL RET`/`ENVID`, `RCPT NOTIFY`/`ORCPT`, DATA и BDAT, phase timeouts по RFC 5321. Полная семантика итоговых DSN-уведомлений по каждому маршруту остаётся неподтверждённой | [protocol-coverage](protocol-coverage.md#smtp) |
| IMAP4rev1 | **PARTIAL** | Группы команд и свойств из матрицы; полный профиль ещё не закрыт, точные статусы и границы - в [матрице](imap-profile.md) | [imap-profile](imap-profile.md) |
| IMAP4rev2 (RFC 9051) | **PARTIAL** | Объявляется стандартным профилем вместе с IMAP4rev1 и `UTF8=ACCEPT`. `ENABLE IMAP4rev2` переводит `CHECK` в tagged BAD, `SEARCH` в ESEARCH с обязательным `COUNT`, добавляет `OLDNAME` на SELECT/EXAMINE, untagged `COPYUID` до `EXPUNGE` для MOVE, обработку явного `CHARSET` и multi-pattern LIST по RFC 5258. Unit-тесты и живой wire-прогон двух профилей (`tests/blackbox/imap_rev2_utf8_only_acceptance.py`, профиль `standard`, матрица T467); OLDNAME для CREATE/DELETE/RENAME/APPEND и полная грамматика команд остаются границами матрицы | [imap-profile](imap-profile.md) |
| IMAP UTF8=ONLY (RFC 9755) | **PARTIAL** | Строгий процессный профиль через `imap_utf8_only = true`: CAPABILITY несёт только `IMAP4rev1` и `UTF8=ONLY`; после аутентификации гейт отвечает `NO [CANNOT] ENABLE UTF8=ACCEPT required` до `ENABLE UTF8=ACCEPT`; modified UTF-7 не декодируется. Unit-тесты и тот же живой wire-прогон (профиль `utf8-only`, матрица T468); гейт включается после аутентификации, сторонние клиенты не проверялись | [imap-profile](imap-profile.md) |
| POP3 | **PASS** | STARTTLS/STLS и implicit TLS, `USER`/`PASS`, `RETR`/`DELE`, maildrop leases, UIDL через restart | [protocol-coverage](protocol-coverage.md#pop3) |
| ManageSieve | **PASS** | STARTTLS, SASL PLAIN, SCRAM-SHA-1, SCRAM-SHA-256, SCRAM-SHA-256-PLUS, `CHECKSCRIPT`/`PUTSCRIPT`/`LISTSCRIPTS`/`GETSCRIPT`/`SETACTIVE`/`DELETESCRIPT`/`RENAMESCRIPT`, literals | [sieve-coverage](sieve-coverage.md) |
| Sieve | **PARTIAL** | Базовый RFC 5228 профиль, `fileinto`, `redirect`, `keep`/`discard`, header/address/size tests, diagnostics; рекламируются RFC 5490 `mailbox` и `mboxmetadata` (`fileinto :create`, `mailboxexists`, `metadata`, `metadataexists`), RFC 8579 `special-use` (`specialuse_exists`, `fileinto :specialuse`), RFC 5229 `variables` (`set` с шестью modifier-ами, `string`, раскрытие переменных), RFC 5228 `encoded-character` (`${hex:...}`, `${unicode:...}`), RFC 5173 `body` (`:raw`, `:content`, `:text`) и RFC 5429 `reject`/`ereject` (протокольный SMTP-отказ 550 5.7.1, многострочная причина, failure DSN с причиной) и RFC 9042 `mailboxid` (`fileinto :mailboxid`, `mailboxidexists`, серверный RFC 8474 MAILBOXID) | [sieve-coverage](sieve-coverage.md), [audit](sieve-extension-audit.md) |
| Файловое хранилище | **PASS** | Формат `litterkeep-store-v2`, durable journals, atomic blob publish, recovery, `check`, `backup`, `restore` | [storage-format](storage-format.md) |
| Исходящая доставка | **PASS** | Durable очередь, single-flight scheduler на Linux, retry policy, локальный DSN после permanent failure, TLS route с закреплённым SAN и CA. Проверен явный relay peer; доставка в публичный интернет не проверялась | [protocol-coverage](protocol-coverage.md#outbound-smtp) |
| Исходящая MX-маршрутизация | **PARTIAL** | MX-resolver и выбор маршрута: nameserver и options из `/etc/resolv.conf`, сортировка MX по preference, цепочка CNAME, откат на A/AAAA, null MX, перебор только при ошибке соединения, не больше 8 пулов маршрутов. Покрыто unit-тестами и живым прогоном на локальный подставной resolver и локальный подставной MX (`tests/blackbox/mx_outbound_acceptance.py`, 5 проверок, порядок приоритетов и переход после отказа соединения); доставка на реальный удалённый MX не проверялась | [operations](operations.md#входящий-mx-и-mx-маршрутизация) |
| Входящий MX-слушатель | **PARTIAL** | `serve-mx` и `serve-mx-starttls`: SMTP без `AUTH`, без релея, только локальные получатели. Тесты реактора и живой wire-прогон независимым клиентом (`tests/blackbox/mx_inbound_acceptance.py`, 8 проверок, письмо прочитано через IMAP после перезапуска); `serve-mx-starttls` на проводе и реальный DNSBL или ограничитель скорости не проверялись | [operations](operations.md#входящий-mx-и-mx-маршрутизация) |
| Реестр и офлайн-администрирование | **PARTIAL** | Версионированный реестр с контрольными суммами, встроенный тестовый профиль заменяется первым явным доменом, `user`/`domain`/`alias`, блокировка `must_change_password`, квоты учётных записей, алиасы до 8 переходов. Покрыто `src/admin_tests.rs` и `src/registry/tests.rs` и живым прогоном из трёх фаз (`tests/blackbox/registry_cli_acceptance.py`, 23 проверки): списки и `check`, отказ входа при must_change, доставка на алиас, отказ второго писателя Store, запись CLI не видна запущенному снимку и видна после перезапуска; одновременная запись реестра из нескольких процессов CLI не проверялась | [operations](operations.md#учётные-записи-домены-и-алиасы) |
| Файл конфигурации | **PARTIAL** | Строгий парсер `server.conf` для лимитов, антиабуз-политики, журнала, TLS-материала, DKIM и hooks покрыт unit-тестами; действие при старте подтверждено живыми прогонами для лимитов, антиабуз-политики (три перезапущенные конфигурации), журнала и ротации TLS | [operations](operations.md#файл-конфигурации) |
| Подпись DKIM | **PARTIAL** | RSA-2048 PKCS#1 v1.5 SHA-256 с канонизацией relaxed/relaxed, `dkim-record` и `dkim-sign`; `src/dkim/tests.rs` и живая доставка, подпись которой проверена независимым верификатором (`tests/blackbox/dkim_live_acceptance.py`). Ротация ключа и проверка на реальном принимающем MTA не выполнялись | [operations](operations.md#dkim) |
| Hooks фильтра | **PARTIAL** | Протокол hooks v1 через Unix-domain socket, нормализация вердикта, карантин только в `data_end`, размыкание цепи после 5 отказов; `src/hooks/tests.rs`, тесты реактора и живой прогон с внешним процессом фильтра (15 проверок, `tests/blackbox/hook_live_acceptance.py`). Неисполнение Sieve при карантине и точка `outbound` не проверялись | [operations](operations.md#hooks) |
| IMAP QUOTA (RFC 9208) | **PARTIAL** | `GETQUOTAROOT`, `GETQUOTA` и ресурс `STORAGE` в единицах по 1024 октета; `SETQUOTA` всегда отвергается; wire-тесты и живой сетевой прогон (`tests/blackbox/imap_quota_metadata_acceptance.py`, APPEND в пределах и сверх квоты, использование не меняется после отказа) | [imap-profile](imap-profile.md) |
| IMAP METADATA (RFC 5464) | **PARTIAL** | `GETMETADATA`/`SETMETADATA` через durable журнал `LKMD` v1 с ограничениями имени, значения и числа entry; wire-тесты и живой сетевой прогон с лимитами и перезапуском; значение, отправленное литералом, отвергается с `BAD invalid command syntax` | [imap-profile](imap-profile.md) |
| Эксплуатационный контур | **PARTIAL** | `init`, `seed`, `check` и `backup` имеют независимые прогоны; `user`/`domain`/`alias`, `import-mailcow`, `backup`, `restore` и команды `runtime` имеют живые прогоны (`tests/blackbox/registry_cli_acceptance.py`, `mailcow_import_acceptance.py`, `operations_backup_acceptance.py`, `operations_lifecycle_acceptance.py`, матрица T449, T451, T453, T454, T466); `import-maildir` и `sieve-errors` покрыты только тестами (матрица T448); `mailbox-ids` покрыта только CLI unit-тестом | [operations](operations.md) |
| POPPASSD | **PARTIAL** | Отдельный сервис на implicit TLS, POP3-подобный диалог, ротация через слой Admin; покрыто тестами и живым прогоном по сети с независимым Python TLS-клиентом (19 проверок, `tests/blackbox/poppassd_password_change.py`); сторонний клиент не проверялся; systemd-юнит подтверждён прогоном жизненного цикла (T464) | [operations](operations.md#poppassd) |
| Развёртывание на systemd-хосте | **PARTIAL** | Настоящий TLS-фронтенд, антиабуз-политика, экспозиция метрик с документированными порогами алертов, онлайн-бэкап и восстановление на объёме и жизненный цикл systemd-юнитов проверены на чистой podman-машине Fedora Linux 44 с локальным CA (`tests/blackbox/operations_*_acceptance.py`, 185 проверок в четырёх скриптах, матрица T453, T454, T463-T466). Не проверялись: фактическая перезагрузка (общая podman-машина с чужим контейнером), сертификат публичного CA, bare-metal хост и развёртывание Alertmanager | [operations](operations.md#чек-лист-развёртывания) |
| Импорт Maildir и миграция с mailcow | **PARTIAL** | Офлайн-импорт Maildir++ через единственного владельца Store с возобновляемым журналом, раскладка vmail mailcow, алиасы из выгрузки, Sieve-скрипты; `import-mailcow` распознаёт файлы mail_crypt и Dovecot-LZ4 и восстанавливает переводы строк CRLF. Живой прогон 2026-12-20 против dovecot 2.3.21.1-6 из mailcow в podman (`tests/blackbox/mailcow_import_acceptance.py`): dry-run насчитал шифрованное хранилище, расшифрованная выгрузка dovecot перенесла 1 учётную запись, 2 алиаса, 2 письма в INBOX и Junk и активный Sieve-скрипт, прочитанные через IMAP и ManageSieve. Сырое шифрованное хранилище импортёр не расшифровывает; состояние SQL mailcow, хэши паролей и персональные квоты не переносились | [operations](operations.md#импорт-maildir-и-миграция-с-mailcow) |
| Веб-почта (Roundcube) | **PASS** | Отдельный compose-сервис `roundcube/roundcubemail:1.7.7-apache` к нативным TLS-портам (IMAP 143, SMTP submission 25, ManageSieve 4190), том SQLite, HTTP-порт на loopback и `restart: unless-stopped`. Живой прогон 2026-12-20 с `podman-compose` 1.6.0 на podman 6.2.0-rc1 (`tests/blackbox/roundcube_webmail_acceptance.py`, 47 проверок): вход, список писем, просмотр и preview, отправка с кириллицей, копия в Sent, страница фильтров, special-use в LIST. Не проверялись: сертификат публичного CA, TLS reverse proxy, вложения, бэкап тома и Docker Compose (матрица T475) | [webmail](webmail.md) |
| Совместимость клиентов | **PARTIAL** | Два сторонних клиента подтверждены живыми прогонами: веб-почта Roundcube 1.7.7 (матрица T475) и Thunderbird 162.0 по IMAP в изолированном профиле (матрица T477). Найденные границы: сервер требует `BODY=8BITMIME` для high-bit тела, поэтому в Roundcube включён `force_7bit`; Roundcube показывает только подписанные папки; Thunderbird проверялся по IMAP без SMTP submission, ManageSieve, UI-действий и вложений. Сторонние мобильные клиенты не проверялись (матрица T476); ранний прогон на TECNO CH6i использовал собственный Android-клиент проекта | [webmail](webmail.md) |

## Приёмка в цифрах

Матрица [`docs/acceptance.tsv`](../acceptance.tsv) содержит 472 проверки:

| Статус | Сколько | Значение |
|---|---:|---|
| `PASS` | 359 | Проверка выполнена и подтверждена независимым наблюдением |
| `PARTIAL` | 101 | Подтверждена только часть границы, остальное названо явно |
| `SUPERSEDED` | 8 | Ранняя контрольная точка, заменена более поздней проверкой |
| `BLOCKED` | 1 | Проверка не могла быть выполнена по внешней причине |
| `FAIL` | 1 | Проверка выполнена и не прошла |
| `GAP` | 1 | Зафиксированный пробел без попытки проверки |
| `NOT RUN` | 1 | Подготовлено, но не запускалось |

Формат колонок и смысл статусов разобраны в
[`docs/ru/acceptance.md`](acceptance.md#формат-матрицы).

## Что сделано и проверено

### SMTP submission

Один процесс принимает submission на 1465 (implicit TLS) и 1587 (STARTTLS).
TLS handshake завершается до выдачи любого greeting-а, поэтому учётные данные
не уходят открытым текстом. `AUTH PLAIN` работает только после TLS.

Принят typed envelope и проходит через DATA и BDAT к единственному владельцу
Store, сохраняется в commit-linked sidecar и восстанавливается после reopen.
RFC 3461 `DSN` рекламируется через EHLO; независимые raw-socket peers
подтвердили capability, приём `MAIL RET=HDRS ENVID=...`, `RCPT NOTIFY=FAILURE
ORCPT=...`, завершение DATA и отказ тех же параметров после HELO.

Фаза доставки ограничена RFC 5321 timeouts, настраиваемыми при старте
процесса. Ошибка ввода-вывода уничтожает грязное соединение, durable job
переводится в retry policy, а канал не возвращается в pool.

### IMAP4rev1

Работают `CAPABILITY`, `ID`, `NOOP`, `LOGOUT`, `STARTTLS`, `LOGIN`,
`AUTHENTICATE PLAIN` с SASL-IR, `NAMESPACE`, `ENABLE`, `CREATE`/`DELETE`/
`RENAME`, `SUBSCRIBE`/`UNSUBSCRIBE`, `SELECT`/`EXAMINE`, `APPEND`, `FETCH`,
`UID FETCH`, `SEARCH`, `UID SEARCH`, `STORE`, `UID STORE`, `COPY`/`MOVE`,
`EXPUNGE`/`UID EXPUNGE`, `CLOSE`, `UNSELECT`, `CHECK`, `IDLE`/`DONE`,
`LIST SPECIAL-USE`, `RETURN`, `CREATE USE`.

Ключевые подтверждённые свойства: `APPEND` атомарно сохраняет начальные флаги
и `INTERNALDATE` вместе с UID; событийный IDLE будит только выбранные сессии и
после durable APPEND возвращается к обычным командам через `DONE`; durable
каталог папок отдаёт `SPECIAL-USE` по умолчанию; `RENAME` сохраняет
стабильные внутренние ID всему поддереву; `DELETE` окончательно выводит ID из
оборота и отказывает для INBOX или папки с детьми; `LSUB` показывает
отсутствующие подписки как `\Noselect`; `STATUS` читает счётчики без выбора
папки; `EXPUNGE` перестраивает sequence numbers, не переиспользуя UID, и
запрещён после `EXAMINE`.

IMAP-слушатель работает в одном из двух процессных профилей, выбираемых ключом
`imap_utf8_only` в `server.conf`. Стандартный профиль по умолчанию объявляет
`IMAP4rev1`, `IMAP4rev2` и `UTF8=ACCEPT`; `ENABLE IMAP4rev2` переводит сессию в
семантику rev2 и UTF-8 строковый режим, после чего `CHECK` получает tagged BAD,
`SEARCH`/`UID SEARCH` всегда отвечают `ESEARCH` с `COUNT`, явный
`SEARCH CHARSET` разрешён, `SELECT`/`EXAMINE` имени не в NFC добавляют extended
data item `OLDNAME` в unsolicited LIST, `EXAMINE` завершается
`[READ-ONLY] EXAMINE completed`, `MOVE`/`UID MOVE` шлют `* OK [COPYUID ...]` до
`EXPUNGE`, а `LIST` принимает multi-pattern список RFC 5258. Строгий профиль
(`imap_utf8_only = true`) объявляет вместо них `IMAP4rev1` и `UTF8=ONLY` и требует
`ENABLE UTF8=ACCEPT` для mailbox-, search- и fetch-команд после аутентификации;
синхронный APPEND literal до `ENABLE` отклоняется сразу с `NO [CANNOT]` без
continuation. Оба профиля прошли живой wire-прогон
`tests/blackbox/imap_rev2_utf8_only_acceptance.py` на общей podman-машине
Fedora Linux 44 с release-бинарником и локальным CA (матрица T467 и T468).
Устаревшие rev1-ответы (`* n RECENT`, `\Recent`, `STATUS RECENT`, `LSUB`,
`SEARCH NEW`) остаются доступны rev1-клиентам, а названные границы перечислены в
матрице.

Точная построчная матрица со статусом и проверяемой границей - в
[`docs/ru/imap-profile.md`](imap-profile.md).

RFC 9208 QUOTA и RFC 5464 METADATA тоже обслуживаются, в намеренно
ограниченном виде: `GETQUOTAROOT`/`GETQUOTA` с ресурсом `STORAGE` на корне `""`,
`SETQUOTA` всегда отвергается, а `GETMETADATA`/`SETMETADATA` без options работают
по entry `/private/` и `/shared/` durable журнала `LKMD` v1. Оба покрыты
wire-тестами `src/reactor/imap_quota_tests.rs` и
`src/reactor/imap_metadata_tests.rs`; независимый живой сетевой прогон
(`tests/blackbox/imap_quota_metadata_acceptance.py`) проверил отчёт квоты, отказ
`SETQUOTA`, APPEND сверх квоты с неизменным использованием, лимиты metadata,
удаление и сохранность после перезапуска.

### POP3

`serve-pop3-starttls` на 1110 и `serve-pop3-tls` на 1995. STLS обязателен
до `PASS`, либо implicit TLS. Проверен порядок команд, отказ `NOOP` вне
TRANSACTION по RFC 1939 §5, лимит 40 символов на аргумент по RFC 1939 §3,
`UIDL` переживает restart, удаление через maildrop lease.

### ManageSieve

Все четыре listener-а в одном процессе, поэтому каталог скриптов, SMTP
доставка и IMAP-видимость разделяют ровно одного владельца Store. Реализованы
STARTTLS, SASL PLAIN с initial-response и challenge/response flow, SCRAM-SHA-1,
SCRAM-SHA-256 и SCRAM-SHA-256-PLUS при наличии TLS 1.3 exporter, синхронные и
фрагментированные literals, полный набор команд каталога скриптов.

### Sieve

Рекламируемая capability строго ограничена:
`fileinto subaddress envelope copy vacation vacation-seconds imap4flags mailbox mboxmetadata special-use variables encoded-character body reject ereject mailboxid`.

RFC 5490 `mailbox` и `mboxmetadata` рекламируются: `fileinto :create`,
`mailboxexists`, `metadata` и `metadataexists` читают каталог папок Store и
долговечные аннотации ящика доставляемой учётной записи.

RFC 8579 `special-use` тоже рекламируется: `specialuse_exists` проверяет
special-use атрибуты указанного ящика или любого ящика учётной записи, а
`fileinto :specialuse` выбирает ящик по типизированному special-use атрибуту
каталога папок Store, сохраняет позиционный ящик по умолчанию, если атрибут
назначен ему, и назначает атрибут ящику, созданному через `:create` после
отката. Постоянные литералы атрибута проверяются при загрузке; скрипт с
`variables` может подставить атрибут, и результат проверяется во время
выполнения.

RFC 5229 `variables` рекламируется: `set` с шестью modifier-ами, тест `string`,
область видимости скрипта, match captures и раскрытие переменных во время
выполнения в строках условий и действий, целях `fileinto`/`redirect`, строках
`vacation`, metadata и special-use атрибутах, comparator и envelope-part
селекторах. RFC 5228 `encoded-character` (`${hex:...}`, `${unicode:...}`)
тоже рекламируется. Значения хранятся как октеты без lossy UTF-8; строгий
UTF-8 нужен только на текстовых границах выполнения (ящик, адрес, имена
заголовков и аннотаций, comparator и envelope-part селекторы, subject и
отправитель vacation). `:length` и обрезание значения считают валидный UTF-8
scalar value за один символ, а каждый некорректный октет - за один символ.
Decimal-ссылка на capture, переполняющая машинный индекс, отвергается при
загрузке, а раскодированная октетная строка для текстового поля даёт parse
error.

RFC 5173 `body` рекламируется: `:raw` ищет в необработанном теле после
первой пустой строки даже при синтаксически повреждённом header-блоке;
`:text` совпадает с подмножеством `:content "text"`, а `:content` фильтрует
MIME-части по типу или паре type/subtype. Совпадения не переходят границы
частей; multipart-часть ищется в prologue и epilogue, `message/rfc822` и
`message/global` в заголовке вложенного письма, остальные leaf-части в
декодированных по transfer encoding байтах с приведением `text/*` к UTF-8
(недекодируемая часть локально остаётся сырыми байтами). Wildcard-ы не
обновляют match variables. Дерево разбора кэшируется на одно исполнение и
ограничено 16 уровнями и 256 частями; у исполнения есть бюджет сканирования
в 8 размеров письма (от 16 до 256 MiB) и 16 миллионов общих glob-шагов, а
его исчерпание завершает скрипт ошибкой `matcher-work-limit` и implicit keep.

RFC 5429 `reject` и `ereject` рекламируются: отказ политики отменяет implicit
keep и все delivery actions; когда отказались все получатели и причину можно
передать по SMTP, ничего не записывается, а SMTP возвращает 550 с enhanced
status 5.7.1 на каждой строке многострочной причины. `ereject` заменяет
не-ASCII причину ASCII fallback для SMTP-отказа. Частичный отказ при нескольких
получателях или не-ASCII причина `reject` приводят к принятию письма и
публикации failure DSN с причиной (`Action: failed`, `Status: 5.7.1`); пустой
reverse-path или NOTIFY без FAILURE подавляют этот DSN.

RFC 9042 `mailboxid` рекламируется: сервер генерирует MAILBOXID RFC 8474 из
учётной записи и стабильного числового ID папки, поэтому значение переживает
переименование и не переиспользуется после удаления. `fileinto :mailboxid`
выбирает ящик с совпавшим ID и откатывается на позиционный ящик, если
совпадения нет; с `:create` откат создаёт позиционный ящик с новым серверным
ID. `mailboxidexists` требует существования каждого ID из списка, `:mailboxid`
вместе с `:specialuse` отвергается при загрузке, а оба аргумента раскрывают
переменные во время выполнения. Офлайн-команда `mailbox-ids` печатает имена
папок и их MAILBOXID.

Диагностика ошибок доступна владельцу через `sieve-errors`: каждая строка
содержит delivery transaction, account, фактически исполненную версию скрипта
и типизированный код ошибки. Журнал ограничен 1 MiB, и исчерпание квоты
отклоняет transaction до SMTP success, а не принимает письмо без обещанной
диагностики.

### Файловое хранилище

Blob публикуется через temporary file, `fsync`, atomic rename и directory sync.
Mailbox links, флаги, папки, подписки, Recent, Sieve, diagnostics, очередь и
global transaction commits используют framed append-only journals. Полный
неверный frame считается corruption, неполный tail безопасно обрезается.
Metadata entries используют собственный append-only журнал `LKMD` v1, а
`restore` пишет бэкап только в отсутствующее или пустое назначение и запускает
checker на результате.

UID монотонен внутри mailbox и не переиспользуется после EXPUNGE. COPY делит
immutable blob, MOVE публикует destination и source tombstone одной
transaction. Автоматической миграции с ранних dev-форматов нет: неизвестный или
непомеченный каталог с mail data отклоняется.

### Эксплуатационный контур

`init` создаёт локальные acceptance-аккаунты с Argon2id PHC и случайными
паролями в `test-accounts.tsv`. `seed` заполняет тестовые ящики по манифесту
`tests/fixtures/seed-manifest.tsv` и не удваивает fixtures при повторном
запуске. `check` берёт эксклюзивную блокировку Store, выполняет штатное
восстановление и читает каждый blob, на который ссылается mailbox или ожидающая
доставка; orphan blobs только подсчитываются. `backup` требует остановленного
Store owner-а. `user`, `domain` и `alias` меняют офлайн-реестр; `import-maildir`
и `import-mailcow` импортируют почту офлайн через единственного владельца Store;
`restore` восстанавливает хранилище из бэкапа; `dkim-record` и `dkim-sign`
работают с DKIM-ключом; `serve-poppassd-tls` меняет пароли по implicit TLS.
`server.conf` (или `LITTERKEEP_CONFIG`) задаёт лимиты, антиабуз-политику,
политику журнала, TLS-материал, DKIM и hooks. Systemd-юниты из `deploy/` были
задействованы на чистой podman-машине Fedora Linux 44: запуск, перезагрузка,
перезапуск после `SIGKILL`, корректная остановка при активных соединениях и
юнит POPPASSD (`tests/blackbox/operations_lifecycle_acceptance.py`, 42 проверки).

Допуск соединений (`max_sessions`, `max_sessions_per_ip`,
`connection_rate_limit`) и блокировка неудачных входов (`auth_failure_limit`,
`auth_block_seconds`) действуют для каждого клиентского адреса на SMTP, IMAP,
POP3 и ManageSieve; политика проверена `src/abuse_tests.rs` (12 тестов) и
`tests/blackbox/operations_abuse_acceptance.py` (36 проверок). `runtime metrics`
отдаёт текст Prometheus через локальный control socket; рекомендуемые пороги
warning и critical находятся в
[`docs/ru/operations.md`](operations.md#метрики-и-алерты). `runtime backup` и
`restore` проверены на 303 связях сообщений
(`tests/blackbox/operations_backup_acceptance.py`, 46 проверок).

Runtime control socket возвращает только метаданные жизненного цикла: состояние
задачи, generation-protected ID и удерживаемые ресурсы. Тела писем, пароли и
TLS-ключи не возвращаются и не логируются. Сокет создаётся как
`$TMPDIR/litterkeep-control-<pid>.sock` с режимом 0600, а его путь хранится в
`<data-dir>/runtime.control` с режимом 0600.

### Веб-почта и совместимость клиентов

Roundcube 1.7.7 работает отдельным compose-сервисом из
`deploy/roundcube/compose.yaml`, а сервер остаётся нативным systemd-сервисом.
Он подключается к IMAP на 143, SMTP submission на 25 и ManageSieve на 4190 по
STARTTLS, проверяет сертификат и имя по смонтированному CA, хранит базу SQLite в
томе `roundcube-db` и имеет `restart: unless-stopped`. Живой прогон 2026-12-20
поднял оба сервиса через `podman-compose` 1.6.0 на podman 6.2.0-rc1 и прошёл все
47 проверок `tests/blackbox/roundcube_webmail_acceptance.py`: форма входа и cookies, список
писем против IMAP EXISTS и UID, просмотр и preview, compose и отправка с
кириллицей, проверенные независимым читателем IMAP, копия в Sent, страница
фильтров ManageSieve и флаги special-use в LIST. Подробности и границы - в
[docs/ru/webmail.md](webmail.md).

Зафиксированы две находки. Сервер отвергает high-bit октеты тела без
`BODY=8BITMIME` ответом `552 5.3.4 message too large` (RFC 6152, закреплено в
`tests/blackbox/smtp_size_declaration.py`), поэтому в `roundcube.inc.php` задан
`force_7bit = true`: Roundcube 1.7.7 шлёт 8bit без этого MAIL-параметра.
Roundcube показывает только подписанные папки. При создании учётной записи
список подписок пуст (подтверждено на свежем стенде в T477); на стенде T475
подписанной была `Sent`, поэтому Roundcube показывал INBOX и Sent, а остальные
папки появляются после подписки в Settings > Folders. Сервер на `LIST`
возвращает все папки с флагами special-use.

Thunderbird 162.0 (Windows release build 20261203224436) проверен по IMAP в
изолированном временном профиле, запущенном с `-no-remote -headless -profile`.
Живой прогон 2026-12-20 `tests/blackbox/thunderbird_acceptance.py` прошёл 22
проверки без падений: STARTTLS, AUTHENTICATE PLAIN, ID, ENABLE UTF8=ACCEPT, LIST,
NAMESPACE, SELECT INBOX и FETCH только с ответами OK, а засеянное письмо
появилось в локальных INBOX и INBOX.msf. Подробности - в
[docs/ru/webmail.md](webmail.md). T475 и T477 - PASS; T476 - PARTIAL, потому что
сторонние мобильные клиенты не проверялись (Android-устройство не подключено), а
ранний прогон на TECNO CH6i использовал собственный Android-клиент проекта.

### Реестр, администрирование и конфигурация

Домены, учётные записи и алиасы лежат в версионированном реестре с контрольными
суммами в `<data-dir>/registry/` (записи `litterkeep-registry v1`). При пустом
реестре действует встроенный тестовый профиль: `owned` домены `test`,
`litterkeep.test` и `xn--bcher-kva.test` с основным `litterkeep.test`, и `peer`
домен `peer.test`; первый явно добавленный домен заменяет его целиком. `user add`
создаёт учётную запись в `owned` домене с паролем из файла, необязательными
`--quota` и `--must-change`; `--must-change` блокирует протокольный вход, пока
пароль не сменён через `user passwd` или POPPASSD. Алиасы разрешаются только внутри
`owned` доменов, до 8 переходов, и не являются логинами. Это покрыто
`src/admin_tests.rs` и `src/registry/tests.rs`.

### DKIM, hooks и MX

Когда заданы `dkim_key`, `dkim_selector` и `dkim_domain`, исходящая почта
подписывается RSA-2048 PKCS#1 v1.5 SHA-256 с канонизацией relaxed/relaxed; покрыто
`src/dkim/tests.rs`. Когда задан `hook_socket`, внешний фильтр опрашивается через
Unix-domain socket в точках `connect`, `mail_from`, `rcpt_to`, `data_end` и
`outbound`; вердикты - accept, quarantine, reject и tempfail, quarantine
действует только в `data_end`, а 5 подряд отказов размыкают цепь на 60 секунд.
Покрыто `src/hooks/tests.rs` и тестами реактора.

`serve-mx` и `serve-mx-starttls` принимают почту от других MTA без `AUTH` и без
релея, только для локальных получателей. Исходящая MX-политика разрешает домены
получателей через `/etc/resolv.conf`, сортирует MX-записи по preference,
откатывается на A/AAAA при отсутствии MX и пробует следующий хост только после
ошибки соединения; resolver и выбор маршрута покрыты unit-тестами. Доставка на
публичный MX через интернет не проверялась.

## Частично реализовано

| Область | Статус | Что ограничено |
|---|---|---|
| IMAP `CAPABILITY`, `ID`, `NOOP`, `LOGOUT` | PARTIAL | `ID` отвечает `* ID NIL`, чтобы не выдавать отпечаток реализации. Неперечисленные расширения не поддерживаются |
| IMAP `LIST`, `LSUB`, `STATUS` | PARTIAL | Multi-namespace и breakout naming не реализованы; `LIST` принимает multi-pattern форму RFC 5258, multi-pattern `LSUB` отвергается, а legacy недекодируемый pattern молча игнорируется |
| IMAP `ENABLE` | PARTIAL | Поддержаны `IMAP4rev2` и `UTF8=ACCEPT`; в строгом профиле `UTF8=ONLY` требуется `ENABLE UTF8=ACCEPT`, а `ENABLE IMAP4rev2` игнорируется; неизвестные capabilities игнорируются |
| IMAP `APPEND` | PARTIAL | Международные заголовки подтверждены, но полный RFC 9755 profile gate не закрыт |
| IMAP `FETCH`, `UID FETCH` | PARTIAL | Ограниченный набор section/partial reads; полный RFC 3501 набор не закрыт |
| IMAP `SEARCH`, `UID SEARCH` | PARTIAL | Evaluator реализован, но заявка на полный RFC 9051 key group не сделана; после `ENABLE IMAP4rev2` ответ всегда ESEARCH с `COUNT`, а явный `CHARSET` разрешён |
| IMAP address groups | PARTIAL | `ENVELOPE` и SEARCH address keys реализованы частично |
| IMAP4rev2 profile (RFC 9051) | PARTIAL | Объявляется в стандартном профиле; rev2-дельты проверены, OLDNAME для CREATE/DELETE/RENAME/APPEND не реализован, устаревшие rev1-ответы сохранены для совместимости с обоими клиентами |
| IMAP `UTF8=ONLY` (RFC 9755) | PARTIAL | Строгий процессный профиль через `imap_utf8_only = true`; гейт включается после аутентификации, rev2-поведение отсутствует, сторонний клиент не проверялся |
| IMAP `QUOTA` (RFC 9208) | PARTIAL | `GETQUOTAROOT`, `GETQUOTA` и `STORAGE` в единицах по 1024 октета; `SETQUOTA` разбирается и всегда отвергается; живой сетевой прогон записан в T459 |
| IMAP `METADATA` (RFC 5464) | PARTIAL | `GETMETADATA`/`SETMETADATA` без options, только entry `/private/` и `/shared/`, пределы 255/4096/64; живой сетевой прогон записан в T460, значение литералом отвергается с `BAD invalid command syntax` |
| Sieve `variables` (RFC 5229) | PARTIAL | Рекламируется; byte-exact профиль и runtime-перепроверки покрыты unit-тестами, независимый ManageSieve wire-прогон и сторонний клиент не проверялись |
| Sieve `encoded-character` | PARTIAL | Рекламируется; декодирование hex и Unicode доходит до byte-valued AST и actions, живой ManageSieve-прогон с сырыми октетами и сторонний клиент не проверялись |
| Sieve `body` (RFC 5173) | PARTIAL | Рекламируется; `:raw`, `:content` и `:text` покрыты unit-тестами и Store-тестом, живой ManageSieve wire-прогон и сторонний клиент не проверялись; часть, которую не удалось декодировать, локально остаётся сырыми байтами, а не преобразованной строкой |
| Sieve `reject`, `ereject` (RFC 5429) | PARTIAL | Рекламируется; протокольный SMTP-отказ 550 5.7.1, многострочная причина и failure DSN с причиной при частичном отказе и не-ASCII `reject`; покрыто unit-, Store- и StorageWorker-тестами, живой ManageSieve wire-прогон и сторонний клиент не проверялись; RFC 5429 MDN fallback и negotiation UTF-8 SMTP response не реализованы |
| Sieve `mailboxid` (RFC 9042) | PARTIAL | Рекламируется; серверный RFC 8474 MAILBOXID из учётной записи и стабильного ID папки, `fileinto :mailboxid` с откатом на позиционный ящик и `:create`, `mailboxidexists` и отказ при загрузке от `:mailboxid` вместе с `:specialuse`; покрыто unit-, Store- и CLI-тестами; IMAP OBJECTID и живой ManageSieve wire-прогон не проверялись; реклама IMAP OBJECTID не реализована |
| POP3 аутентификация | PASS с ограничением | Подтверждён успешный пароль; прочие механизмы не подтверждены |
| Linux-only reactor | Ограничение платформы | На Windows собирается и тестируется, но `serve` и иные reactor-команды там не запускаются |

## Запланировано, но не начато

| Расширение / цель | RFC | Что потребуется |
|---|---|---|
| Sieve IMAP events | RFC 6785 | Определённый event context для исполнения Sieve |

Полный инвентарь расширений с указанием следующей необходимой границы - в
[`docs/ru/sieve-extension-audit.md`](sieve-extension-audit.md).

## Осознанные ограничения

Это не дефекты и не задачи, а зафиксированные границы проекта.

- **Не предназначен для публичного интернета.** Считается исследовательской
  реализацией. Настоящие TLS-слушатели, антиабуз-политика, systemd-юниты,
  экспозиция метрик и бэкап/восстановление реализованы и проверены на чистом
  Linux-хосте с локальным CA, но перед публичным exposure всё ещё нужны
  сертификат публичного CA, фаервол хоста и усиление ОС, развёртывание
  мониторинга и алертов, расписание бэкапов, проверка автозапуска перезагрузкой и
  проверка совместимости с дальнейшими реальными почтовыми клиентами (веб-почта
  Roundcube 1.7.7 и Thunderbird 162.0 по IMAP проверены; сторонние мобильные
  клиенты не проверялись).
- **Один владелец Store.** Параллельный второй writer отклоняется: `check`,
  `backup`, `restore`, `sieve-errors` и команды импорта работают офлайн и потому
  не должны идти параллельно с сервером. `user`, `domain` и `alias` меняют реестр
  без открытия Store, но работающий сервер держит его снимок, поэтому тоже
  требуют остановленного сервера.
- **Нет автоматической миграции формата.** Переход на `litterkeep-store-v2` из
  ранних dev-форматов не выполняется.
- **Windows не запускает сервер.** Реактор опирается на Linux `poll(2)`;
  Windows-хост используется для сборки, `fmt`, `clippy` и тестов.
- **Ограничения по размеру.** По умолчанию DATA и ответ IMAP ограничены 25 MiB,
  бюджет immutable-blob в каталоге данных - тоже 25 MiB. Значения по умолчанию
  поднимаются в `server.conf` (`max_message_size` до 1 GiB и не больше
  `blob_quota`, `blob_quota`); превышение отклоняется до создания временного blob.
- **Маршрутизация исходящей почты.** Фиксированный маршрут принимает только явный
  числовой `IP:port`: скрытый blocking DNS из transport worker-а исключён.
  MX-политика разрешает домены получателей через `/etc/resolv.conf`, предпочитает
  MX-записи с откатом на A/AAAA и доставляет открытым SMTP на порт 25; после
  начала SMTP-обмена маршрут не меняется.
- **Один route-профиль для Sieve redirect** - типизированный домен `peer.test`.
  Запрещённый route даёт implicit keep и Sieve diagnostic, а повреждённый job
  получает terminal `5.7.1`, а не бессмысленный retry.

## Как воспроизвести проверку

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release --bin litterkeep-server
cargo run --locked -- help
```

Закреплённый тулчейн - Rust **1.97.0** (`rust-toolchain.toml`), он же в
`Cargo.toml` и в Docker-образе `rust:1.97-bookworm`.

Тот же набор выполняется в CI на каждом пуше: `fmt` и `clippy` - на ubuntu и
windows, тесты - на ubuntu и windows, плюс release-сборка. Бейдж вверху
README показывает текущее состояние.

Черновые black-box проверки лежат в `tests/blackbox/`. Они требуют живого
сервера и Linux-окружения; README описывает порядок запуска. Машинно-читаемая
матрица фактически выполненных проверок - `docs/acceptance.tsv`.

## Где искать подробности

| Документ | О чём |
|---|---|
| [`docs/ru/README.md`](README.md) | Навигация по документации и порядок чтения |
| [`README.md`](../../README.md) | Та же навигация по документации на английском |
| [`docs/ru/architecture.md`](architecture.md) | Процесс, владение ресурсами, долговечность |
| [`docs/ru/runtime-lifecycle.md`](runtime-lifecycle.md) | Задачи, ожидание, пробуждение, отмена |
| [`docs/ru/storage-format.md`](storage-format.md) | Формат файлового хранилища и recovery |
| [`docs/ru/decisions.md`](decisions.md) | Принятые архитектурные решения и их цена |
| [`docs/ru/dependencies.md`](dependencies.md) | Production-зависимости и собственные примитивы |
| [`docs/ru/security.md`](security.md) | Security profile |
| [`docs/ru/client-setup.md`](client-setup.md) | Подключение почтового клиента |
| [`docs/ru/webmail.md`](webmail.md) | Веб-почта Roundcube, совместимость клиентов и границы |
| [`docs/ru/protocol-coverage.md`](protocol-coverage.md) | Подробное покрытие SMTP, IMAP, POP3, Sieve, outbound |
| [`docs/ru/imap-profile.md`](imap-profile.md) | Построчная матрица IMAP со статусами |
| [`docs/ru/sieve-coverage.md`](sieve-coverage.md) | Профиль Sieve и ManageSieve |
| [`docs/ru/sieve-vacation.md`](sieve-vacation.md) | RFC 5230 vacation и оставшиеся RFC-пробелы |
| [`docs/ru/sieve-extension-audit.md`](sieve-extension-audit.md) | Инвентарь расширений Sieve |
| [`docs/ru/unicode-data.md`](unicode-data.md) | Закреплённая версия Unicode data |
| [`docs/ru/code-audit.md`](code-audit.md) | Аудит кода под правила проекта и план разделения на workspace |
| [`docs/ru/acceptance.md`](acceptance.md) | Итоговая приёмка по задачам |
| [`docs/acceptance.tsv`](../acceptance.tsv) | Машинно-читаемая матрица приёмки |
| [`docs/ru/operations.md`](operations.md) | Конфигурация, антиабуз-политика, команды управления, метрики и алерты, ротация TLS, журнал, бэкап и восстановление, реестр, DKIM, hooks, MX, чек-лист развёртывания systemd |
| [`GOAL.md`](../../GOAL.md) | Оглавление журнала разработки; части в [docs/journal/](../../docs/journal/) |
