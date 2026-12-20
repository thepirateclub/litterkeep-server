# Формат файлового хранилища

> **О документе.** Формат файлового хранилища: журналы, публикация blob, UID и восстановление после сбоя.
>
> Навигация по документации - [docs/ru/README.md](README.md), сводная готовность - [STATUS.md](./STATUS.md).

Корень помечен `litterkeep-store-v2`. Неизвестный или непомеченный каталог с
mail data отклоняется, автоматического угадывания старого формата нет.

Реестр лежит рядом с хранилищем в `<data-dir>/registry/` и не входит в журналы
Store. Каждая запись - строгий версионированный файл: заголовок
`litterkeep-registry v1`, расширение вида `.domain`, `.account` или `.alias`,
ключ записи в hex и контрольная сумма; размер записи не больше 4096 байт.
Публикация идёт через временный файл, sync, атомарное переименование и
синхронизацию каталога. Неизвестное поле, дубликат или неверная сумма отвергают
весь файл. Реестр меняется офлайн, поэтому запущенный сервер держит свой снимок.

Immutable message blob публикуется через temporary file, `fsync`, atomic rename
и directory sync. Mailbox links, flags, folders, subscriptions, Recent, Sieve,
diagnostics, queue и global transaction commits используют framed append-only
journals. Полный неверный frame считается corruption, неполный tail безопасно
обрезается. Mailbox link становится видимым только после global commit.

RFC 5464 metadata entries лежат в `metadata/` корня хранилища, по одному
append-only журналу на учётную запись, с magic `LKMD`, версией 1 и записью
commit. Имя entry ограничено 255 октетами под `/private/` или `/shared/`,
значение - 4096 октетами, а mailbox держит не больше 64 entry в журнале,
включая удалённые. Импорт Maildir и mailcow хранит журналы возобновления в
`<data-dir>/imports/<id>.journal`.

UID монотонен внутри mailbox и не переиспользуется после EXPUNGE. COPY делит
immutable blob, MOVE публикует destination и source tombstone одной transaction.
Pending outbound delivery остаётся владельцем blob до terminal transition.

`check` берёт exclusive Store lock, выполняет recovery и читает каждый
referenced blob. Orphans только считаются. `backup` требует остановленного
writer, исключает runtime lock/locator, синхронизирует копию и запускает checker.
`restore` пишет бэкап только в отсутствующее или пустое назначение и запускает
checker на результате.

---

[Навигация по документации](README.md) · [Статус проекта](./STATUS.md) · [README](../../README.md)
