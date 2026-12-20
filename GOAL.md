# Goal ledger

Хронологический журнал этапов разработки `litterkeep-server`: что менялось, какими
командами проверялось, какие ограничения обнаружились. Журнал остаётся на русском
языке как историческая запись и не переводится; английской пары нет.

Записи охватывают период 2026-09-19 - 2026-09-29 и отражают состояние на дату записи,
а не текущее состояние. Текущее состояние - [STATUS.md](STATUS.md), проверенная
матрица приёмки - [docs/acceptance.tsv](docs/acceptance.tsv).

Журнал разбит на 27 частей в каталоге [docs/journal/](docs/journal/), каждая не длиннее
500 строк. Части - непрерывные фрагменты исходного файла; порядок записей сохранён.
Две пустые записи-дубликата заголовков удалены.

## Части

| Часть | Записи | Даты | Первая запись |
|---|---:|---|---|
| [goal-ledger-01.md](docs/journal/goal-ledger-01.md) | 1-24 | 2026-09-29 - 2026-09-29 | G18 RFC 5228 fileinto/redirect octet AST, PARTIAL T447 |
| [goal-ledger-02.md](docs/journal/goal-ledger-02.md) | 25-47 | 2026-09-29 - 2026-09-28 | G20 owned client-first SCRAM transcript, PARTIAL T411 |
| [goal-ledger-03.md](docs/journal/goal-ledger-03.md) | 48-72 | 2026-09-28 - 2026-09-28 | G18 RFC 3461 queue recipient correlation audit, GAP T385 |
| [goal-ledger-04.md](docs/journal/goal-ledger-04.md) | 73-97 | 2026-09-28 - 2026-09-28 | G17 RFC 9755 FETCH ENVELOPE string mode, PARTIAL T351 |
| [goal-ledger-05.md](docs/journal/goal-ledger-05.md) | 98-126 | 2026-09-28 - 2026-09-28 | G18 SASLprep Unicode 3.2 and verifier integration, scoped PASS T314 |
| [goal-ledger-06.md](docs/journal/goal-ledger-06.md) | 127-155 | 2026-09-28 - 2026-09-27 | G18 RFC 5322 angle-addr suffix validation, scoped PASS T284 |
| [goal-ledger-07.md](docs/journal/goal-ledger-07.md) | 156-187 | 2026-09-27 - 2026-09-27 | G18 ManageSieve UNAUTHENTICATE state reset, scoped PASS T249 |
| [goal-ledger-08.md](docs/journal/goal-ledger-08.md) | 188-216 | 2026-09-27 - 2026-09-27 | G17 full ISO-8859-13 MIME charset, scoped PASS T216 |
| [goal-ledger-09.md](docs/journal/goal-ledger-09.md) | 217-245 | 2026-09-27 - 2026-09-27 | G17 reconcile Sieve redirect coverage matrix with T119 |
| [goal-ledger-10.md](docs/journal/goal-ledger-10.md) | 246-270 | 2026-09-27 - 2026-09-26 | G17 POP3 and Sieve source responsibility split |
| [goal-ledger-11.md](docs/journal/goal-ledger-11.md) | 271-301 | 2026-09-26 - 2026-09-25 | G17 RFC 2231 case-insensitive percent escapes, PARTIAL |
| [goal-ledger-12.md](docs/journal/goal-ledger-12.md) | 302-328 | 2026-09-25 - 2026-09-25 | G17 SMTP RFC 6531 UTF-8 local-part groundwork, PARTIAL |
| [goal-ledger-13.md](docs/journal/goal-ledger-13.md) | 329-359 | 2026-09-25 - 2026-09-25 | G17 unknown MIME CTE wire behavior |
| [goal-ledger-14.md](docs/journal/goal-ledger-14.md) | 360-388 | 2026-09-25 - 2026-09-25 | G17 RFC 2047 encoded-text grammar checkpoint |
| [goal-ledger-15.md](docs/journal/goal-ledger-15.md) | 389-417 | 2026-09-25 - 2026-09-25 | G17 Sieve RFC 5228 string-list grammar checkpoint |
| [goal-ledger-16.md](docs/journal/goal-ledger-16.md) | 418-442 | 2026-09-25 - 2026-09-24 | G15 RFC 1870 SIZE checkpoint |
| [goal-ledger-17.md](docs/journal/goal-ledger-17.md) | 443-465 | 2026-09-24 - 2026-09-20 | ### G13: IMAP FETCH baseline compatibility checkpoint |
| [goal-ledger-18.md](docs/journal/goal-ledger-18.md) | 466-488 | 2026-09-20 - 2026-09-20 | G11 offline integrity checker checkpoint |
| [goal-ledger-19.md](docs/journal/goal-ledger-19.md) | 489-519 | 2026-09-20 - 2026-09-20 | G06 COPY/MOVE multi-session synchronization checkpoint |
| [goal-ledger-20.md](docs/journal/goal-ledger-20.md) | 520-551 | 2026-09-20 - 2026-09-19 | G09 owned SMTP pool checkpoint |
| [goal-ledger-21.md](docs/journal/goal-ledger-21.md) | 552-579 | 2026-09-19 - 2026-09-19 | G03 crypto dependency and credential checkpoint |
| [goal-ledger-22.md](docs/journal/goal-ledger-22.md) | 580-603 | 2026-09-19 - 2026-09-20 | G05 line-aware multipart checkpoint |
| [goal-ledger-23.md](docs/journal/goal-ledger-23.md) | 604-635 | 2026-09-20 - 2026-09-26 | G06 two-session EXPUNGE synchronization checkpoint |
| [goal-ledger-24.md](docs/journal/goal-ledger-24.md) | 636-658 | 2026-09-26 - 2026-09-27 | G17 RFC 9755 mailbox command parser foundation |
| [goal-ledger-25.md](docs/journal/goal-ledger-25.md) | 659-693 | 2026-09-27 - 2026-09-28 | G17 RFC 3502 MULTIAPPEND, scoped PASS |
| [goal-ledger-26.md](docs/journal/goal-ledger-26.md) | 694-715 | 2026-09-28 - 2026-09-29 | G18 RFC 5322 obsolete timezone profile split, scoped PASS T337 |
| [goal-ledger-27.md](docs/journal/goal-ledger-27.md) | 716-726 | 2026-09-29 - 2026-09-29 | G18 RFC 5229 variable store and expansion core, T425 PARTIAL |

---

[Навигация по документации](docs/README.md) · [Статус проекта](STATUS.md) · [README](README.md)
