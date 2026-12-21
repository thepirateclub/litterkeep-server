# Веб-почта и совместимость клиентов

> **О документе.** Roundcube как отдельный compose-сервис, Thunderbird 162.0 по IMAP в изолированном профиле, живые прогоны и границы совместимости клиентов.
>
> Навигация по документации - [docs/ru/README.md](README.md), сводная готовность - [STATUS.md](./STATUS.md).

## Где работает веб-почта

Веб-почта не входит в процесс сервера. Сервер остаётся нативным systemd-сервисом
на Linux-хосте (`deploy/litterkeep-server.service`), а Roundcube запускается
отдельным сервисом-контейнером из `deploy/roundcube/compose.yaml`. Сервис
использует образ `roundcube/roundcubemail:1.7.7-apache`, хранит базу SQLite в
именованном томе `roundcube-db` и имеет политику `restart: unless-stopped`
(подтверждено в `podman inspect`). Фактическая перезагрузка хоста не проверялась.

| Файл | Назначение |
|---|---|
| `deploy/roundcube/compose.yaml` | Сервис Roundcube: образ, окружение, тома, порт на loopback |
| `deploy/roundcube/compose.same-host.yaml` | Добавляет `MAIL_HOST:host-gateway` в `extra_hosts`, когда сервер работает на том же хосте |
| `deploy/roundcube/roundcube.inc.php` | Проверка TLS, адрес ManageSieve, имена папок UTF-8 и `force_7bit` |
| `deploy/roundcube/.env.example` | Шаблон для `MAIL_HOST`, `ROUNDCUBEMAIL_DES_KEY` и необязательных путей |

## Собственная веб-почта

Собственная веб-почта `litterkeep-webmail` - пакет workspace `webmail/`: JSON
API и SPA из `webmail-ui/`, работающие с IMAP 143, SMTP submission 25 и
ManageSieve 4190 по STARTTLS и не открывающие Store. Образ из
`deploy/webmail/Dockerfile` собирает `webmail-ui` командой
`npm ci && npm run build` (стадия `node`), собирает `litterkeep-webmail` в
release (`rust:1.97-bookworm`) и хранит `/usr/local/bin/litterkeep-webmail` и
`/srv/webmail` в `debian:bookworm-slim`. `deploy/webmail/compose.yaml` собирает
сервис `webmail` из корня репозитория, публикует
`${WEBMAIL_HOST_BIND:-127.0.0.1}:${WEBMAIL_HOST_PORT:-8080}:8080`, ставит
`restart: unless-stopped` и монтирует CA только на чтение в
`/run/litterkeep/ca.pem`; `.env.example` перечисляет переменные `WEBMAIL_*`.
Файл также содержит три переменные стороны хоста: `WEBMAIL_HOST_BIND`,
`WEBMAIL_HOST_PORT` и `WEBMAIL_HOST_CA_PATH`.

В `deploy/webmail` скопировать `.env.example` в `.env`, положить CA-набор в
`./ca.pem` (адреса `WEBMAIL_IMAP_ADDR`, `WEBMAIL_SMTP_ADDR`, `WEBMAIL_SIEVE_ADDR`
указывают на доступный из контейнера хост, `WEBMAIL_SERVER_NAME` остаётся
именем из SAN сертификата), выполнить `podman-compose up -d` и проверить
`curl http://127.0.0.1:8080/healthz` на `ok`. Контейнер слушает `0.0.0.0:8080`;
`WEBMAIL_HOST_BIND` и `WEBMAIL_HOST_PORT` задают сторону хоста.
`tests/blackbox/webmail_acceptance.py` проверяет этот API (матрица T479), образ
и стенд описаны в T478, скрипт Roundcube остаётся как
`tests/blackbox/roundcube_webmail_acceptance.py` (T475).

## Конфигурация

Скопируйте `.env.example` в `.env`; файл `.env` игнорируется Git. Значение
`MAIL_HOST` должно совпадать с именем в SAN сертификата сервера.

| Переменная | По умолчанию | Назначение |
|---|---|---|
| `MAIL_HOST` | `mail.litterkeep.test` | Имя сервера для IMAP и SMTP; обязательно |
| `ROUNDCUBEMAIL_DES_KEY` | нет | Ключ шифрования сессий, сгенерировать `openssl rand -base64 24`; обязателен |
| `ROUNDCUBE_BIND` | `127.0.0.1` | Адрес хоста для опубликованного HTTP-порта |
| `ROUNDCUBE_PORT` | `8080` | Порт веб-интерфейса на хосте |
| `ROUNDCUBE_CA_PATH` | `./ca.pem` | CA-набор, монтируется только на чтение в `/run/litterkeep/ca.pem` |
| `ROUNDCUBE_CONFIG_PATH` | `./roundcube.inc.php` | PHP-фрагмент, монтируется в `/var/roundcube/config/90-litterkeep.inc.php` |
| `ROUNDCUBE_IMAGE` | `roundcube/roundcubemail:1.7.7-apache` | Тег образа |

Сервис подключается к серверу на нативных TLS-портах профиля systemd:

| Протокол | Настройка | Порт | Защита |
|---|---|---|---|
| IMAP | `tls://${MAIL_HOST}` | 143 | STARTTLS |
| SMTP submission | `tls://${MAIL_HOST}` | 25 | STARTTLS |
| ManageSieve | `tls://%h:4190` | 4190 | STARTTLS |

Все три соединения проверяют сертификат и имя узла по
`/run/litterkeep/ca.pem` (`verify_peer` и `verify_peer_name` равны true для
`imap_conn_options`, `smtp_conn_options` и `managesieve_conn_options`). Образ
включает плагины `archive`, `zipdownload` и `managesieve` со скином `elastic`;
имена папок в ManageSieve передаются в UTF-8.

### Зачем включён force_7bit

Сервер строго следует RFC 6152: тело письма с октетами выше 0x7F принимается
только при объявлении `BODY=8BITMIME` в SMTP-транзакции. Roundcube 1.7.7 шлёт
текст UTF-8 с `Content-Transfer-Encoding: 8bit` и без этого MAIL-параметра, и
сервер отвечает `552 5.3.4 message too large`. Независимая проверка через
`smtplib.send_message` подтвердила то же для `cte=8bit`: без `BODY=8BITMIME`
отказ, с параметром или с quoted-printable письмо принимается. Поведение
сервера намеренное и закреплено в `tests/blackbox/smtp_size_declaration.py`,
поэтому исправление на стороне Roundcube: `$config['force_7bit'] = true;`
заставляет Roundcube кодировать письмо как quoted-printable. После правки
кириллические темы и тела доходят через Roundcube до независимого читателя
IMAP.

### Список папок и подписки

Roundcube строит список папок по подписанным папкам. Сам сервер отдаёт все папки
учётной записи на `LIST "" "*"` и помечает специальные папки флагами `\Sent`,
`\Drafts`, `\Trash`, `\Junk` и `\Archive`. На `LIST "" "*" RETURN (SUBSCRIBED)`
он возвращает тот же полный список и добавляет `\Subscribed` только подписанным
папкам (на стенде T475 `Sent` получила `(\Subscribed \Sent)`); `LIST (SUBSCRIBED)`
и `LSUB` возвращают только подписанные папки. При создании учётной записи список
подписок пуст; на стенде T477 `LSUB` и `LIST (SUBSCRIBED)` не вернули ни одной
записи для alice, bob и qa. На стенде T475 подписанной была `Sent`, поэтому
Roundcube показывал `INBOX` и `Sent`, а остальные папки появляются после подписки
в Settings > Folders. Это штатное поведение Roundcube, а не дефект сервера.

## Запуск сервиса

```sh
cd deploy/roundcube
cp .env.example .env
# указать MAIL_HOST и ROUNDCUBEMAIL_DES_KEY, положить CA-набор в ./ca.pem
podman-compose up -d
```

Когда Roundcube и сервер работают на одном хосте, подключите overlay, чтобы имя
сервера разрешалось в host gateway:

```sh
podman-compose -f compose.yaml -f compose.same-host.yaml up -d
```

Compose-файлы проверены с `podman-compose` 1.6.0 на podman 6.2.0-rc1:
`podman-compose config` принимает синтаксис обязательных переменных `${VAR:?}`,
`restart: unless-stopped` доходит до `podman inspect`, а `extra_hosts`
превращается в `--add-host` с `host-gateway`. Docker Compose не проверялся.
Остановить сервис: `podman-compose down`.

## Живая проверка

`tests/blackbox/roundcube_webmail_acceptance.py` управляет веб-интерфейсом HTTP-запросами
и независимо проверяет сервер через SMTP и IMAP:

```sh
python tests/blackbox/roundcube_webmail_acceptance.py \
  --base-url http://127.0.0.1:8080 \
  --ca /path/to/ca.pem \
  --imap-port 143 --smtp-port 25 \
  --accounts /path/to/data-dir/test-accounts.tsv
```

Живой прогон 2026-12-20 против compose-стенда (матрица T475) завершился результатом
`webmail: passed=47 failed=0`. Проверки охватывают:

- вход через форму: `_token`, редирект в задачу mail, cookies `roundcube_sessid`
  и `roundcube_sessauth`, окружение задачи и ящика, имена специальных папок
  `Drafts`, `Trash` и `Junk`;
- AJAX-список писем с токеном `X-Roundcube-Request`: `messagecount` совпадает с
  IMAP `EXISTS`, строка содержит UID из IMAP и тему;
- просмотр и framed preview письма, доставленного независимым SMTP-клиентом,
  вместе с темой, отправителем, телом и кириллицей;
- compose и отправку: POST формы возвращает `sent_successfully`, независимый
  читатель IMAP у получателя видит раскодированные тему, отправителя и
  кириллическое тело, а в папке `Sent` отправителя появляется копия;
- страницу плагина ManageSieve: список наборов фильтров и текущий скрипт
  присутствуют, `filterconnerror` отсутствует;
- независимый IMAP: `LIST` несёт флаги special-use, а `SELECT`, `SEARCH`,
  `FETCH` и число писем согласуются с тем, что показал веб-интерфейс.

## Проверка клиента Thunderbird

Thunderbird 162.0 (Windows release build 20261203224436) проверен по IMAP против
Linux-релиза сервера с STARTTLS в изолированном временном профиле, запущенном с
`-no-remote -headless -profile`. Открытая сессия Thunderbird в обычном профиле
пользователя не затрагивается: `-no-remote` оставляет тестовый процесс отдельным,
а `-headless` запускает его без окна. Прогон автоматизирует
`tests/blackbox/thunderbird_acceptance.py`:

```sh
python tests/blackbox/thunderbird_acceptance.py \
  --thunderbird /path/to/thunderbird \
  --ca /path/to/ca.pem \
  --accounts /path/to/data-dir/test-accounts.tsv \
  --imap-port 143 --smtp-port 25
```

Скрипт засевает письмо с кириллической темой и телом по SMTP и подтверждает его
по IMAP независимым читателем. Он запускает Thunderbird один раз для инициализации
профиля, импортирует тестовый CA в `cert9.db` через NSS API установленного
Thunderbird, пишет SDR-шифрованные логины для `imap://127.0.0.1` и
`smtp://127.0.0.1` в `logins.json` и запускает Thunderbird снова с протокольным
журналом IMAP и SMTP. Живой прогон 2026-12-20 против Linux-стенда (матрица T477)
завершился результатом `thunderbird: passed=22 failed=0`: STARTTLS, AUTHENTICATE
PLAIN, `ID ("name" "Thunderbird" "version" "162.0")`, `ENABLE UTF8=ACCEPT`,
`LIST (SUBSCRIBED) "" "*" RETURN (SPECIAL-USE)`, `SELECT "INBOX"`, `UID FETCH`
флагов, заголовков и полного тела и `NAMESPACE` только с OK tagged-ответами
(BAD=0, NO=0); локальные `ImapMail/127.0.0.1/INBOX` (mbox) и `INBOX.msf` содержат
засеянные тему и тело. У свежей учётной записи не было подписок, и Thunderbird
принял пустой список без ошибок.

В этом этапе не проверялись: SMTP submission через Thunderbird, плагин
ManageSieve, UI-действия (флаги, перемещение, удаление, поиск) и вложения.

## Границы

В этом этапе не проверялись:

- сертификат публичного CA (на стенде использовался локальный тестовый CA),
  TLS reverse proxy перед loopback-портом и удалённый доступ из браузера;
- загрузка и скачивание вложений через Roundcube;
- бэкап и восстановление тома SQLite `roundcube-db`;
- сохранение или активация скрипта Sieve через плагин ManageSieve в Roundcube
  (проверены только соединение и список скриптов);
- фактическая перезагрузка хоста и автозапуск Roundcube после неё (политика
  рестарта задана, но перезагрузка не проверялась);
- Docker Compose, проверялся только `podman-compose` 1.6.0;
- SMTP submission через Thunderbird, плагин ManageSieve, UI-действия и вложения,
  см. матрицу T477 (IMAP проверен);
- сторонние мобильные клиенты, см. матрицу T476. Более ранний прогон на TECNO
  CH6i использовал собственный Android-клиент проекта.

---

[Навигация по документации](README.md) · [Статус проекта](./STATUS.md) · [README](../../README.md)
