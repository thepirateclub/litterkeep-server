# Эксплуатация

Повседневная работа с запущенным сервером: конфигурация, антиабуз-политика,
команды управления, метрики и алерты, ротация TLS, структурные логи, бэкап и
восстановление, развёртывание в виде systemd-юнитов. Каждое утверждение ниже
называет проверку, которая его подтвердила. Эксплуатационная приёмка 2026-12-20
выполнялась на чистой podman-машине `Fedora Linux 44` с systemd и локальным
тестовым CA; более ранние сетевые прогоны шли в
`docker.io/library/rust:1.97-bookworm`.

## Файл конфигурации

Большинство параметров процесса берётся из `server.conf` в каталоге данных;
переменная окружения `LITTERKEEP_CONFIG` задаёт другой путь. Отсутствие файла
не ошибка: действуют значения по умолчанию. Формат: одна строка `key = value`,
комментарии с `#`, секций нет. Неизвестный ключ, повторный ключ или строка без
`=` отвергаются целиком, чтобы опечатка не превращалась в молчаливое значение
по умолчанию. Файл ограничен 64 KiB и должен быть UTF-8; значения - одно слово,
пути абсолютные либо относительно каталога данных.

| Ключ | По умолчанию | Назначение |
|---|---:|---|
| `max_message_size` | 25 MiB | Предел SMTP DATA, IMAP literal и APPEND; не больше 1 GiB и не больше `blob_quota` |
| `blob_quota` | 25 MiB | Бюджет неизменяемых blob-ов каталога данных |
| `default_account_quota` | 0 | Квота ящика для учётных записей без явной квоты; 0 - без квоты |
| `dkim_key`, `dkim_selector`, `dkim_domain` | не задано | Подпись DKIM; три ключа задаются только вместе |
| `hook_socket`, `hook_timeout_ms` | не задано, 5000 | Сокет фильтра и таймаут одного обмена в мс, 1..60000; `hook_timeout_ms` требует `hook_socket` |
| `tls_certificate`, `tls_key` | не задано | Материал слушателей и ротации, PEM или DER; оба ключа вместе |
| `log_file` | stderr | Путь к файлу журнала |
| `log_level` | `info` | `error`, `warn`, `info` или `debug` |
| `log_max_size` | 16 MiB | Порог ротации |
| `log_keep` | 5 | Хранимые поколения, 1..100 |
| `max_sessions` | 256 | Одновременные клиентские сессии, 1..65536 |
| `max_sessions_per_ip` | 64 | Одновременные сессии с одного адреса, 1..65536 |
| `connection_rate_limit` | 120 | Попытки подключения с одного адреса за окно, 1..1000000 |
| `connection_rate_window_seconds` | 60 | Окно частоты подключений, 1..86400 |
| `auth_failure_limit` | 10 | Неудачные входы с одного адреса за окно до блокировки, 1..10000 |
| `auth_failure_window_seconds` | 300 | Окно подсчёта неудач, 1..86400 |
| `auth_block_seconds` | 300 | Длительность блокировки аутентификации, 1..604800 |

Размеры принимают необязательный двоичный суффикс `k`, `m` или `g` (регистр не
важен). Нулевое значение для `blob_quota` отвергается, как и несогласованная
пара, где `max_message_size` больше `blob_quota`. Каждое значение
антиабуз-политики проверяется так же: ноль и значения выше предела отвергаются.

## Антиабуз-политика

Реактор применяет допуск соединений и блокировку неудачных входов к каждому
клиентскому адресу на слушателях SMTP, IMAP, POP3 и ManageSieve. Соединения
control socket и отдельный сервис POPPASSD не считаются.

Допуск выполняется до отправки приветствия протокола:

- Таблица адресов хранит не больше 131072 записей. Сначала удаляются
  простаивающие записи; если таблица всё ещё заполнена, новый адрес получает
  отказ с причиной `tracking_limit`.
- Каждый адрес может сделать `connection_rate_limit` попыток подключения в
  фиксированном окне `connection_rate_window_seconds`; дальнейшие попытки
  отклоняются с причиной `connection_rate`. Попытка считается до проверки
  лимитов сессий, поэтому попытка, позже отклонённая по `max_sessions` или
  `max_sessions_per_ip`, всё равно расходует бюджет частоты.
- Одновременно может быть активно не больше `max_sessions` сессий по всем
  слушателям; отказ использует причину `max_sessions`.
- Одновременно с одного адреса может быть активно не больше
  `max_sessions_per_ip` сессий; отказ использует причину
  `max_sessions_per_ip`.

Отклонённое соединение закрывается сразу, без приветствия. Разрешение принятой
сессии освобождается при её завершении.

Неудачные входы с одного адреса считаются внутри `auth_failure_window_seconds`.
Достижение `auth_failure_limit` блокирует аутентификацию с этого адреса на
`auth_block_seconds` и очищает окно неудач. Заблокированный адрес всё ещё может
открывать соединения и выполнять команды без аутентификации, но на каждую
попытку входа отвечается текстом временной недоступности протокола:
`454 4.7.0 authentication temporarily unavailable` для SMTP,
`NO authentication temporarily unavailable` для IMAP,
`-ERR authentication temporarily unavailable` для POP3 и
`NO "authentication temporarily unavailable"` (в кавычках по проводу) для
ManageSieve. Попытки во время блокировки не засчитываются как новые неудачи и
не продлевают блокировку. Успешный вход очищает окно неудач, но не снимает
активную блокировку.

Проверено `tests/blackbox/operations_abuse_acceptance.py` на чистом хосте (36
проверок, 0 отказов) при перезапуске systemd-юнита с тремя конфигурациями:

- `auth_failure_limit = 3`, `auth_block_seconds = 6`: три неудачи SMTP дали
  535 каждая, затем `auth_failures_total` вырос на 3, `auth_blocks_total` на 1,
  а `auth_blocked_ips` стал 1; SMTP AUTH, IMAP LOGIN и POP3 PASS получили отказ
  с текстом временной недоступности; попытки во время блокировки не добавили
  неудач; после истечения AUTH прошёл, `auth_blocked_ips` вернулся к 0, а
  счётчик блокировок остался 1.
- `max_sessions = 4`, `max_sessions_per_ip = 2`: вторая сессия с 127.0.0.1 была
  принята, третья закрыта без приветствия с `max_sessions_per_ip` +1; сессии с
  127.0.0.2 и 127.0.0.3 заполнили общий предел, и следующая закрылась с
  `max_sessions` +1; активный gauge был 4, освобождение позволило замену, а
  общее число принятых выросло на 5.
- `connection_rate_limit = 5`, `connection_rate_window_seconds = 5`: пять сессий
  с 127.0.0.5 были приняты, шестая закрылась с `connection_rate` +1, а после
  окончания окна новое соединение было принято, итого 6 принятых.

Покрытие unit-тестами: `src/abuse_tests.rs` (12 тестов) проверяет значения по
умолчанию, проверки диапазонов, все четыре причины отказа, включая предел
таблицы, истечение блокировки, сброс окна и разбор `server.conf`. Политика по
умолчанию действовала также во время `operations_tls_acceptance.py`.

## Учётные записи, домены и алиасы

Реестр лежит в `<data-dir>/registry/` и меняется офлайн-командами `user`,
`domain` и `alias`. Они не открывают Store и не используют control socket,
поэтому сервер на время команд должен быть остановлен: работающий процесс
держит собственный снимок реестра. Каждая команда печатает строку на запись либо
`... ok ...`.

### Модель реестра

- Домен бывает `owned` (почта для него принимается) или `peer` (цель
  исходящего маршрута). Обслуживаемых доменов нужен хотя бы один. Первый
  `owned` домен становится основным; `--primary` понижает остальные.
- При пустом реестре действует встроенный тестовый профиль: `owned` домены
  `test`, `litterkeep.test` и `xn--bcher-kva.test`, основной `litterkeep.test`,
  и `peer` домен `peer.test`. Первый явно добавленный домен заменяет встроенный
  профиль целиком, и в памяти, и после перезапуска.
- Учётная запись определяется полным адресом, ключ записи - тоже полный адрес.
  `user add` принимает только `owned` домен. Пароль читается из первой строки
  `--password-file` и никогда не попадает в argv или stdout. `--quota` задаёт
  `quota_bytes`; ноль означает квоту по умолчанию из `server.conf`.
- `--must-change` выставляет `must_change_password`: протокольный вход
  отклоняется, пока пароль не сменён через `user passwd` (флаг при этом
  снимается) или через POPPASSD.
- `user delete` удаляет credentials и запись реестра; ящик остаётся на диске.
- `--catch-all <address>` у `domain add` направляет неизвестных локальных
  получателей домена в ящик внутри того же домена.
- Алиас допустим только между `owned` доменами, не может указывать на себя и не
  может совпадать с существующей учётной записью или другим алиасом. Алиас -
  цель разрешения получателя, а не логин. Порядок разрешения: точная включённая
  учётная запись, алиас, catch-all, затем legacy-короткий ключ (любой домен, пока
  в реестре нет учётных записей, иначе только основной домен). Цепочка алиасов
  проходится до 8 переходов.
- `domain remove` отвергает последний `owned` домен, домен с учётными записями и
  домен с алиасами.

Живой прогон 2026-12-20 (`tests/blackbox/registry_cli_acceptance.py`) наблюдал
CLI и запущенный сервер: списки и `check` совпали с записями на диске, учётной
записи с `must_change_password` было отказано во входе через IMAP, письмо на
алиас доставлено в ящик цели, второй писатель Store отвергнут, а `user add`,
выполненный при запущенном сервере, оставался невидимым для запущенного
снимка до перезапуска.

Команды:

```
litterkeep-server user add <address> --data-dir <d> --password-file <path> [--quota <bytes>] [--must-change]
litterkeep-server user list --data-dir <d>
litterkeep-server user delete <address> --data-dir <d>
litterkeep-server user passwd <address> --data-dir <d> --password-file <path>
litterkeep-server user enable|disable <address> --data-dir <d>
litterkeep-server user quota <address> <bytes> --data-dir <d>
litterkeep-server domain add <name> --data-dir <d> [--primary] [--peer] [--catch-all <address>]
litterkeep-server domain list --data-dir <d>
litterkeep-server domain remove <name> --data-dir <d>
litterkeep-server alias add <address> <target> --data-dir <d>
litterkeep-server alias list --data-dir <d>
litterkeep-server alias remove <address> --data-dir <d>
```

Проверено `src/admin_tests.rs` на реальном каталоге данных: замена встроенного
профиля, понижение основного домена, предел квоты (`StorageFull` до публикации),
блокировка входа при must-change, правила алиасов и сохранение после перезапуска.
## Control socket

Реактор владеет Unix-domain control socket. CLI обращается к нему через
`litterkeep-server runtime <command> --data-dir <data-dir>`. Сокет не передаёт
почтовые данные и секреты, только состояние жизненного цикла.

| Команда | Ответ | Примечание |
|---|---|---|
| `stats` | `STATS ...` | Счётчики жизненного цикла |
| `tasks`, `resources` | строка на запись | Значения ресурсов не выводятся |
| `inspect <task-id>`, `cancel <task-id>` | `TASK ...`, `CANCEL accepted` | Идентификатор задачи: `slot:generation` |
| `health` | `HEALTH ok sessions=<n> tls=<plain\|implicit\|starttls>` | Готовность без внутренних значений |
| `metrics` | текст Prometheus | Только те счётчики, которые реактор действительно ведёт |
| `tls-reload` | `TLS reload ok` или `ERROR ...` | Новый материал применяется к новым сессиям |
| `shutdown` | `SHUTDOWN accepted` | Корректная остановка, затем процесс завершается |
| `backup <backup-dir>` | `BACKUP ok files=<n> bytes=<n> ...` | Онлайн-копия, см. ниже |

Ответ control-команды всегда записывается до выхода процесса: при shutdown
реактор досылает ожидающие ответы, поэтому `runtime shutdown` печатает
`SHUTDOWN accepted` и только затем процесс завершается. Пустой ответ CLI
считает ошибкой.

Сам сокет создаётся во временном каталоге процесса как
`$TMPDIR/litterkeep-control-<pid>.sock` с режимом 0600; `<data-dir>/runtime.control`
(режим 0600) хранит путь к нему. Поэтому основной systemd-юнит не задаёт
`PrivateTmp=`: при приватном `/tmp` CLI не может добраться до сокета, и каждая
команда падает с `runtime control connection error`. Вместо этого юнит
использует `ReadWritePaths=/var/lib/litterkeep /tmp`.

Проверено: ранее `health` напечатал `HEALTH ok sessions=0 tls=plain`, `metrics`
напечатал экспозицию Prometheus, `shutdown` напечатал `SHUTDOWN accepted`, а
процесс завершился с кодом 0. На systemd-хосте 2026-12-20 `health` напечатал
`HEALTH ok sessions=0 tls=starttls`, а `tls-reload`, `shutdown`, `backup` и
`metrics` были задействованы через тот же сокет из `ExecReload`, `ExecStop` и
приёмочных скриптов.

## Метрики и алерты

`runtime metrics` возвращает текстовую экспозицию Prometheus через control
socket; сетевого HTTP-эндпоинта нет. Ожидаемый сбор - локальный таймер, который
запускает CLI от root и записывает вывод для textfile collector node exporter
либо эквивалентной локальной пробы. Каждая серия несёт строки `# HELP` и
`# TYPE`; живой прогон проверил эту форму и наличие ожидаемых имён серий,
включая все четыре метки причин отказа.

| Метрика | Тип | Назначение |
|---|---|---|
| `litterkeep_uptime_seconds` | gauge | Секунды с момента начала обслуживания реактором (дробные) |
| `litterkeep_sessions_active` | gauge | Клиентские сессии, которыми сейчас владеет реактор |
| `litterkeep_sessions_limit` | gauge | Заданный `max_sessions` |
| `litterkeep_connections_accepted_total` | counter | Принятые клиентские соединения |
| `litterkeep_connection_rejections_total{reason}` | counter | Отказы по `max_sessions`, `max_sessions_per_ip`, `connection_rate`, `tracking_limit` |
| `litterkeep_auth_failures_total` | counter | Неудачные попытки аутентификации |
| `litterkeep_auth_blocks_total` | counter | Начатые блокировки аутентификации |
| `litterkeep_auth_blocked_ips` | gauge | Адреса под блокировкой на момент снятия метрик |
| `litterkeep_tasks{state}` | gauge | Задачи по `ready`, `waiting`, `cancelling`, `completed`, `failed` |
| `litterkeep_resources{state}` | gauge | Ресурсы по `available`, `leased`, `quarantined`, `closed` |
| `litterkeep_ready_queue_depth` | gauge | Готовые задачи, ожидающие ресурс |
| `litterkeep_wait_registrations` | gauge | Зарегистрированные версионированные ожидания |
| `litterkeep_tracked_events` | gauge | События, сохранённые для поколений пробуждения |

Предлагаемые стартовые пороги, настраиваемые под нагрузку. Сервер их не
проверяет, а развёртывание Alertmanager не входило в записанный прогон:

| Сигнал | Warning | Critical | Назначение |
|---|---|---|---|
| `sessions_active / sessions_limit` | > 0.8 в течение 5m | > 0.95 в течение 1m | Ёмкость сессий исчерпывается |
| `increase(connection_rejections_total{reason="max_sessions"}[5m])` | > 0 | > 100 | Достигнут общий предел; поднять ёмкость или остановить злоупотребление |
| `increase(connection_rejections_total{reason="max_sessions_per_ip"}[5m])` | > 0 | > 100 | Один адрес держит слишком много сессий |
| `increase(connection_rejections_total{reason="connection_rate"}[5m])` | > 0 | > 100 | Поток подключений с одного адреса |
| `increase(connection_rejections_total{reason="tracking_limit"}[5m])` | > 0 | устойчиво | Таблица адресов заполнена; распределённый источник или частая смена простаивающих адресов |
| `increase(auth_failures_total[5m])` | > 20 | > 100 | Подбор пароля или сломанный клиент |
| `increase(auth_blocks_total[5m])` | > 0 | > 5 | Блокировки начинаются |
| `auth_blocked_ips` | > 0 в течение 5m | > 10 | Много адресов заблокировано одновременно |
| проба `runtime health` или состояние юнита | 1 неудачная проба | 3 последовательных отказа | Процесс остановлен или не отвечает |
| `increase(tasks{state="failed"}[15m])` | > 0 | > 10 | Отказы задач реактора |
| `ready_queue_depth` | > 0 в течение 15m | > 100 в течение 5m | Нехватка ресурсов |
| `wait_registrations` | > 0 в течение 15m | неограниченный рост | Застарелые ожидания |

Место на диске, срок действия сертификата TLS и нагрузка хоста не входят в
`metrics` и должны контролироваться отдельно. Живая приёмка проверила форму
экспозиции, ожидаемые имена серий, включая все четыре метки причин отказа,
`sessions_limit` = 64, счётчик принятых соединений, счётчик неудач
аутентификации и отсутствие блокировок после успешного входа
(`tests/blackbox/operations_tls_acceptance.py`), а также живые счётчики
отказов, блокировок и активных сессий в каждой фазе антиабуза; `tracking_limit`
покрыт только unit-тестом и присутствует как серия со значением 0.

## Материал TLS и ротация

`server.conf` принимает `tls_certificate` и `tls_key` только вместе.
Принимаются PEM и DER; цепочка PEM сохраняет все сертификаты по порядку, ключ
выбирается по метке блока. Пути регистрируются для ротации, поэтому горячая
перезагрузка работает при любом режиме запуска.

Ротация без перезапуска:

1. Заменить файлы сертификата и ключа на месте.
2. Выполнить `litterkeep-server runtime tls-reload --data-dir <data-dir>`.
3. Новые сессии используют новый материал, установленные сессии сохраняют свой.

Проверено: слушатель без TLS-материала отвечает
`ERROR tls reload failed: tls material paths are not configured`. На слушателе
STARTTLS отпечаток SHA-256 выдаваемого сертификата изменился с `4b89b839...`
на `88072b2d...` после `tls-reload`, без перезапуска.

Публичный TLS-фронтенд проверен на чистом хосте
`tests/blackbox/operations_tls_acceptance.py` (61 проверка, 0 отказов)
стандартным Python-клиентом `ssl` в строгом режиме (`CERT_REQUIRED` и
`check_hostname`): SMTP 25, IMAP 143, POP3 110 и ManageSieve 4190 отдают leaf из
`/etc/litterkeep/tls/cert.pem`, а неверное имя хоста отвергается клиентом. До
STARTTLS SMTP EHLO скрывает `AUTH` и рекламирует `STARTTLS`; после STARTTLS
рекламирует `AUTH PLAIN`. Входящая почта принимается без AUTH по TLS и открытым
текстом, аутентифицированная отправка принимает собственный адрес и отвергает
подменённого отправителя кодом 550, неверный пароль отвечает 535, верный 235.
POP3 STLS, ManageSieve STARTTLS с SASL PLAIN, IMAP STARTTLS и прочитанные через
IMAP тела доставленных писем прошли в том же прогоне. Хост офлайн, поэтому
использовался локальный CA, созданный `tests/blackbox/operations_pki.py`, вместо
публичного CA; сторонний почтовый клиент не участвовал.

Ротация под нагрузкой проверена на том же хосте
`tests/blackbox/operations_lifecycle_acceptance.py`: при четырёх параллельных
потоках TLS-проб и установленной SMTP TLS-сессии на leaf1 был установлен leaf2
и `runtime tls-reload` ответил `TLS reload ok`. Новые handshake наблюдали leaf2,
установленная сессия ответила на NOOP 250 и сохранила отпечаток leaf1; 117
handshake завершились с 0 ошибок, а журнал записал
`material reloaded for new sessions`. Затем leaf1 был восстановлен вторым
reload.

## Структурный журнал

Один JSON-объект на строку, пишет сам процесс.

| Ключ | Значение |
|---|---|
| `log_file` | Путь к файлу журнала: абсолютный либо относительно каталога данных. Без него события идут в stderr |
| `log_level` | `error`, `warn`, `info` (по умолчанию) или `debug` |
| `log_max_size` | Порог ротации, размер в октетах с необязательным суффиксом `k`, `m`, `g` |
| `log_keep` | Число хранимых поколений, от 1 до 100, по умолчанию 5 |

Формат строки:

```json
{"ts":"2026-12-19T22:21:34Z","level":"info","component":"reactor","message":"listeners bound","smtp":"127.0.0.1:2527","imap":"none","pop3":"none","managesieve":"none"}
```

Ротация переименовывает текущий файл в `<имя>.1` и сдвигает старые поколения
до `log_keep`; самое старое поколение удаляется. Ошибка записи журнала никогда
не останавливает почтовое обслуживание: ошибка гасится.

Проверено: `log_file = logs/server.log` дал события `listeners bound`,
`snapshot requested`, `snapshot completed`, `snapshot failed`,
`shutdown requested` и `shutdown completed`.

## Бэкап

Два способа снять одну и ту же согласованную копию каталога данных:

| Команда | Когда |
|---|---|
| `litterkeep-server backup --data-dir <data-dir> --output <backup-dir>` | Сервер остановлен либо допустимо взять исключительный writer lock |
| `litterkeep-server runtime backup <backup-dir> --data-dir <data-dir>` | Сервер работает; копию снимает единственный владелец Store |

Обе формы пропускают `writer.lock` и `runtime.control`, отвергают назначение
внутри источника и уже существующее назначение, копируют без следования по
символическим ссылкам, синхронизируют каждый файл и каталог и выполняют
`check` на копии до ответа. Файл блокировки, который `check` создаёт в копии,
после проверки удаляется, поэтому бэкап не содержит ни lock-файла, ни
control-файла. Онлайн-форма не блокирует реактор: сессии продолжают
обслуживаться, пока владелец копирует; одновременно выполняется только один
бэкап.

Проверено на чистом хосте 2026-12-20
`tests/blackbox/operations_backup_acceptance.py` (46 проверок, 0 отказов): у
alice было 3 более ранних письма и 250 добавленных писем по 12532 байта, у bob
50 добавленных писем по 6384 байта, что дало 303 связи сообщений и 3517256 байт
в каталоге данных. Пока сервис продолжал обслуживать, `runtime backup` ответил
`BACKUP ok files=324 bytes=3517319 referenced_blobs=303 orphan_blobs=0` за
0.01 с, в копии не было `runtime.control` и `writer.lock`, а повторный бэкап в
то же назначение ответил
`ERROR backup failed: backup destination already exists`. После снимка alice
получила новое письмо (253 -> 254 письма). Юнит остановили, старый каталог
переименовали в сторону, `restore` напечатал
`RESTORE ok mailboxes=2 message_links=303 referenced_blobs=303 orphan_blobs=0 pending_deliveries=0`,
`check` напечатал
`CHECK ok mailboxes=2 message_links=303 referenced_blobs=303 orphan_blobs=0 pending_deliveries=0`,
а после `chown -R litterkeep:litterkeep` юнит запустился. По IMAP в
восстановленных ящиках было 253 и 50 писем с UIDVALIDITY 1, совпадающие SHA-256
и длина для контрольных UID 0, 123, 249 у alice и 0, 49 у bob, а письма после
снимка не было.

## Восстановление

Восстановление выполняется явной командой и никогда не перезаписывает данные
молча:

1. Остановить сервер.
2. `litterkeep-server restore --backup <backup-dir> --data-dir <data-dir>`.
   Назначение должно отсутствовать либо быть пустым; непустое назначение
   отвергается с `restore destination is not empty`.
3. Команда копирует бэкап и выполняет `check` на результате, печатая
   `RESTORE ok mailboxes=<n> message_links=<n> ...`.
4. Если команда выполнялась от root, передать восстановленное дерево служебной
   учётной записи: `chown -R litterkeep:litterkeep <data-dir>`. Если `check`
   запускается отдельно от root перед стартом, выполнить chown ещё раз после
   него: `check` создаёт `<data-dir>/writer.lock` от имени вызывающего
   пользователя, и lock, принадлежащий root, не даёт юниту `litterkeep` открыть
   Store.
5. Запустить сервер на восстановленном каталоге данных.

Проверено: живая онлайн-копия из 303 связей сообщений прошла `check` с
`mailboxes=2 message_links=303 referenced_blobs=303 orphan_blobs=0 pending_deliveries=0`,
а профильный тест `restore_rebuilds_a_working_store_from_a_backup` подтверждает,
что UID и точные байты сообщения переживают полное восстановление и что ни
копия, ни восстановленный каталог не сохраняют проверочный lock.

## Импорт Maildir и миграция с mailcow

Обе команды импорта выполняются при остановленном сервере: они открывают
Store как единственного writer-а, поэтому работающий слушатель отвергается
writer lock-ом. Sieve при импорте не исполняется: каждое письмо попадает в ту
папку, из которой пришло.

### Maildir

```
litterkeep-server import-maildir --maildir <path> --account <address> --data-dir <data-dir> [--journal <id>] [--dry-run]
```

| Источник | Результат |
|---|---|
| `cur`, `new` корня | `INBOX` |
| каталог `.Name.Sub` с `cur` или `new` | папка `Name/Sub`, создаётся вместе с родителями |
| `tmp` | игнорируется |
| info-часть `:2,DSRFT` | `\Draft`, `\Seen`, `\Answered`, `\Flagged`, `\Deleted` |
| любая другая буква info | считается в `unknown_flags` и не применяется |
| время модификации файла | `INTERNALDATE` |
| письмо больше `max_message_size` | считается в `oversize` и не импортируется |
| файл с началом `CRYPTED` (mail_crypt) | считается в `encrypted` и не импортируется |
| файл с началом `Dovecot-LZ4\r` (zlib_save=lz4) | считается в `compressed` и не импортируется |

Существующие папки сопоставляются без учёта регистра, а `Archives` и `Spam`
отображаются на стандартные `Archive` и `Junk`; отображение считается в
`renamed`. Каждое опубликованное письмо фиксируется в
`<data-dir>/imports/<id>.journal` вместе с относительным путём, размером и
временем модификации, поэтому прерванный запуск продолжает работу, а не
дублирует почту. `--dry-run` читает только источник: ни Store, ни Admin, в
каталог данных ничего не пишется. Dovecot записывает письма в Maildir с
переводами строк LF; импортёр заменяет каждый одиночный LF на CRLF перед
публикацией, поэтому заголовки сохраняются в каноническом виде. Преобразование
проходит по всем октетам письма, включая тело с двоичной content transfer
encoding, поэтому такие двоичные данные не сохраняются побайтово.

### mailcow

```
litterkeep-server import-mailcow --vmail <path> --data-dir <data-dir> [--aliases <tsv>] [--passwords-out <path>] [--quota <bytes>] [--dry-run]
```

Команда ожидает `<vmail>/<domain>/<local>/Maildir` и, при наличии,
`<vmail>/<domain>/<local>/sieve`. Активный скрипт Pigeonhole задаёт
символическая ссылка `<vmail>/sieve/<address>.sieve` на каталог скриптов этой
учётной записи; обычный файл на месте ссылки ничего не активирует. Базу
данных mailcow она не читает: алиасы берутся из TSV-выгрузки таблицы `alias`
(`address<TAB>goto`, несколько целей через запятую), квоты берутся из
`--quota`.

1. Домены, которых нет в реестре, добавляются как обслуживаемые.
2. Отсутствующие учётные записи создаются со сгенерированным временным
   паролем и `must_change_password`. Пароли пишутся только в
   `--passwords-out`, новый файл, который никогда не перезаписывается, и
   никогда не попадают в argv или stdout. Если создаётся хотя бы одна учётная
   запись, `--passwords-out` обязателен: команда отказывает до любых
   изменений, поэтому не остаётся учётной записи с паролем, которого никто
   не знает.
3. Алиасы с внешней или дублирующей целью пропускаются и отражаются в
   отчёте; миграцию они не обрывают.
4. Почта импортируется по учётным записям, у каждой свой журнал.
5. Sieve-скрипты проверяются тем же парсером, что и `PUTSCRIPT`; не
   разобранный скрипт считается в `sieve_rejected`. Активируется скрипт,
   названный активной ссылкой, если он импортирован; символическая ссылка
   внутри каталога скриптов активирует скрипт с именем из файла своей цели.
   Скрипты должны использовать CRLF.

Стандартная установка mailcow хранит файлы писем зашифрованными (`mail_crypt`,
файл начинается с `CRYPTED`) и сжатыми (`zlib_save = lz4`, файл начинается с
`Dovecot-LZ4\r`). Импортёр их не расшифровывает и не распаковывает: такие
файлы считаются в `encrypted` и `compressed` и пропускаются. Перед импортом
выгрузите читаемый Maildir средствами dovecot и укажите в `--vmail` корень
выгрузки:

```
doveadm -o plugin/mail_crypt_save_version=0 -o plugin/zlib_save= backup -u <address> maildir:<export>/<domain>/<local>
```

Оба параметра обязательны: без `plugin/mail_crypt_save_version=0` файлы
выгрузки остаются зашифрованными, без `plugin/zlib_save=` остаются сжатыми
LZ4. Скопируйте `<vmail>/<domain>/<local>/sieve` и ссылку
`<vmail>/sieve/<address>.sieve` в корень выгрузки с той же раскладкой.

Не переносится: хэши паролей, индексы dovecot, состояние SQL mailcow и
персональные квоты, кроме `--quota`.

Проверено библиотечными профильными тестами на Linux и Windows: отображение
папок, проекция флагов и `INTERNALDATE` из времени модификации файла, пропуск
`oversize` по явному пределу запуска, возобновление без дубликатов, dry-run
без записи, импорт Sieve с подсчётом отказов и активацией активного скрипта,
распознавание хранения mail_crypt и LZ4, нормализация LF в CRLF, разбор
раскладки mailcow и выгрузки алиасов. Живой прогон 2026-12-20 с dovecot
2.3.21.1-6 из mailcow в podman (`tests/blackbox/mailcow_import_acceptance.py`):
dry-run по стандартному шифрованному хранилищу насчитал 2 файла `encrypted`
и 0 писем; после расшифрованной выгрузки dovecot импорт создал 1 учётную
запись и 2 алиаса, пропустил 1 алиас с целью, которой нет среди локальных
учётных записей, импортировал 2 письма в INBOX и Junk и активировал
Sieve-скрипт `mailcow`; после `user passwd` письма прочитаны через IMAP
STARTTLS, а скрипт показан активным через ManageSieve (фаза verify, 8
проверок). Не проверялось: импорт сырого шифрованного хранилища без выгрузки
dovecot, преобразование индексов dovecot, побайтовое сохранение двоичных
данных, состояние SQL mailcow, хэши паролей, персональные квоты кроме
`--quota` и другие версии mailcow.

## POPPASSD

Отдельный сервис меняет пароль по POP3-подобному диалогу. Он не открывает
Store и не берёт writer lock, поэтому может работать рядом с почтовым
сервером отдельным юнитом (`deploy/litterkeep-server-poppassd.service`).

```
litterkeep-server serve-poppassd-tls [address] [data-dir] <certificate.der> <key.der>
```

Адрес по умолчанию `127.0.0.1:1996`. Есть только implicit TLS: ни
plaintext-режима, ни STARTTLS, приветствие отправляется после handshake.

| Шаг | Команда | Ответ |
|---|---|---|
| 1 | `USER <login>` | `+OK send PASS` |
| 2 | `PASS <старый пароль>` | `+OK send NEWPASS` |
| 3 | `NEWPASS <новый пароль>` | `+OK password changed`, затем сессия закрывается |
| любой | `QUIT` | `+OK bye` |

Второй `PASS` после успешного входа принимается как новый пароль, поэтому
исторический вариант протокола тоже работает.

Правила:

- Сменить пароль может только учётная запись, которая есть в реестре и
  включена. Учётная запись с `must_change_password` проверку проходит, и флаг
  снимается при успехе.
- Неудачная проверка отвечает `-ERR authentication failed`, не раскрывая,
  существует ли учётная запись. После трёх отказов сессия закрывается.
- Новый пароль от 8 до 256 октетов. Строка ограничена 512 октетами; NUL и
  не-UTF-8 строки отвергаются.
- Таймаут handshake 30 секунд, таймаут сессии 60 секунд, одновременно
  обслуживается не больше 16 соединений.

Проверено unit-тестами: весь диалог, лимит отказов, границы и ротация через
слой Admin на реальном каталоге данных. Живой прогон по сети с независимым
Python TLS-клиентом (`tests/blackbox/poppassd_password_change.py`, 19 проверок,
матрица T450) покрыл полную смену `USER`/`PASS`/`NEWPASS` и правила отказа.
Systemd-юнит был задействован на чистом хосте
`operations_lifecycle_acceptance.py`: юнит включён и активен, отдаёт свой
implicit TLS сертификат, отвечает `+OK poppassd ready`, `+OK send PASS` и
`+OK send NEWPASS`, перезапускается после `SIGKILL` с новым PID и тем же
сертификатом, останавливается чисто и оставляет IMAP работающим. Не
проверялось: сторонний клиент POPPASSD.

## Входящий MX и MX-маршрутизация

Для приёма почты от других MTA есть два слушателя:

```
litterkeep-server serve-mx [smtp-address] [data-dir]
litterkeep-server serve-mx-starttls [smtp-address] [data-dir] <certificate.der> <key.der>
```

`serve-mx` работает открытым текстом, по умолчанию на `0.0.0.0:25`, каталог
данных по умолчанию `runtime`. MX-слушатель не рекламирует `AUTH`, отвечает на
`AUTH PLAIN` строкой `502 5.5.1 authentication is not offered on this listener`,
принимает `MAIL` без аутентификации, принимает только локальных получателей
(неизвестный получатель получает `550 5.1.1 unknown local recipient`) и не делает
релей.

У исходящей доставки две политики маршрута:

- фиксированный маршрут (`serve-all-mail-outbound-starttls`,
  `serve-all-mail-outbound-tls-starttls`, `queue-drain <data-dir> <peer-address>`):
  один явный числовой `IP:port`;
- MX-маршрутизация (`serve-all-mail-outbound-mx-starttls`,
  `queue-drain <data-dir> --mx [limit]`): домен получателя разрешается через
  системный resolver.

Режим одного процесса со входящим MX-слушателем и исходящим MX-планировщиком:

```
litterkeep-server serve-all-mail-outbound-mx-starttls [smtp] [imap] [pop3] [sieve] [data-dir] <certificate.der> <key.der>
```

Значения по умолчанию: SMTP `127.0.0.1:1587`, IMAP `1143`, POP3 `1110`, Sieve
`4190`, каталог данных `runtime`; это стандартные STARTTLS-слушатели.

Правила MX-resolver-а (`src/dns.rs`, `src/outbound_route.rs`):

- Resolver читает `/etc/resolv.conf`: строки `nameserver` с необязательным портом,
  `options timeout:N` (1..30) и `options attempts:N` (1..5); таймаут по умолчанию
  5 секунд, попыток 2, буфер UDP 4096 байт.
- Запросы идут по UDP с переходом на TCP при truncation; цепочка CNAME проходится
  до 5 переходов; MX-записи сортируются по preference; null MX означает
  «маршрутов нет»; если MX-записей у домена нет, берутся его A/AAAA-адреса; порт
  MX всегда 25.
- MX-маршруты используют открытый SMTP (`Route::Plain`). Следующий MX пробуется
  только если соединение не удалось установить (отказ, адрес недоступен, не
  найден, нет прав); после начала SMTP-обмена маршрут не меняется.
- Пулы соединений ведутся по маршрутам, максимум 8; самый старый пул вытесняется.

MX-путь покрыт unit-тестами (`src/dns/tests.rs`, `src/outbound_route.rs`, тесты
`src/reactor` для MX-слушателя).

Живой прогон 2026-12-20 провёл `serve-mx` независимым клиентом
(`tests/blackbox/mx_inbound_acceptance.py`): EHLO без `AUTH` и без `STARTTLS`,
`AUTH PLAIN` отвергнут кодом `502`, локальный получатель принят, неизвестный
локальный получатель и внешний домен отвергнуты кодом `550`, `DATA` принят
кодом `250`, а доставленное письмо прочитано через IMAP STARTTLS после
перезапуска процесса.

Второй живой прогон 2026-12-20 выполнил дренаж durable job командой
`queue-drain <data-dir> --mx` на локальный подставной resolver
(`tests/blackbox/mx_stub_dns.py`, `nameserver 127.0.0.1:5353` в
`/etc/resolv.conf`) и локальный подставной MX (`tests/blackbox/smtp_sink.py` на
`127.0.0.2:25`): резолвер спросил MX домена получателя, затем A и AAAA первого
обмена по приоритету, перешёл ко второму обмену после отказа соединения, а
приёмник сохранил ровно одно письмо. Доставка в публичный интернет и на
реальный удалённый MX не проверялась.

## DKIM

Когда в `server.conf` заданы `dkim_key`, `dkim_selector` и `dkim_domain`, каждое
исходящее сообщение подписывается до попытки доставки: RSA-2048 PKCS#1 v1.5
с SHA-256 и канонизацией relaxed/relaxed по заголовкам `from`, `to`, `subject`,
`date`, `message-id`, `mime-version` и `content-type`; заголовок `DKIM-Signature`
добавляется в начало сообщения. Ключ - PEM RSA private key, PKCS#1
(`RSA PRIVATE KEY`) или PKCS#8 (`PRIVATE KEY`); путь абсолютный либо относительно
каталога данных.

Две офлайн-команды работают с тем же ключом:

```
litterkeep-server dkim-record <key.pem> <selector> <domain>
litterkeep-server dkim-sign <key.pem> <selector> <domain> <message-file> <output-file>
```

`dkim-record` печатает `<selector>._domainkey.<domain> TXT "v=DKIM1; k=rsa; p=<base64 public key>"`.
`dkim-sign` записывает подписанное сообщение в `<output-file>` и печатает
`DKIM sign ok selector=<selector> domain=<domain>`.

Проверено unit-тестами `src/dkim/tests.rs`: загрузка ключа, DNS-запись,
канонизация заголовков и подпись. Живой прогон 2026-12-20 доставил письмо
через активный Sieve `redirect` на
локальный приёмник SMTP (`tests/blackbox/smtp_sink.py`) и проверил полученную
подпись независимым верификатором (`tests/blackbox/dkim_verify.py`, RFC 6376
relaxed/relaxed и публичный ключ из `dkim-record`): подпись верна, а изменённое
тело ломает `bh`. Ротация ключа и проверка на реальном принимающем MTA не
выполнялись.

## Hooks

Контент-фильтр - внешний процесс, слушающий Unix-domain socket. `hook_socket`
включает обращение к нему; `hook_timeout_ms` ограничивает один обмен (по
умолчанию 5000, диапазон 1..60000). Сервер открывает новое соединение на каждое
обращение, читает кадр приветствия и выполняет один обмен запрос/ответ.

Протокол по проводу, версия 1:

- Заголовок кадра, 20 октетов: magic `LKH1`, вид (1 запрос, 2 ответ, 3
  приветствие), три нулевых октета (флаги), длина payload как u32 big-endian и
  контрольная сумма FNV-1a 64 бита по payload как u64 big-endian.
- Payload: строки `key: value` с CRLF, пустая строка, затем тело. Значение поля
  ограничено 512 символами, дубли полей отвергаются.
- Поля приветствия: `version: 1`. Поля запроса: `version`, `point`, `peer`,
  `helo`, `inbound`, `tls`, `authenticated`, `size`, а при наличии `mail_from` и
  `rcpt_to`. Тело передаётся для `data_end` и `outbound`; точки конверта несут
  пустое тело.
- Поля ответа: `verdict` (`accept`, `quarantine`, `reject`, `tempfail`),
  необязательный `code` (по умолчанию 550 для `reject`, 451 для `tempfail`) и
  необязательный `reason`, приводимый к printable ASCII длиной не больше 200
  символов.

| Точка | Когда | Действие |
|---|---|---|
| `connect` | приём сессии | `reject` и `tempfail` завершают приём SMTP-ответом |
| `mail_from` | после `MAIL FROM` | `reject` и `tempfail` отвечают на SMTP-команду |
| `rcpt_to` | после `RCPT TO` | `reject` и `tempfail` отвечают на SMTP-команду |
| `data_end` | после терминатора DATA, до публикации | `quarantine` кладёт письмо в `Junk` без Sieve и без DSN успеха |
| `outbound` | до попытки исходящей доставки | `accept` и `quarantine` пропускают, `reject` окончательный отказ, `tempfail` отложить |

`quarantine` действует только в `data_end`; в остальных точках он нормализуется в
`accept`. Недоступный сокет, битый кадр или таймаут дают отказ в закрытую сторону:
`451 4.7.1 filter unavailable`. После 5 подряд отказов фильтра цепь размыкается на
60 секунд, и обращения получают unavailable без попытки соединения. На Windows
Unix-domain socket недоступен, поэтому любое обращение возвращает unavailable.

Проверено unit-тестами `src/hooks/tests.rs` (кодек кадра, разбор полей,
нормализация вердикта, карантин только в `data_end`, размыкание цепи) и тестами
реактора на строки SMTP-ответов. Живой прогон 2026-12-20 провёл работающий сервер
с внешним процессом фильтра (`tests/blackbox/hook_filter.py`) и независимым
клиентом (`tests/blackbox/hook_live_acceptance.py`): 15 проверок пройдены,
проверены `reject` и `tempfail` в `rcpt_to` и `data_end`, карантин в `Junk` на
`data_end`, нормализация карантина в `accept` на `rcpt_to`, ответ
`451 4.7.1 filter unavailable` для сломанного фильтра и ровно 5 обращений к
фильтру до размыкания цепи. Неисполнение Sieve при карантине и точка `outbound`
не проверялись.
## systemd

`deploy/litterkeep-server.service` использует `Type=notify`; процесс сообщает о
готовности и остановке через `NOTIFY_SOCKET`. `ExecReload` вызывает
`runtime tls-reload`, `ExecStop` вызывает `runtime shutdown`, поэтому ротация
и остановка идут через тот же control socket, что и ручные операции. Обработка
сигналов ОС не используется: она потребовала бы `unsafe` или новой зависимости,
а оба запрещены в этом проекте.

Свойства юнита, важные в эксплуатации:

- `User=litterkeep`, `Group=litterkeep`, `StateDirectory=litterkeep`.
- `ExecStart` занимает порты 25, 143, 110 и 4190, все ниже 1024. Юнит даёт
  только `CAP_NET_BIND_SERVICE` через `AmbientCapabilities=` и
  `CapabilityBoundingSet=`; других capability не остаётся.
- `NoNewPrivileges=true`, `ProtectSystem=strict`, `ProtectHome=true` и
  `ReadWritePaths=/var/lib/litterkeep /tmp`. `PrivateTmp=true` намеренно
  отсутствует, потому что путь control socket в `runtime.control` указывает в
  `/tmp` (см. "Control socket").
- `Restart=on-failure`, `RestartSec=5` и `LimitNOFILE=65536`.
- `deploy/litterkeep-server-poppassd.service` имеет `Type=simple`, работает от
  той же учётной записи и не имеет control socket, поэтому сохраняет
  `PrivateTmp=true`; порт 1996 выше 1024 и capability не требует.

Проверено на чистом хосте 2026-12-20
`tests/blackbox/operations_lifecycle_acceptance.py` (42 проверки, 0 отказов):
оба юнита показали `is-enabled` = `enabled`; `systemctl start` довёл до
`active` и `runtime health` ответил; `systemctl reload` завершился с 0 и
записал в журнал `material reloaded for new sessions`; после `SIGKILL`
основного PID появился новый PID в состоянии `active` (51923 -> 51974 в том
прогоне); `runtime shutdown` с открытой SMTP-транзакцией, TLS SMTP-соединением,
сессией IMAP и сессией ManageSieve вернул `SHUTDOWN accepted`, юнит стал
`inactive` с `Result=success`, журнал записал `shutdown requested` и
`shutdown completed`, все четыре пира увидели закрытый сокет, а
`systemctl start` вернул юнит в работу; юнит POPPASSD обслужил свой implicit TLS-диалог,
пережил `SIGKILL` с новым PID (52017 -> 52064) и остановился чисто, не
затронув IMAP.

Не проверялось: фактическая перезагрузка хоста. Общая podman-машина запускает
чужой контейнер, поэтому перезагрузку избегали; автозапуск подтверждён
`systemctl enable` и `is-enabled`, а также стандартным симлинком `wants` в
`multi-user.target`, но не наблюдением загрузки. Bare-metal хост был недоступен;
чистая среда - podman-машина `Fedora Linux 44`.

### Чек-лист развёртывания

Это порядок, выполненный на чистой podman-машине перед четырьмя приёмочными
прогонами. Выполнять от root на Linux с systemd, а в production использовать
сертификат, выданный CA.

1. Установить бинарник, служебную учётную запись и каталоги.

```sh
install -m 0755 target/release/litterkeep-server /usr/local/bin/litterkeep-server
useradd --system --home-dir /var/lib/litterkeep --shell /sbin/nologin --user-group litterkeep
install -d -m 0755 /etc/litterkeep /etc/litterkeep/tls
install -d -m 0750 -o litterkeep -g litterkeep /var/lib/litterkeep
```

2. Установить CA, цепочку сертификата и ключ. Сертификат должен покрывать в
   SAN все DNS-имена и IP, с которых подключаются клиенты; службе нужен доступ
   на чтение ключа, а клиентам - выпустивший CA.

```sh
install -m 0644 -o root -g root ca.pem /etc/litterkeep/tls/ca.pem
install -m 0644 -o root -g litterkeep cert.pem /etc/litterkeep/tls/cert.pem
install -m 0640 -o root -g litterkeep key.pem /etc/litterkeep/tls/key.pem
```

Только для офлайн-приёмки локальный CA и два leaf-сертификата созданы командой
`python3 tests/blackbox/operations_pki.py --out /etc/litterkeep/tls/pki --name mail.litterkeep.test`,
каталогу PKI выставлен режим 0700, leaf 1 установлен как `cert.pem` и
`key.pem`, а `mail.litterkeep.test` разрешался в 127.0.0.1 через `/etc/hosts` на
время прогона.

3. Создать учётные записи из файлов паролей вне репозитория. Файл содержит одну
   строку пароля; он никогда не передаётся в argv и не печатается. Для
   приёмочных скриптов создать `alice@litterkeep.test`, `bob@litterkeep.test` и
   `changer@litterkeep.test`.

```sh
umask 077
mkdir -p /root/litterkeep-secrets
python3 -c "import secrets; print(secrets.token_hex(16))" > /root/litterkeep-secrets/alice.pw
litterkeep-server user add alice@litterkeep.test --data-dir /var/lib/litterkeep --password-file /root/litterkeep-secrets/alice.pw
```

Используйте от 8 до 40 символов, если используется POP3: RFC 1939 ограничивает
аргументы `USER` и `PASS` 40 символами, а более длинный `PASS` трактуется как
неверная команда с `-ERR invalid command for state`.

4. Записать `server.conf` и отдать каталог данных служебной учётной записи.
   Явные значения ниже - те, что использовались приёмочным прогоном; без файла
   действуют значения по умолчанию из таблицы конфигурации, а
   `operations_tls_acceptance.py` ожидает `litterkeep_sessions_limit` = 64.

```sh
cat > /var/lib/litterkeep/server.conf <<'EOF'
log_file = logs/server.log
log_level = info
max_sessions = 64
max_sessions_per_ip = 16
connection_rate_limit = 1000
connection_rate_window_seconds = 60
auth_failure_limit = 10
auth_failure_window_seconds = 300
auth_block_seconds = 10
EOF
chown -R litterkeep:litterkeep /var/lib/litterkeep
chmod 0640 /var/lib/litterkeep/server.conf
```

5. Установить и включить юниты, запустить основной сервис и проверить
   готовность.

```sh
install -m 0644 deploy/litterkeep-server.service deploy/litterkeep-server-poppassd.service /etc/systemd/system/
systemctl daemon-reload
systemctl enable litterkeep-server litterkeep-server-poppassd
systemctl start litterkeep-server
systemctl is-active litterkeep-server
litterkeep-server runtime health --data-dir /var/lib/litterkeep
```

Ожидается `active` и `HEALTH ok sessions=0 tls=starttls`. Открыть в фаерволе
только нужные порты (25, 143, 110, 4190), а 1996 ограничить доверенными сетями
или loopback; поставляемый юнит слушает `0.0.0.0` на всех слушателях.

6. Проверить перезагрузку, метрики и обслуживающую остановку.

```sh
systemctl reload litterkeep-server
systemctl show -p Result --value litterkeep-server
litterkeep-server runtime metrics --data-dir /var/lib/litterkeep
litterkeep-server runtime shutdown --data-dir /var/lib/litterkeep
systemctl start litterkeep-server
```

`reload` завершается с 0 и пишет в журнал `material reloaded for new sessions`;
`metrics` печатает экспозицию Prometheus; `shutdown` отвечает
`SHUTDOWN accepted`, а юнит переходит в `inactive` с `Result=success`;
`systemctl start` возвращает его в работу. Падение можно смоделировать через
`kill -9 $(systemctl show -p MainPID --value litterkeep-server)`; systemd
перезапустит юнит через `RestartSec=5` с новым PID.

7. Приёмочные скрипты из записанного прогона (им нужны учётные записи и
   конфигурация выше):

```sh
python3 tests/blackbox/operations_tls_acceptance.py --alice-password-file /root/litterkeep-secrets/alice.pw
python3 tests/blackbox/operations_abuse_acceptance.py --alice-password-file /root/litterkeep-secrets/alice.pw
python3 tests/blackbox/operations_lifecycle_acceptance.py --changer-password-file /root/litterkeep-secrets/changer.pw --alice-password-file /root/litterkeep-secrets/alice.pw
python3 tests/blackbox/operations_backup_acceptance.py --alice-password-file /root/litterkeep-secrets/alice.pw --bob-password-file /root/litterkeep-secrets/bob.pw
```

Они прошли 61, 36, 42 и 46 проверок с 0 отказов. Скрипт антиабуза и остальные
скрипты перезаписывают `server.conf` и перезапускают юнит во время работы; после
их запуска верните нужный `server.conf` и перезапустите юнит. Проверка бэкапа
дописывает 300 писем в ящики alice и bob, останавливает юнит, переименовывает
каталог данных в сторону, восстанавливает его и удаляет свои временные каталоги;
запускайте её только на приёмочном хосте.
