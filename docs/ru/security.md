# Профиль безопасности

> **О документе.** Профиль безопасности: пароли, TLS, канонизация аккаунтов, ограничения ресурсов и то, что не попадает в логи.
>
> Навигация по документации - [docs/ru/README.md](README.md), сводная готовность - [STATUS.md](./STATUS.md).

Пароли создаются OS/TLS CSPRNG и хранятся как Argon2id PHC. Секреты реестра и
bootstrap читаются из файлов, не передаются в argv и не печатаются: `init` пишет
`test-accounts.tsv` (на Linux права `0600`), `user add` и `user passwd` читают
пароль из первой строки `--password-file`, а `import-mailcow` пишет
сгенерированные временные пароли только в `--passwords-out`, новый файл, который
никогда не перезаписывается. Учётная запись с `must_change_password` не может
войти через SMTP, IMAP, POP3 или ManageSieve, пока пароль не сменён через
`user passwd` или POPPASSD.

TLS реализован rustls; материал задаётся DER- или PEM-файлами, в командной строке
либо через `tls_certificate` и `tls_key` в `server.conf`. Неизвестный CA и неверный
SAN отклоняются. Ротация через `runtime tls-reload` действует только на новые
сессии.

Допуск соединений и блокировка неудачных входов действуют для каждого клиентского
адреса на SMTP, IMAP, POP3 и ManageSieve: общий и поадресный лимиты сессий, окно
частоты подключений и блокировка аутентификации после повторных неудач. Таблица
отслеживания ограничена 131072 записями. Соединения control socket и отдельный
сервис POPPASSD не считаются, а попытки входа с заблокированного адреса получают
только ответ о временной недоступности, не раскрывающий состояние учётной
записи.

Каждый внешний account login канонизируется через local-domain enum policy. Полный
адрес внешнего домена не становится путём credential или Store owner. Mailbox,
script и message operations всегда получают owner из authenticated session, а не
произвольный owner ID клиента. Домены, учётные записи и алиасы лежат в
версионированном реестре в `<data-dir>/registry/`; `user`, `domain` и `alias` -
офлайн-команды, а `SETQUOTA` по IMAP всегда отвергается, потому что квота -
административная настройка.

Protocol sizes, literals, DATA, AST, diagnostic journal, Store quota, квоты
учётных записей, connection admission, worker channels и downstream output
ограничены. Stalled stage имеет deadline; slow reader теряет только собственную
session lease.

Server logs и runtime control не содержат passwords, TLS keys или mail body.
Runtime control socket передаёт только состояние жизненного цикла и счётчики; он
создаётся во временном каталоге процесса как
`$TMPDIR/litterkeep-control-<pid>.sock` с режимом 0600, а его путь хранится в
`<data-dir>/runtime.control` с режимом 0600. Основной systemd-юнит работает без
`PrivateTmp=`, с `ReadWritePaths=/var/lib/litterkeep /tmp`, `NoNewPrivileges=true`,
`ProtectSystem=strict`, `ProtectHome=true` и только `CAP_NET_BIND_SERVICE`; юнит
POPPASSD сохраняет `PrivateTmp=true` и capability не требует.
Протокол hooks передаёт поля конверта и в точках `data_end` и `outbound` (после
терминатора DATA и перед исходящей доставкой) необработанное тело письма
настроенному сокету фильтра: этот сокет - доверенный внешний процесс, а строка
`reason` из ответа санитизируется до printable ASCII и ограничена 200 символами.
Ключ подписи DKIM - PEM RSA private key, читаемый из `server.conf` и никогда не
возвращаемый. Тестовый CA предназначен только для локальной acceptance-среды.

---

[Навигация по документации](README.md) · [Статус проекта](./STATUS.md) · [README](../../README.md)
