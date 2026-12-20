# Матрица профилей IMAP4rev1, IMAP4rev2 и UTF8=ONLY

> **О документе.** Построчная матрица профилей IMAP4rev1, IMAP4rev2 и UTF8=ONLY со статусом каждой группы команд и проверяемой границей.
>
> Навигация по документации - [docs/ru/README.md](README.md), сводная готовность - [STATUS.md](./STATUS.md).

## Оглавление

- [Целевые версии и критерии профиля](#целевые-версии-и-критерии-профиля)
- [Матрица команд по состояниям сессии](#матрица-команд-по-состояниям-сессии)
- [Профиль message/global и MIME-декодирование](#профиль-messageglobal-и-mime-декодирование)
- [SEARCH key audit по RFC 9051](#search-key-audit-по-rfc-9051)
  - [Charset-профили и базовые SEARCH keys](#charset-профили-и-базовые-search-keys)
  - [Таблица соответствия ключей RFC 9051](#таблица-соответствия-ключей-rfc-9051)
  - [Границы SEARCH-профиля и приём literals](#границы-search-профиля-и-приём-literals)
  - [Checkpoint-журнал: keywords, BINARY и FETCH BODY](#checkpoint-журнал-keywords-binary-и-fetch-body)
  - [Checkpoint-журнал: лексер, теги и границы команд](#checkpoint-журнал-лексер-теги-и-границы-команд)
  - [Checkpoint-журнал: жизненный цикл SELECT и EXAMINE](#checkpoint-журнал-жизненный-цикл-select-и-examine)
  - [Checkpoint-журнал: строки, списки и флаги](#checkpoint-журнал-строки-списки-и-флаги)
  - [Рекламируемый профиль и заявленные ограничения](#рекламируемый-профиль-и-заявленные-ограничения)
  - [Границы разбора команд и обработка ошибок](#границы-разбора-команд-и-обработка-ошибок)
- [EAI UTF-8 extension: RFC 9755 audit](#eai-utf-8-extension-rfc-9755-audit)
  - [Стандарт UTF-8 режима и позиция сервера](#стандарт-utf-8-режима-и-позиция-сервера)
  - [Таблица обязательств RFC 9755](#таблица-обязательств-rfc-9755)
  - [Открытые обязательства RFC 9755 и UTF8=ONLY](#открытые-обязательства-rfc-9755-и-utf8only)

## Целевые версии и критерии профиля

Сервер работает в одном из двух процессных профилей, выбор которого задаёт ключ
конфигурации `imap_utf8_only` (по умолчанию `false`). Стандартный профиль
объявляет `IMAP4rev1` и `IMAP4rev2`; после аутентификации `ENABLE IMAP4rev2`
переводит сессию на реализованное подмножество rev2 по RFC 9051 Appendix A. Он
также объявляет `UTF8=ACCEPT`, а `ENABLE UTF8=ACCEPT` включает connection-local
UTF-8 режим по RFC 9755. Строгий профиль (`imap_utf8_only = true`) объявляет
`UTF8=ONLY` вместо `IMAP4rev2` и `UTF8=ACCEPT`: RFC 9755 не расширяет IMAP4rev2,
строгий профиль требует `ENABLE UTF8=ACCEPT` после аутентификации, отвечает
`NO [CANNOT] ENABLE UTF8=ACCEPT required` на зависящие от UTF-8 команды до этого
ENABLE, а после него трактует имена в legacy modified UTF-7 как буквальный ASCII.
CAPABILITY не меняется после ENABLE ни в одном профиле.

Наличие расширений не выводится из того, что клиент случайно использовал
соответствующую команду. Матрица фиксирует фактически исполняемый профиль, а не
желаемый список. `PASS` означает наличие типизированного parser-а, reactor state
transition и профильного теста. `PARTIAL` означает намеренно ограниченную
семантику: объявленный профиль включается через `ENABLE`, wire acceptance
покрывает перечисленные пути, а названные границы остаются открытыми.

## Матрица команд по состояниям сессии

| Состояние или раздел | Команды и свойства | Статус | Проверяемая граница |
|---|---|---|---|
| Any | CAPABILITY, ID, NOOP, LOGOUT | PARTIAL | RFC 2971 ID command is typed, validated, and answered `* ID NIL` to avoid implementation fingerprinting; client parameters are discarded and never affect operations. CAPABILITY advertisement, NIL/list forms, malformed duplicate rejection, privacy response, and post-error NOOP recovery pass independent Linux STARTTLS wire acceptance; other unlisted IMAP extensions remain unsupported; the standard profile advertises `IMAP4rev1` with `IMAP4rev2` and `UTF8=ACCEPT`, the strict profile advertises `IMAP4rev1` with `UTF8=ONLY` and without `IMAP4rev2` and `UTF8=ACCEPT`; the independent live acceptance of 2026-12-20 checked the exact tokens before TLS, after TLS/LOGIN and after ENABLE in both profiles and confirmed that ENABLE does not change CAPABILITY |
| TLS | STARTTLS | PASS | Сброс plaintext state и пошаговый rustls handshake |
| Authentication | LOGIN | PASS | Только TLS, общий Argon2 worker, повторный вход запрещён; username/password принимают atom, quoted-string, synchronizing и LITERAL+ non-synchronizing literals в пределах 64 KiB; независимая STARTTLS acceptance проверяет обе формы |
| Authentication | AUTHENTICATE PLAIN | PASS | Continuation, cancel, atom/quoted astring, пустой SASL-IR marker, authzid policy, только TLS; прочие механизмы не рекламируются |
| Mailbox discovery | LIST, LSUB, STATUS | PARTIAL | CAPABILITY advertises implemented `LIST-EXTENDED` (RFC 5258) and `LIST-STATUS` (RFC 5819); modified UTF-7, `*`/`%`, root discovery, empty selection `()`, slash-delimited relative reference prefix with canonical response names, SUBSCRIBED, RECURSIVEMATCH with CHILDINFO for SUBSCRIBED/SPECIAL-USE, RETURN (CHILDREN), RETURN (SUBSCRIBED), and RETURN STATUS (MESSAGES/RECENT/UIDNEXT/UIDVALIDITY/UNSEEN/DELETED/SIZE/APPENDLIMIT) verified; RECENT reports unclaimed durable messages before SELECT and session-owned recent UIDs after SELECT, consistently in STATUS and LIST STATUS; combined UTF8=ACCEPT LIST/STATUS wire responses preserve Unicode mailbox names; missing names are selected only by SUBSCRIBED and retain `\\NonExistent`; multi-namespace/breakout naming is not implemented; LIST accepts the RFC 5258 multi-pattern `(p1 p2)` and unions the alternatives without duplicates, ignores empty patterns inside the extended form, rejects an empty `()` and a multi-pattern LSUB with tagged BAD, silently ignores an undecodable legacy LIST pattern with tagged OK per RFC 9051 §6.3.9 and rejects malformed UTF-8 in the UTF-8 mode with tagged BAD; the independent live acceptance of 2026-12-20 checked the union, the composed filter and the strict-profile listing; `RECENT` remains a deprecated rev1 attribute per RFC 9051 Appendix A/E |
| Namespace | NAMESPACE | PASS | Advertised and tested; personal namespace is `""` with `/` delimiter, unavailable classes are NIL |
| Extension negotiation | ENABLE | PARTIAL | Atom and quoted-string token forms are distinguished; unquoted arguments are validated against the IMAP atom production, invalid atom-special characters receive tagged BAD, and valid unsupported capability atoms remain ignored; an empty list and ignored tokens produce an empty `* ENABLED` line; ENABLE before authentication receives `NO authenticate first`; in the standard profile authenticated `ENABLE IMAP4rev2` sets the session rev2 flag and the UTF-8 string mode with `* ENABLED IMAP4rev2`, and `ENABLE UTF8=ACCEPT` activates the connection-local mode with `* ENABLED UTF8=ACCEPT`; in the strict profile `ENABLE UTF8=ACCEPT` activates the mode while `ENABLE IMAP4rev2` and `ENABLE UTF8=ONLY` are ignored with an empty `* ENABLED`; CAPABILITY does not change after ENABLE and STARTTLS resets the rev2 flag and the saved search UIDs; the independent live acceptance of 2026-12-20 checked both profiles |
| Mailbox mutation | CREATE, DELETE, RENAME | PASS | Durable journal, subtree rename, retired folder IDs |
| Subscription | SUBSCRIBE, UNSUBSCRIBE | PASS | Durable subscription независимо от существования папки |
| Selection | SELECT, EXAMINE | PASS | UIDVALIDITY, UIDNEXT, FLAGS включает системные flags и keywords, существующие в mailbox; PERMANENTFLAGS включает `\\*` для новых keywords только в read-write selection; EXAMINE reports `PERMANENTFLAGS ()`; повторный SELECT/EXAMINE закрывает прежнюю папку с `OK [CLOSED]` до новых ответов, успешный выбор включает LIST с каноническим именем и имеющимся special-use атрибутом mailbox, а failed select оставляет authenticated state без выбранной папки; после `ENABLE IMAP4rev2` mailbox, переданный в не-NFC написании, получает unsolicited `OLDNAME` с этим написанием, тогда как composed имя и любой выбор без rev2 `OLDNAME` не выдают; EXAMINE завершается `[READ-ONLY] EXAMINE completed`, а SELECT - `[READ-WRITE] SELECT completed`; независимый живой прогон проверил decomposed, composed и strict-profile выбор |
| Message insertion | APPEND | PARTIAL | Bounded synchronizing literal and RFC 7888 `LITERAL+` non-synchronizing literals до APPENDLIMIT (25 MiB); strict parenthesized system flags/keywords, quoted-string-only RFC date-time INTERNALDATE, APPENDUID после fsync; RFC 3502 §3.1 zero-length message literal returns tagged `NO` and cancels the whole APPEND/MULTIAPPEND without mailbox mutation; independent STARTTLS acceptance sends a valid first MULTIAPPEND message followed by `{0}`, verifies `NO`, then confirms after SELECT that no prefix was published; oversized non-synchronizing payload gets `BYE [TOOBIG]` and connection closure; oversized synchronizing APPEND is rejected with tagged TOOBIG before payload; MULTIAPPEND preserves per-message flags/keywords/date, advertises the extension and returns ordered APPENDUID; independent acceptance checks distinct flags and exact RFC822 bytes including NUL and 0xFF plus non-sync payload above 4096 octets |
| Reading | FETCH, UID FETCH | PARTIAL | Сгруппированные items, ALL/FAST/FULL с RFC-совместимым раскрытием FULL через BODY, BODY и BODYSTRUCTURE, UID, RFC822/RFC822.HEADER/RFC822.TEXT legacy items с правильными wire labels, BODY sections/partial и BINARY/BINARY.PEEK/BINARY.SIZE; decoded MIME leaf parts, Base64/QP, literal8 для NUL, decoded partial, UNKNOWN-CTE и Seen effects проверены. UID FETCH всегда получает ровно один UID item независимо от request list; обычный FETCH не вставляет его без запроса. Это проверяют отдельные Rust unit tests и независимый Linux STARTTLS acceptance. После durable Seen transition BODY и BINARY FETCH включают обновлённые FLAGS, если они не запрошены явно; BODY.PEEK, BINARY.PEEK и повторное чтение без изменения FLAGS не получают их автоматически. RFC 3516 BINARY объявлен в CAPABILITY до STARTTLS, после TLS и после LOGIN. RFC 6532 message/global принимает identity, Base64 и quoted-printable CTE с отдельным source для decoded вложенных ranges; неизвестный CTE сохраняет opaque octet-stream fallback. Полная rev2 grammar остаётся |
| Search | SEARCH, UID SEARCH | PARTIAL | Все базовые SEARCH keys RFC 9051 распознаются и оцениваются; исчерпывающая проверка parser-а перечисляет каждый key. UTF-8 default, UTF-8/US-ASCII CHARSET, BADCHARSET, synchronizing string literals до 64 KiB, ESEARCH RETURN ALL/COUNT/MIN/MAX, decoded MIME text и исключение неизвестного CTE из текстового projection проверены; MIME text charset allowlist: US-ASCII, UTF-8, ISO-8859-1..10, ISO-8859-11, ISO-8859-13..16, TIS-620, IBM866, KOI8-R/U, GBK, GB18030, Big5, EUC-JP, ISO-2022-JP, Shift_JIS, EUC-KR, Windows-874, Windows-1250..1258; UTF-16/32 исключены политикой MIME suitability. Независимые SMTP -> IMAP STARTTLS acceptance покрывают Windows-874 body, 33 однобайтовых charset labels (29 mapping families, включая RFC 1556 ISO-8859-6/8 E/I), GBK/GB18030, Big5/Big5-HKSCS, EUC-JP, ISO-2022-JP, Shift_JIS и EUC-KR body, а также RFC 2047 Subject encoded-words UTF-16/32 и ISO-2022-JP с UTF-8 SEARCH literal. Матрица содержит 42 charset labels, включая IANA alias `csUTF8` для UTF-8. KOI8-R/U mappings unit-tested по всем октетам RFC 1489/2319, WHATWG GB18030 decoder проверен по всем 23 940 двухбайтовым указателям и граничным четырёхбайтовым диапазонам, Big5 - по всем 19 782 pointer positions и четырём двухсимвольным исключениям, EUC-JP - по обеим 8 836 wire pointer веткам JIS 0208/0212, а также half-width kana. Shift_JIS тестируется по всем 11 280 двухбайтовым pointers, включая EUDC private-use extension, и всем одиночным octets; EUC-KR по всем 23 940 двухбайтовым pointer slots своего закреплённого WHATWG index. ISO-2022-JP state-machine unit tests покрывают ASCII, Roman, Katakana, JIS 0208 и отказ без финального ASCII reset; SMTP -> IMAP wire tests отдельно подтверждают текст каждого многобайтового body. Это wire-покрытие указанных вариантов, не всех MIME charset и полей. RETURN SAVE and `$` SEARCH criterion work per session with SELECT/error reset and MIN/MAX selection; FETCH/UID FETCH and STORE/UID STORE `$` map saved UIDs to the active number space, COPY/UID COPY `$` resolve saved UIDs in their respective addressing modes, UID EXPUNGE `$` intersects saved UIDs with `\\Deleted`, empty sets are safe, and pipelined SEARCH SAVE followed by COPY is verified; ESEARCH and SEARCHRES are advertised; non-base extensions remain; after `ENABLE IMAP4rev2` a SEARCH without RETURN answers ESEARCH: `ALL` is implicit, `COUNT` is always present (also for an empty result and `RETURN ()`), `UID SEARCH` carries the `UID` indicator and no `* SEARCH` line is sent, and a SAVE-only request still suppresses the ESEARCH data; an explicit CHARSET is accepted after `ENABLE IMAP4rev2` for US-ASCII and UTF-8, an unknown label receives `NO [BADCHARSET (US-ASCII UTF-8)]`, while after `ENABLE UTF8=ACCEPT` without rev2 an explicit CHARSET receives tagged BAD per RFC 9755 §3; the independent live acceptance of 2026-12-20 checked the rev2 ESEARCH forms, both CHARSET outcomes, SAVE-only `$` expansion and the legacy `* SEARCH` answer of the strict profile |
| Flag mutation | STORE, UID STORE | PASS | Системные flags и регистронезависимые keywords: Replace/add/remove, SILENT, один durable batch, read-only denial; parenthesized and unparenthesized forms are parsed without dropping delimiters; nested/unbalanced lists and quoted flags rejected. UID STORE response includes the mandatory UID item, verified independently with a message whose UID 2 differs from sequence number 1 |
| Copy and move | COPY, UID COPY, MOVE, UID MOVE | PASS | Atomic links/tombstones, COPYUID, multi-session projection; COPY and UID COPY carry `[COPYUID 1 src dst]` in the tagged OK; MOVE and UID MOVE send the untagged `* OK [COPYUID 1 src dst]` before the `* n EXPUNGE` lines and finish with a tagged `OK MOVE completed` without COPYUID per RFC 9051 §6.4.8; a missing destination receives `NO [TRYCREATE] COPY destination unavailable` or `NO [TRYCREATE] MOVE destination unavailable`; the independent live acceptance of 2026-12-20 checked the COPYUID placement, the order of the EXPUNGE lines and the refused destination |
| Deletion | EXPUNGE, UID EXPUNGE, CLOSE | PASS | Durable tombstones, UIDPLUS, sequence-map notifications |
| Selection lifecycle | UNSELECT | PASS | Advertised and tested; returns to authenticated state without expunging `\\Deleted` |
| Quota | GETQUOTAROOT, GETQUOTA, SETQUOTA | PARTIAL | RFC 9208: только ресурс `STORAGE` в единицах по 1024 октета (с округлением вверх) и root `""`; без квоты `GETQUOTAROOT` возвращает пустой список `QUOTAROOT` с OK, а `GETQUOTA` возвращает `NO [NONEXISTENT] quota root does not exist`; неизвестный mailbox получает `NO [NONEXISTENT] mailbox does not exist`; `SETQUOTA` разбирается и всегда получает `NO SETQUOTA is not permitted`; квота берётся из учётной записи реестра или `default_account_quota`; wire-тесты `src/reactor/imap_quota_tests.rs`; живой сетевой прогон 2026-12-20 (`tests/blackbox/imap_quota_metadata_acceptance.py`) подтвердил отчёт, отказ `SETQUOTA` и APPEND сверх квоты с неизменным использованием |
| Metadata | GETMETADATA, SETMETADATA | PARTIAL | RFC 5464: `GETMETADATA <mailbox> (<entry>...)` и `SETMETADATA <mailbox> (<entry> <nstring\|NIL>...)` без options; entry только `/private/...` или `/shared/...`, имя до 255 октетов, без завершающего `/` и без `//`, printable ASCII без `*` и `%`; значения до 4096 октетов; не больше 64 entry на mailbox, включая удалённые; `NIL` удаляет; printable UTF-8 отдаётся quoted string, иначе literal; пустой результат отвечает `* METADATA <mailbox> LIST ()`; ошибки `NO [NONEXISTENT]`, `NO [METADATA TOOMANY] entry limit reached`, `NO [METADATA TOOBIG] metadata value is not accepted`; durable append-only журнал `LKMD` v1; wire-тесты `src/reactor/imap_metadata_tests.rs`; живой сетевой прогон 2026-12-20 подтвердил записи, лимиты, удаление и сохранность после перезапуска; значение, отправленное литералом, отвергается с `BAD invalid command syntax`, поэтому на проводе применимы только quoted-значения |
| Synchronization | CHECK | PASS | Tagged completion после ранее завершённых durable операций в семантике rev1; после `ENABLE IMAP4rev2` получает tagged `BAD CHECK is not supported in IMAP4rev2`, потому что RFC 9051 удалил команду; в строгом профиле гейт до ENABLE отвечает `NO [CANNOT]`, а после `ENABLE UTF8=ACCEPT` работает rev1 completion; независимый живой прогон проверил все три состояния |
| Waiting | IDLE, DONE | PASS | Event wakeup без session thread и без polling loop |
| Special use | LIST SPECIAL-USE, RETURN, CREATE USE | PASS | Durable enum attributes, без догадки по имени папки |

## Профиль message/global и MIME-декодирование

Для `message/global` `7bit`, `8bit`, `binary`, Base64 и quoted-printable
строят вложенную структуру; non-identity CTE получает отдельный decoded source,
а его offsets не смешиваются с исходными wire ranges.
BODYSTRUCTURE возвращает `MESSAGE/GLOBAL`, `BODY[1]` остаётся encoded wire body,
`BODY[1.1]` выбирает decoded вложенную часть, а BODY HEADER и BINARY selection
проходят во вложенные части. Неизвестный CTE сохраняет opaque
`application/octet-stream` fallback. Проверены unit-векторы для ownership,
ENVELOPE и section numbering; независимый Linux STARTTLS black-box дополнительно
сверяет encoded BODY[1], decoded BODY[1.1], nested UTF-8 header, BINARY и полный
RFC822 literal. Litterkeep app не проверялось. CAPABILITY задаётся выбранным
профилем и не зависит от этого media type; независимый живой прогон 2026-12-20
отправил Base64 `message/global` в стандартном профиле и получил body structure
`"MESSAGE" "GLOBAL"`.

## SEARCH key audit по RFC 9051

Записи checkpoint-журнала ниже - датированные фиксации состояния на свою дату;
утверждения о том, что IMAP4rev2 не объявляется или не заявлен, описывают тот
момент и заменены разделом [Рекламируемый профиль и заявленные ограничения](#рекламируемый-профиль-и-заявленные-ограничения).

### Charset-профили и базовые SEARCH keys

Charset profiles RFC 1556 ISO-8859-6-E/I и ISO-8859-8-E/I распознаются
отдельными typed variants и входят в SMTP -> IMAP body matrix. SEARCH сравнивает
Unicode code points после соответствующей ISO-8859-6/8 octet mapping; сервер не
применяет explicit control presentation или implicit bidi layout algorithm и
не заявляет поддержку визуального рендеринга этих профилей.

Базовые ключи sequence-set, UID, ALL, system/session flags, internal/sent
dates, size, NOT/OR и группировка имеют parser и evaluator. HEADER/BODY/TEXT и
MIME decoding проверены отдельно. При этом синтаксис и семантика не полностью
совпадают с RFC:

### Таблица соответствия ключей RFC 9051

| RFC 9051 key group | Фактическое состояние |
|---|---|
| `<sequence-set>`, UID, ALL, ANSWERED/UNANSWERED, DELETED/UNDELETED, DRAFT/UNDRAFT, FLAGGED/UNFLAGGED, SEEN/UNSEEN, RECENT/OLD/NEW | Parser/evaluator реализованы; RECENT является session projection |
| BEFORE/ON/SINCE, SENTBEFORE/SENTON/SENTSINCE, LARGER/SMALLER | Parser/evaluator реализованы; даты сравниваются по календарному дню согласно профилю |
| NOT, OR, скобочная группа и неявный AND | Parser/evaluator реализованы |
| HEADER, BODY, TEXT | Parser/evaluator и MIME charset/transfer decoding реализованы; независимые wire acceptance покрывают Windows-874, 33 однобайтовых charset labels (29 mapping families, включая RFC 1556 ISO-8859-6/8 E/I) и отдельные labels TIS-620/ISO-8859-11; матрица содержит 42 label всего. Остальные body charset не входят в эти сценарии |
| SUBJECT, FROM, TO, CC, BCC | Parser/evaluator используют ту же decoded ENVELOPE projection, что и FETCH ENVELOPE; RFC 2047 Subject encoded-words UTF-16 и UTF-32 в generic/BE/LE формах независимо доставлены и найдены через UTF-8 SEARCH literal. Адрес сравнивается по имени, mailbox, host и `mailbox@host`, без RFC 5322 wire delimiters. Obsolete null members пропускаются без потери mailbox order. Разделитель addr-spec выбирается вне quoted local-part и domain-literal; quoted-pair внутри quoted display-name декодируется. Obsolete source-route отбрасывается до разбора целевого addr-spec. CFWS вокруг точек в obsolete dot-separated local-part/domain нормализуется; содержимое quoted local-part и domain-literal сохраняется. Завершающий CFWS после `;` группы отделяется от её содержимого. RFC 5322 группы сериализуются start/member/end адресными структурами; comments удаляются до ENVELOPE/SEARCH. Остальные obsolete forms и malformed syntax ограничивают общий parser |
| Address groups and addr-spec | FETCH ENVELOPE and SEARCH address keys, status PARTIAL: RFC 5322 group markers, empty groups, nested and trailing comments, obsolete null members, display-name quoted-pair, RFC 2047 encoded words in unquoted display phrases, quoted local-part containing `@`, source-route destination, obsolete CFWS around dots, and address SEARCH are covered; malformed encoded words remain visible and quoted display names remain literal; other obsolete forms and grammar mismatches remain limited |
| KEYWORD, UNKEYWORD | Реализованы typed parser/evaluator и сетевые проверки; keywords входят в APPEND v4 и versioned flags journal v2. Старые append v1-v3 и flags v1 читаются как раньше; FETCH FLAGS, STORE и COPY/MOVE сохраняют keywords. STORE обновляет оба класса flags одним checksum/commit frame |

### Границы SEARCH-профиля и приём literals

Базовый набор SEARCH keys RFC 9051 закрыт parser/evaluator acceptance; это не
означает полного SEARCH wire grammar. Quoted strings и synchronizing literals
до 64 KiB проверены. RFC 7888 `LITERAL+` capability объявляется вместе с
bounded wire receivers для LOGIN, SEARCH и APPEND; независимый STARTTLS клиент отправил
все три literal без ожидания continuation и сравнил сохранённые APPEND octets.
Ограниченный synchronizing-literal receiver принимает оба `astring` аргумента `LOGIN` и
mailbox `astring` команд CREATE, DELETE, RENAME, SUBSCRIBE, UNSUBSCRIBE, LIST,
LSUB, STATUS, COPY, MOVE, SELECT и EXAMINE, включая UID COPY/MOVE. Независимый
raw STARTTLS-клиент проверил continuation и успешное выполнение CREATE, LIST,
SELECT с literal mailbox. SEARCH/UID SEARCH и APPEND имеют собственные
проверенные пути. Non-synchronizing literals ограничены 64 KiB для аргументов
команд и APPENDLIMIT для APPEND; превышение завершает соединение после BYE.
Это не означает поддержку literals в прочих аргументах всех команд. Адресные
SEARCH criteria и FETCH ENVELOPE используют одну projection; вложенные comments
и quoted-pairs удаляются из семантических полей. Obsolete forms и malformed
RFC 5322 syntax остаются ограничениями address parser-а.

Wire framing synchronizing literal отсчитывает объявленные октеты, поэтому CRLF
внутри payload не завершает значение досрочно. Independent STARTTLS LOGIN
acceptance передал CRLF внутри password literal, получил обычный отказ
аутентификации и затем успешно вошёл с правильными credentials в той же сессии.
Raw NUL отклоняется как бинарная строка. LOGIN password literal сохраняется
побайтно, включая невалидные UTF-8 sequences, и передаётся authentication owner-
у; username, mailbox и SEARCH string literals остаются text-valued production и
требуют допустимое для их режима UTF-8 представление. Это не поддержка полного
произвольного octet space во всех IMAP аргументах.

### Checkpoint-журнал: keywords, BINARY и FETCH BODY

G14 keyword checkpoint (2026-09-24): custom flags и KEYWORD/UNKEYWORD прошли
Windows tests, Linux Rust 1.97 strict Clippy/254 tests и STARTTLS IMAP black-box
с повторным открытием data directory. Остальной профиль G14 остаётся RUNNING.

G14 BINARY checkpoint (2026-09-25): RFC 9051 BINARY, BINARY.PEEK и
BINARY.SIZE распознаются как typed FETCH items. MIME CTE декодируется до
применения partial range; NUL в ответе сериализуется literal8, текстовые
части нормализуются к CRLF, неизвестная transfer encoding даёт tagged
NO [UNKNOWN-CTE]. Независимый STARTTLS black-box доставил вложение по SMTP,
сравнил каждый decoded octet через BINARY и проверил SIZE, partial, Seen/PEEK и
UNKNOWN-CTE. Это не проверка приложения Litterkeep. Другие RFC 9051 FETCH items,
команды и расширения ещё не закрыты, поэтому профиль остаётся IMAP4rev1/PARTIAL.

G14 FETCH BODY checkpoint (2026-09-25): отдельный BODY data item возвращает
нерасширяемую MIME body structure. Макрос FULL раскрывается ровно как FLAGS,
INTERNALDATE, RFC822.SIZE, ENVELOPE и BODY; BODYSTRUCTURE остаётся отдельным
запросом. Windows/Linux unit gates и независимый STARTTLS SMTP/IMAP attachment
black-box прошли. Litterkeep app не проверялось; IMAP4rev2 не объявляется.

### Checkpoint-журнал: лексер, теги и границы команд

G17 tokenizer checkpoint (2026-09-26): unquoted atom rejects an embedded
double quote; quoted-string remains a separate token form. Independent STARTTLS
wire acceptance received tagged BAD and then issued NOOP successfully to verify
session recovery. This closes only the quoted-special delimiter case, not the
remaining atom-special context rules or IMAP4rev2 profile.

G17 tag checkpoint (2026-09-26): parser and malformed-UTF-8 recovery use the
RFC 9051 `tag` production, not generic `atom`: `]` is accepted as a response
special and `+` is excluded. Unit and STARTTLS wire acceptance cover valid tag,
error correlation, and safe fallback for the excluded character.

G17 command boundary checkpoint (2026-09-26): argument extraction no longer
skips list delimiter tokens. Command verbs and UID subcommands require atom
tokens, so parenthesized or quoted `NOOP` cannot be accepted as a command.
Parser tests and independent STARTTLS acceptance verify tagged BAD and session
recovery. This does not yet make the generic lexer enforce every atom-special.

G18 FETCH sequence-set checkpoint (2026-09-27): FETCH consumes only its next
token for the mandatory sequence-set instead of searching past list delimiters.
The malformed command `FETCH (1 FLAGS` is rejected with tagged BAD; the
independent STARTTLS grammar scenario also verifies NOOP recovery. This closes
only this FETCH boundary, not the remaining atom productions or IMAP4rev2.

G18 ENABLE atom checkpoint (2026-09-27): each unquoted ENABLE capability is
validated as an IMAP atom before Enum conversion. Independent STARTTLS grammar
acceptance confirms `ENABLE X%` receives tagged BAD, while valid unknown
`X-UNKNOWN` is ignored with an empty ENABLED response and tagged OK. The ENABLE
and UTF8=ACCEPT profile remains PARTIAL; IMAP4rev2 is not claimed.

### Checkpoint-журнал: жизненный цикл SELECT и EXAMINE

G18 SELECT lifecycle checkpoint (2026-09-27): SELECT/EXAMINE clear the previous
selected mailbox before attempting a replacement and emit untagged `OK [CLOSED]`
before responses for the new mailbox. An unsuccessful selection leaves no
mailbox selected and does not expunge messages. Independent Linux STARTTLS
acceptance verifies repeated SELECT ordering, failed SELECT state, FETCH
rejection and NOOP recovery. A follow-up SELECT response checkpoint verifies
the required RFC 9051 LIST response for SELECT INBOX, SELECT of a unique
user-created mailbox, and EXAMINE INBOX with READ-ONLY completion.
This closes only these scoped response/lifecycle requirements; the full
IMAP4rev2 profile remains unclaimed.

G18 SELECT LIST attribute checkpoint (2026-09-27): the selected mailbox
projection carries the folder catalog's typed special-use value into the
mandatory SELECT/EXAMINE LIST response. Independent Linux STARTTLS acceptance
checks `\\Archive` for the default Archive mailbox; other base LIST attributes
remain subject to their separate profile coverage.

G18 EXAMINE permissions checkpoint (2026-09-27): read-only selection now sends
`PERMANENTFLAGS ()` rather than advertising writable system flags and keywords.
Independent Linux STARTTLS wire acceptance asserts the empty list on EXAMINE
and confirms read-write SELECT retains its writable PERMANENTFLAGS. This does
not imply other mailbox ACL profiles.

G18 SELECT defined keywords checkpoint (2026-09-27): the FLAGS response unions
the mailbox snapshot's existing persistent keywords with system flags. A Store
unit vector checks keyword union/deduplication; independent Linux STARTTLS wire
acceptance APPENDs a unique keyword and verifies it in FLAGS after both SELECT
and EXAMINE. Other optional mailbox flag namespaces remain unsupported.

### Checkpoint-журнал: строки, списки и флаги

G17 astring checkpoint (2026-09-26): LOGIN and SELECT/EXAMINE now validate raw
atom tokens against `ASTRING-CHAR`; special characters require quoted form,
except the permitted `]` response-special. LOGIN rejects excess arguments.
Parser cases and independent STARTTLS acceptance verify `%` rejection in LOGIN;
this does not yet imply every command argument production is covered.

G17 LIST checkpoint (2026-09-26): basic LIST validates its reference as an
astring and its pattern as `list-mailbox`; bare wildcards `%` and `*` and
response-special `]` remain legal, while brace/backslash/quote require a quoted
string. Parser tests and independent STARTTLS acceptance verified rejection of
bare `{` and successful completion of a bare `*` pattern.

G17 flag grammar checkpoint (2026-09-26): STORE accepts exactly one valid
parenthesized flag-list or a non-empty unparenthesized sequence of flag atoms;
nested, unbalanced, quoted, and trailing structural forms are rejected. APPEND
uses the same strict flag production and rejects quoted flags before requesting
literal bytes. Parser and independent STARTTLS acceptance cover these errors.

G17 APPEND date-time checkpoint (2026-09-26): RFC 9051 `date-time` is
accepted only as quoted-string. An unquoted date-looking atom is rejected
before literal continuation; a valid quoted date still reaches continuation
and completes with an empty literal in independent STARTTLS acceptance. This
does not close remaining APPEND grammar or the IMAP4rev2 profile.

### Рекламируемый профиль и заявленные ограничения

CAPABILITY объявляет ровно то, что реактор действительно исполняет. После TLS
список стандартного профиля такой:

`IMAP4rev1 IMAP4rev2 IDLE UIDPLUS SPECIAL-USE QUOTA METADATA LIST-EXTENDED LIST-STATUS`
`LITERAL+ MULTIAPPEND BINARY ID MOVE NAMESPACE UNSELECT ENABLE ESEARCH SEARCHRES`
`PARTIAL UTF8=ACCEPT APPENDLIMIT=<max_message_size> AUTH=PLAIN SASL-IR`

Строгий профиль (`imap_utf8_only = true`) объявляет тот же список с `IMAP4rev1` и
`UTF8=ONLY` вместо `IMAP4rev2` и `UTF8=ACCEPT`:

`IMAP4rev1 IDLE UIDPLUS SPECIAL-USE QUOTA METADATA LIST-EXTENDED LIST-STATUS`
`LITERAL+ MULTIAPPEND BINARY ID MOVE NAMESPACE UNSELECT ENABLE ESEARCH SEARCHRES`
`PARTIAL UTF8=ONLY APPENDLIMIT=<max_message_size> AUTH=PLAIN SASL-IR`

До STARTTLS тот же список несёт `STARTTLS LOGINDISABLED` вместо `AUTH=PLAIN SASL-IR`;
plaintext listener без TLS несёт только `LOGINDISABLED`. CAPABILITY не меняется
после ENABLE ни в одном профиле. `APPENDLIMIT` объявляет текущий `max_message_size`
в октетах; STATUS и LIST RETURN STATUS возвращают то же значение для каждого
mailbox. `BINARY` объявляется по RFC 3516. RFC 2971 `ID` возвращает `* ID NIL` и
не раскрывает build или host fingerprint. ENABLE игнорирует неизвестные расширения
по RFC. В стандартном профиле срабатывают authenticated `ENABLE IMAP4rev2` и
`ENABLE UTF8=ACCEPT`; в строгом профиле срабатывает только `ENABLE UTF8=ACCEPT`,
тогда как `ENABLE IMAP4rev2` и `ENABLE UTF8=ONLY` игнорируются с пустой строкой
`* ENABLED`, а клиент всё равно отправляет `ENABLE UTF8=ACCEPT` по RFC 9755 §7.
QUOTA и METADATA - PARTIAL: QUOTA отдаёт только ресурс `STORAGE` в единицах по
1024 октета и никогда не принимает `SETQUOTA`; METADATA реализует `GETMETADATA` и
`SETMETADATA` без options по entry `/private/` и `/shared/`. LIST-EXTENDED,
LIST-STATUS, LITERAL+ и MULTIAPPEND объявляются вместе со своими wire-путями.
Plaintext listener без TLS также отвечает `PRIVACYREQUIRED` на
LOGIN/AUTHENTICATE.

При live-доставке все уже selected sessions получают собственный `\Recent`.
Первый последующий SELECT атомарно забирает durable кандидат; следующий SELECT
его не видит. Такое детерминированное правило находится в разрешённой RFC 3501
неоднозначности для нескольких одновременно открытых соединений.

IMAP4rev2 и UTF8=ONLY объявлены, а не сертифицированы. Названные границы двух
профилей:

- После `ENABLE IMAP4rev2` сессия применяет реализованное подмножество rev2: CHECK
  получает tagged BAD по RFC 9051 Appendix A, SEARCH отвечает ESEARCH с неявным
  ALL и всегда присутствующим COUNT, unsolicited LIST с OLDNAME выдаётся для
  NFC-переименованного mailbox, COPY оставляет COPYUID в tagged OK, а MOVE шлёт
  его untagged до строк EXPUNGE, EXAMINE завершается `[READ-ONLY]`. Устаревшие
  rev1-ответы (`STATUS RECENT`, `LSUB`, `SEARCH NEW`, `* n RECENT`, `\Recent`)
  остаются доступными по RFC 9051 Appendix E.
- `OLDNAME` выдаётся только для SELECT и EXAMINE; SHOULD RFC 9051 §6.3.9.7 для
  CREATE, DELETE, RENAME и APPEND не реализован.
- LIST принимает multi-pattern union RFC 5258; legacy недекодируемый pattern LIST
  молча игнорируется с tagged OK по RFC 9051 §6.3.9, невалидный UTF-8 в UTF-8
  режиме получает tagged BAD, а multi-pattern LSUB или пустой `()` получают
  tagged BAD.
- ESEARCH в rev2 всегда включает COUNT, в том числе для пустого результата и
  `RETURN ()`, следуя нормативному MUST RFC 9051 §6.4.4 и §7.3.4; примеры в RFC
  местами опускают COUNT.
- Явный SEARCH CHARSET принимается после `ENABLE IMAP4rev2` (US-ASCII и UTF-8,
  неизвестный label получает `NO [BADCHARSET (US-ASCII UTF-8)]`). После
  `ENABLE UTF8=ACCEPT` без rev2 он получает tagged BAD по RFC 9755 §3. Строгий
  профиль описывает rev1 и отвечает на SEARCH legacy формой `* SEARCH`.
- В строгом профиле гейт `NO [CANNOT] ENABLE UTF8=ACCEPT required` действует в
  authenticated state для всех команд, кроме CAPABILITY, ID, NOOP, LOGOUT, ENABLE,
  STARTTLS, LOGIN, AUTHENTICATE и неподдерживаемых глаголов. Старт литерала APPEND тоже освобождён от самого
  гейта: синхронизирующий литерал APPEND, SEARCH или mailbox-аргумента отклоняется
  сразу tagged-ответом без запроса continuation, а несинхронизирующий литерал
  вычитывается и затем отклоняется гейтом. Команды до аутентификации сохраняют
  обычные state-ошибки, потому что RFC 9755 §5 не расширяет LOGIN.
- После `ENABLE UTF8=ACCEPT` в строгом профиле строка modified UTF-7 вроде
  `&ZcWITA-` трактуется как буквальное ASCII имя mailbox и не декодируется.

Строгий профиль не объявляет и не принимает IMAP4rev2, потому что RFC 9755 не
расширяет rev2 и требует `ENABLE UTF8=ACCEPT`, что конфликтовало бы с семантикой
rev2. Не заявлены CONDSTORE, QRESYNC, COMPRESS, SORT и THREAD.
Базовые SEARCH keys RFC 9051 распознаются и оцениваются, но дополнительные
SEARCH/ESEARCH расширения и полный формальный профиль SEARCH остаются вне
заявленного покрытия. Отсутствующие возможности не маскируются пустым успешным
результатом.

### Границы разбора команд и обработка ошибок

Parser выдаёт типизированный отказ для лишних аргументов у CAPABILITY, LOGOUT,
NOOP, IDLE и STARTTLS. Tagged BAD содержит читаемый текст причины: пустой
resp-text допустим в RFC 9051, но стандартный Python imaplib аварийно завершает
разбор ответа с пустым BAD, поэтому проверяется и межклиентская совместимость.
Quoted-pair в quoted-string текущего IMAP4rev1 профиля допускает только `\"`
и `\\`; произвольный `\x` теперь лексически отвергается, а исходный tag
сохраняется в tagged BAD. До ENABLE legacy quoted-string отвергает raw
high-bit characters; после ENABLE UTF-8 разрешён в quoted-string, но не в
atom. Синхронизирующий
SEARCH literal обрабатывается отдельно от legacy atom/quoted-string: UTF-8
BODY/UID literals и пустой literal проверены независимым STARTTLS клиентом.
High-bit characters внутри atom отвергаются tagged BAD, пока UTF8=ACCEPT не
включён; это проверено unit и независимым STARTTLS acceptance. После ENABLE
UTF-8 допустим только в quoted-string, а malformed UTF-8 и запрещённые C0/C1
mailbox scalars должны получать tagged BAD; их независимая STARTTLS acceptance
покрывает также восстановление сессии через NOOP. Последовательные
synchronizing literals в одном SEARCH HEADER, включая два continuation, также
проверены; хвостовая pipelined команда сохраняется. Unit и wire acceptance
подтвердили tagged BAD и выполнение NOOP после ошибки. UTF8=ACCEPT рекламируется через CAPABILITY
и переключается через ENABLE; стандартный профиль также объявляет IMAP4rev2, а строгий профиль
объявляет UTF8=ONLY, с границами из
[Рекламируемый профиль и заявленные ограничения](#рекламируемый-профиль-и-заявленные-ограничения).
Разделителем command grammar считается только RFC `SP`: HTAB не превращается
в пробел между tag и verb, а CTL в atom отвергаются. HTAB остаётся допустимым
в quoted-string, тогда как NUL/CR/LF там отклоняются. Эти границы покрыты
unit-тестом; независимый STARTTLS acceptance подтвердил tagged BAD на TAB между
tag и NOOP и последующий успешный NOOP.
Если строка команды не декодируется как UTF-8, reactor сохраняет безопасный
ASCII tag перед ответом BAD; повреждённый UTF-8 внутри самого tag использует
untagged fallback, не отражая недоверенные bytes. Независимый STARTTLS
black-box проверил tagged BAD на malformed UTF-8 quoted LOGIN, untagged BAD
для повреждённого tag без отражения octets и успешный NOOP после ошибок.
При восстановлении tag применяется именно грамматика `tag = 1*<ASTRING-CHAR
except "+">`: закрывающая скобка допустима как `resp-special`, тогда как plus
запрещён. Это не совпадает с грамматикой atom и проверяется отдельными cases.
Само исправление не меняет рекламируемый профиль.

## EAI UTF-8 extension: RFC 9755 audit

### Стандарт UTF-8 режима и позиция сервера

Актуальный стандарт для UTF-8 режима IMAP4rev1 -
[RFC 9755](https://www.rfc-editor.org/rfc/rfc9755.html), опубликованный в 2025
году и заменивший RFC 6855. Он не расширяет IMAP4rev2: RFC 9051 уже включает
этот функциональный набор. Сервер реализует режим в двух процессных профилях:
стандартный профиль объявляет `UTF8=ACCEPT` рядом с `IMAP4rev2`, а строгий
профиль `imap_utf8_only = true` объявляет `UTF8=ONLY` без `IMAP4rev2` и
`UTF8=ACCEPT`. Живой прогон 2026-12-20 выполнил оба профиля; строки таблицы ниже
фиксируют покрытые пути и оставшиеся границы.

### Таблица обязательств RFC 9755

| Обязательство RFC 9755 | Текущее состояние | Что требуется для PASS |
|---|---|---|
| Capability и ENABLE | Стандартный профиль объявляет `UTF8=ACCEPT` и `IMAP4rev2`; строгий профиль объявляет только `UTF8=ONLY` и `IMAP4rev1`. Independent STARTTLS проверяет discovery до TLS, после TLS/LOGIN и после ENABLE в обоих профилях; `ENABLE UTF8=ACCEPT` после аутентификации активирует session mode и возвращает `* ENABLED UTF8=ACCEPT`, тогда как в строгом профиле `ENABLE IMAP4rev2` и `ENABLE UTF8=ONLY` игнорируются с пустой строкой `* ENABLED`, а CAPABILITY не меняется после ENABLE. Сквозной тест подтверждает APPEND отказ до ENABLE и успех после, UTF-8 mailbox CREATE/LIST и UTF-8 ENVELOPE; NFC output для LIST/LSUB/STATUS и исторических aliases проверены отдельными acceptance; mailbox validator отвергает unassigned points из Unicode 17.0.0 | Закрыть оставшиеся response paths из [Рекламируемый профиль и заявленные ограничения](#рекламируемый-профиль-и-заявленные-ограничения); до этого stage items T467 и T468 остаются PARTIAL |
| UTF-8 quoted-string | Mode-aware lexer включается session ENABLE; independent wire тест подтверждает BAD для UTF-8 CREATE до ENABLE и успешные mailbox commands после него. FETCH ENVELOPE и MIME строки BODY/BODYSTRUCTURE используют RFC 3501 literals до ENABLE и quoted UTF-8 после него; независимый STARTTLS acceptance проверил оба ответа, включая RFC 2231 filename/параметры и decoded Content-Description. Malformed UTF-8, C0/C1 controls и UTF-8 atom получают BAD, за которым проходит NOOP | Проверить оставшиеся IMAP response string paths и полный набор RFC 9755 |
| Имена mailbox | CREATE/DELETE/RENAME, SUBSCRIBE/UNSUBSCRIBE, APPEND, STATUS, COPY/MOVE, UID COPY/MOVE и LIST/LSUB используют mode-aware parser; независимый STARTTLS client проверил mutation и transfer между UTF-8 именами, включая tagged COPYUID и совпадение RFC822 bytes. Unicode 17 NFC применяется к новым именам и output. Существующие decomposed folder journals не переписываются: Store разрешает NFC-equivalent alias по stable folder ID; полный Store reopen подтверждает сохранение прежних mailbox bytes. Ambiguous canonical aliases отклоняются. CREATE с unassigned U+0378 получает BAD; unassigned scalars проверяются по Unicode 17.0.0 | Оставшиеся response paths требуют acceptance; RFC 9755 profile gate ещё не закрыт |
| Ответы с именами mailbox | LIST/LSUB/STATUS выбирают modified UTF-7 в Legacy и NFC UTF-8 quoted output после ENABLE; independent wire tests проверили LIST/LSUB/STATUS и composed output для старой decomposed folder записи; комбинированный `LIST RETURN STATUS` после ENABLE проверил соседство ответов, UTF-8 mailbox и запрошенные числовые поля; после `ENABLE IMAP4rev2` unsolicited LIST при SELECT/EXAMINE несёт `OLDNAME` с исходным написанием для NFC-переименованного имени, а без rev2 `OLDNAME` не выдаётся (независимый живой прогон 2026-12-20). NAMESPACE пока выдаёт только пустой personal prefix | Сохранять legacy представление для не включённого клиента; проверить namespace/shared prefixes, когда такие имена появятся |
| APPEND internationalized headers | Independent Python `imaplib` STARTTLS acceptance подтверждает NO и пустой INBOX до ENABLE, затем APPENDUID и точное RFC822 FETCH совпадение байтов после ENABLE; четыре unit tests покрывают UTF-8 header, high-bit body, empty headers и отсутствие разделителя | Сохранить acceptance при полном profile gate; отдельно проверить malformed header policy, mailbox mode и CAPABILITY вместе с остальными RFC 9755 обязательствами |
| SEARCH charset | После `ENABLE UTF8=ACCEPT` без rev2 сервер отвечает BAD на явный CHARSET в выбранном mailbox state; независимый STARTTLS клиент проверил `CHARSET UTF-8` и смешанный регистр `cHaRsEt uTf-8`, затем успешно выполнил implicit UTF-8 SEARCH ALL и нашёл письмо по `SUBJECT "café"`. После `ENABLE IMAP4rev2` явный CHARSET разрешён по RFC 9051 §6.4.4: независимый живой прогон 2026-12-20 отправил `CHARSET UTF-8` и получил OK, а `CHARSET KOI8-R` получил `NO [BADCHARSET (US-ASCII UTF-8)]`. Unit проверяет отказ до store routing | RFC 9755 SHOULD: сохранять BAD для любого явно указанного CHARSET в rev1 UTF-8 режиме; после rev2 следовать правилам CHARSET RFC 9051; сохранить evaluator behavior для остальных criteria |
| LOGIN и SASL | LOGIN использует legacy IMAP string grammar; AUTHENTICATE PLAIN отдельный typed путь | Не расширять LOGIN для UTF-8 credentials; UTF-8 identity передавать через AUTHENTICATE и отдельно проверять identity policy |
| message/global | Независимый STARTTLS клиент включил `UTF8=ACCEPT` до APPEND и подтвердил `MESSAGE/GLOBAL`, encoded `BODY[1]`, decoded nested BODY/BINARY sections и исходный RFC822 literal byte-exact | Сохранить это поведение при оставшихся IMAP profile changes; RFC 9755 для IMAP4rev1 разрешает BODYSTRUCTURE как `message/rfc822` либо RFC 3501 вариант |
| UTF8=ONLY | Реализован как строгий профиль `imap_utf8_only = true`: `UTF8=ONLY` объявляется, `IMAP4rev2` и `UTF8=ACCEPT` нет. Он подразумевает UTF8=ACCEPT, и клиенты всё равно отправляют `ENABLE UTF8=ACCEPT`. Независимый живой прогон 2026-12-20 проверил токены CAPABILITY до TLS, после TLS/LOGIN и после ENABLE, гейт `NO [CANNOT] ENABLE UTF8=ACCEPT required` для UTF-8-зависимых команд до ENABLE, отказ синхронизирующего APPEND literal без continuation, игнорирование `ENABLE UTF8=ONLY` и `ENABLE IMAP4rev2`, отказ `CHARSET UTF-8` после ENABLE, legacy ответ `* SEARCH` и буквальное ASCII чтение строки modified UTF-7 `&ZcWITA-` | Закрыть названные границы в [Рекламируемый профиль и заявленные ограничения](#рекламируемый-профиль-и-заявленные-ограничения); до этого stage item T468 остаётся PARTIAL |

### Открытые обязательства RFC 9755 и UTF8=ONLY

`UTF8=ACCEPT` рекламируется в стандартном профиле, а `UTF8=ONLY` в строгом
профиле после проверки их capability-контрактов и режимных wire-путей. Живой
прогон 2026-12-20 выполнил оба профиля на Linux runtime: стандартный прогон
подтвердил токены capability, переходы ENABLE, rev2-формы ESEARCH, правила явного
CHARSET, размещение COPYUID и OLDNAME; строгий прогон подтвердил гейт
`NO [CANNOT]`, отказ синхронизирующего literal, игнорирование `ENABLE UTF8=ONLY`
и `ENABLE IMAP4rev2`, отказ явного CHARSET, legacy ответ `* SEARCH` и буквальное
ASCII чтение строки modified UTF-7. Строки T467 и T468 в `docs/acceptance.tsv`
фиксируют прогон как PARTIAL, потому что границы профиля из
[Рекламируемый профиль и заявленные ограничения](#рекламируемый-профиль-и-заявленные-ограничения)
остаются открытыми. См.
[RFC 5198](https://www.rfc-editor.org/rfc/rfc5198.html) для Net-Unicode
нормализации, BOM и стабильности Unicode-таблиц. RFC 9755 Sections 3-7
являются нормативным источником для оставшихся обязательств.

---

[Навигация по документации](README.md) · [Статус проекта](./STATUS.md) · [README](../../README.md)
