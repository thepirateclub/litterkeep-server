# Sieve и ManageSieve

> **О документе.** Профиль Sieve и ManageSieve: рекламируемая capability, RFC 5229 и RFC 5228, приёмка по независимым peers.
>
> Навигация по документации - [docs/ru/README.md](README.md), сводная готовность - [STATUS.md](./STATUS.md).

## Оглавление

- [Профиль сервера и рекламируемые расширения](#профиль-сервера-и-рекламируемые-расширения)
- [Аутентификация ManageSieve: PLAIN и SCRAM](#аутентификация-managesieve-plain-и-scram)
- [Фрейминг literals и TLS negotiation](#фрейминг-literals-и-tls-negotiation)
- [Управление каталогом скриптов: SETACTIVE, DELETESCRIPT, RENAMESCRIPT](#управление-каталогом-скриптов-setactive-deletescript-renamescript)
- [Лексика команд, строковые значения и имена скриптов](#лексика-команд-строковые-значения-и-имена-скриптов)
- [Квоты каталога и обработка ошибок исполнения](#квоты-каталога-и-обработка-ошибок-исполнения)
- [RFC 3894 copy и повторный fileinto](#rfc-3894-copy-и-повторный-fileinto)
- [RFC 5230 vacation action и оставшиеся RFC-пробелы](sieve-vacation.md) - отдельный документ со своим профилем и оглавлением

### Профиль сервера и рекламируемые расширения

Есть bounded parser/executor для обязательного профиля, fileinto, redirect,
keep/discard, header/address/size tests и diagnostics. ManageSieve поддерживает
STARTTLS, SASL PLAIN, SCRAM-SHA-1 and SCRAM-SHA-256, literals, CHECKSCRIPT, PUTSCRIPT, LISTSCRIPTS, GETSCRIPT,
SETACTIVE, DELETESCRIPT и RENAMESCRIPT.

Выверенный список рекламируемых extensions и выбранные gaps современных RFC
сведены в [отдельный inventory](sieve-extension-audit.md); capability не
объявляет неподдержанные actions/tests.

### Аутентификация ManageSieve: PLAIN и SCRAM

RFC 5804 §2.1 string initial-response для AUTHENTICATE PLAIN теперь принимает
и в bounded client-to-server literal форме. Literal проходит через ту же
TLS-before-auth политику; независимая Linux проверка до TLS подтверждает
разбор аргумента ответом `NO "encryption required"`, но не проверяет пароль.
SCRAM-SHA-1 подключён к TLS-only capability и ManageSieve AUTHENTICATE.
Независимый Python TLS peer проверяет client proof, server signature, отказ
неверного proof и последующий NOOP. Litterkeep app interoperability и STARTTLS
SCRAM wire acceptance не проверялись.

RFC 5804 §2.1 challenge/response flow для PLAIN тоже поддержан: отсутствие
initial-response приводит к пустому quoted challenge; ответ может быть quoted
строкой либо bounded client literal, а `*` отменяет exchange. T262 проверил
non-synchronizing literal response независимым Linux STARTTLS peer. T275 отдельно
проверил synchronizing literal после challenge: клиент получил обязательный
continuation до отправки payload и затем успешно аутентифицировал Bob. Проверен
также повторный вход после отмены. Полное соответствие ManageSieve SASL всё ещё
не достигнуто. T327 добавил typed bounded-worker доступ к verifier через
единственного владельца Accounts.
Собственные SHA-1/HMAC-SHA-1/PBKDF2 модули теперь связаны в SCRAM StoredKey и
ServerKey derivation. Полный пример RFC 5802 §5.1 подтверждает client proof и
server signature, а iteration/salt границы ограничены до дорогого KDF вызова.
Argon2 verifier сам по себе не является SCRAM verifier. SASLprep,
Argon2 `.phc2` account storage и безопасная legacy `.phc` миграция реализованы;
T317 подтверждает legacy-переход независимым SMTP TLS клиентом, но это не
проверка ManageSieve SASL. T319 добавил crypto primitive проверки SCRAM proof и
вычисления server signature. T320 добавил versioned случайно salted sidecar для
новых аккаунтов и строгую загрузку verifier. T321 backfill-ит sidecar для
существующего `.phc2` только после успешного парольного входа; legacy `.phc`
миграция также публикует SCRAM sidecar. T322 добавил bounded syntax parser;
T323 исправил его ASCII-only value restriction согласно RFC 5802 §7 и добавил
typed client-first parser с `n,,`, SASLprep username, nonce и optional
extensions. Server-first/client-final/server-final semantic parsing и SASL
state machine подключены в T328. T324 добавил server-first builder, T325
client-final verifier, а T326 typed server-final message. T328 подключил
ManageSieve session/reactor и проверил SHA-1 exchange независимым TLS peer;
на checkpoint T328 SHA-256/PLUS ещё не реализованы. Детали текущего состояния
записаны в [учёте зависимостей](dependencies.md).

Текущий профиль рекламирует SCRAM-SHA-256 и, при доступном TLS 1.3 exporter,
SCRAM-SHA-256-PLUS; оба используют отдельный SHA-256 verifier sidecar и Accounts owner worker.
Независимые Linux peers по implicit TLS и STARTTLS сверяют server signature,
неверный proof, UNAUTHENTICATE и повторную работу сессии; STARTTLS путь также
проверяет пустой SASL список до upgrade и capability после него. Это не проверка
Litterkeep app. Отдельный Rustls peer проверяет PLUS по живому implicit-TLS
socket и сверяет server signature; proof вычисляется общими SHA/HMAC/PBKDF2
helpers проекта, поэтому криптографическая реализация не независима. TLS 1.3 `tls-exporter` проверен
между rustls endpoints и используется ManageSieve только после завершённого
TLS 1.3 handshake.

### Фрейминг literals и TLS negotiation

Для client-to-server literals receiver сначала читает ровно объявленное число
octets, затем обязательный CRLF конца command line; только после него начинает
разбор следующей pipelined команды. Это соответствует framing из RFC 5804
§§1.1 и 4. Конечный string argument не считается завершённым сразу после
payload. Независимый Linux STARTTLS wire-тест подтвердил ожидание разделителя и
сохранение следующей команды; интеграция с клиентом Litterkeep этим тестом не
проверялась. См. [RFC 5804](https://www.rfc-editor.org/rfc/rfc5804.html).

ManageSieve TLS negotiation follows RFC 5804 §§1.7, 2.2: before STARTTLS the
server advertises an empty SASL mechanism list, then after TLS it reissues the
capability block with SASL PLAIN and without STARTTLS. The same refreshed block
is sent after successful AUTHENTICATE and includes the authenticated OWNER;
explicit CAPABILITY preserves OWNER. Repeated STARTTLS is rejected in both
authenticated and unauthenticated encrypted sessions. Independent Linux
socket acceptance verifies greeting, explicit CAPABILITY, TLS transition,
PLAIN authentication and the post-auth transition. Implicit-TLS greeting is
unit-tested; separate implicit-TLS network acceptance and Litterkeep client
interoperability remain unverified. Capability generation always returns
`VERSION "1.0"` with `IMPLEMENTATION` and `SIEVE`, as required for a server
implementing this RFC version; unit and Linux socket tests check the greeting
and common post-transition capability path. The recommended RFC 5804
`UNAUTHENTICATE` extension is advertised in all states. Its command resets the
ManageSieve FSM and the reactor's separate authenticated-account owner, keeps
TLS active, and returns the refreshed capabilities without OWNER. Unit tests
and the independent TLS socket acceptance verify command denial after the
transition and successful reauthentication on the same TLS session.
RFC 5804 §2.13 NOOP is accepted before
authentication; an optional quoted tag is returned in the required `(TAG
"...")` response code with quoted-string escaping. Unit tests and the
independent `tests/blackbox/managesieve_noop_tag.py` Linux socket acceptance
verify untagged/tagged NOOP, escaping and LOGOUT. NOOP literal tags are
supported in synchronizing and non-synchronizing forms, while other command
literal arguments remain unverified. RFC 5804 §2.1 mechanisms PLAIN and
SCRAM-SHA-1 are advertised after TLS. T328 independently verified SCRAM
client proof, server signature, invalid-proof response, and subsequent NOOP
recovery over implicit TLS. STARTTLS SCRAM and Litterkeep app interoperability
remain unverified.

### Управление каталогом скриптов: SETACTIVE, DELETESCRIPT, RENAMESCRIPT

RFC 5804 §2.8 requires `SETACTIVE` to carry an `active-sieve-name`; the empty
string disables active filtering. The parser now rejects a missing argument and
maps `""` to the store's `None` deactivation value, while non-empty script names
remain unchanged. Parser tests cover missing, empty, ordinary and extra
arguments; the independent NOOP wire scenario also asserts that missing
`SETACTIVE` is rejected as a syntax error. RFC 5804 §2.8 additionally says
disabling with an empty string while no script is active is not an error, and
recommends `NONEXISTENT` for an unknown script. Store missing-script errors now
retain a typed cause; ManageSieve returns `NO (NONEXISTENT)` without changing
the original `NotFound` kind used internally. Independent Linux TLS acceptance
`tests/blackbox/managesieve_setactive.py` verifies empty deactivation before
activation, unknown-name rejection, activation in LISTSCRIPTS, deactivation of
that active script, idempotent empty deactivation, and deletion after disable.
This checks the server and Store owner, not Litterkeep app interoperability.

RFC 5804 §2.10 forbids deleting the active script and recommends the `ACTIVE`
response code. The Store now carries a typed active-script failure to the
ManageSieve completion layer, which replies `NO (ACTIVE)` without mutating the
catalog. The same independent TLS scenario attempts DELETESCRIPT while the
script is active, confirms the error and unchanged ACTIVE listing, then
deactivates and successfully deletes it. This is server/store wire coverage,
not Litterkeep app interoperability.

RFC 5804 §2.11 recommends `ALREADYEXISTS` when RENAMESCRIPT targets an
existing script and permits renaming the active script while keeping it active
under its new name. Typed Store collision errors now produce
`NO (ALREADYEXISTS)`; Store reopen coverage verifies collision atomicity and
durable active-name transfer. Independent Linux TLS acceptance
`tests/blackbox/managesieve_rename.py` verifies the exact collision response,
both original scripts after rejection, then activates and renames one script
and confirms its bytes and ACTIVE projection. This is not Litterkeep app
interoperability.

### Лексика команд, строковые значения и имена скриптов

ManageSieve command tokenization now rejects malformed quoted strings instead
of silently dropping an invalid suffix: unterminated strings and unsupported
backslash escapes become syntax errors. Parser regression and independent
Linux wire acceptance in `tests/blackbox/managesieve_noop_tag.py` verify both
forms while retaining valid NOOP tag behavior. T328 has since implemented and
independently wire-tested the required SCRAM-SHA-1 mechanism. SCRAM-SHA-256/PLUS,
STARTTLS SCRAM acceptance and Litterkeep app interoperability remain open.

RFC 5804 §1.2 and §4 define command string values as quoted or literal. The
NOOP optional tag accepts bounded sync and non-sync literal-c2s forms;
independent Linux wire acceptance checks the continuation exchange, direct
non-sync payload, exact TAG echoes and pipeline preservation. GETSCRIPT,
DELETESCRIPT and SETACTIVE also accept final sync/non-sync literal-c2s values.
The zero-octet SETACTIVE literal maps to the same disable state as a quoted
empty string. Linux unit and wire checks cover command conversion and framing.
PUTSCRIPT accepts a literal script name followed by quoted or literal source;
both synchronization modes are covered by Linux unit tests and independent
wire coverage exercises sync name plus quoted source and non-sync name plus
non-sync source with a pipelined NOOP. An additional independent TLS acceptance
uses a non-sync literal name plus sync source, then performs successful
RENAMESCRIPT with two non-sync literal names and activates the result. After a
server restart against the same Store, LISTSCRIPTS preserves the renamed ACTIVE
entry and GETSCRIPT returns byte-identical source. This proves the tested
literal mutation and persistence paths, not every command string position or
Litterkeep application interoperability. RENAMESCRIPT receiver unit tests also
cover mixed forms, empty quoted old name and pipeline preservation.
HAVESPACE accepts a literal name plus one strict decimal size; independent wire
coverage confirms parser/state handling before authentication and pipeline
preservation, not the authenticated quota response. RFC 5804 §2.1 declares both
AUTHENTICATE mechanism and optional initial response as strings, so either may
use quoted or literal framing. The receiver now accepts a quoted or sync/non-sync
literal PLAIN mechanism followed by no response, a quoted response, or a
sync/non-sync literal response. It consumes the complete command before
returning the typed unsupported-mechanism result, preserving a pipelined NOOP.
Linux unit coverage exercises a synchronizing mechanism, and independent TLS
wire acceptance now separately checks synchronizing literal mechanism and
response: the server sends a continuation after each marker, then authenticates
Bob. The same peer rejects a literal CRAM response and successfully executes
the following NOOP. The previous non-synchronizing literal/literal combination
also passed independent wire acceptance.
Other command string positions not listed above remain unverified or unsupported.

RFC 5804 §1.6 ManageSieve script names now reject C0/C1 controls, U+2028/U+2029,
a leading BOM, and Unicode 17.0.0 unassigned scalars. The server accepts the
required 128 Unicode-character boundary (up to 512 UTF-8 octets) and does not
impose a filesystem-style slash restriction. `LISTSCRIPTS` emits names as
quoted strings with quote and backslash escaped, so a stored name cannot forge
another response line. Rust unit checks and an independent STARTTLS client
verify Unicode/special-character round-trip, CRLF/control rejection, the
128/129 boundary, and exact listing bytes. This does not claim complete
Net-Unicode NFC is now applied to stored and transmitted script names. Incoming
decomposed names remain accepted and resolve through their NFC alias. Legacy
catalogs are normalized in memory; canonical-name collisions fail closed rather
than silently dropping a script. RFC 5198 private-use guidance remains
outstanding, as does Litterkeep app interoperability.
See [RFC 5804 §1.6](https://www.rfc-editor.org/rfc/rfc5804.html#section-1.6)
and [RFC 5198 §2](https://www.rfc-editor.org/rfc/rfc5198.html#section-2).

### Квоты каталога и обработка ошибок исполнения

ManageSieve script count, per-script byte size and serialized account catalog
are bounded in the Store. RFC 5804 §1.5 requires a `NO` response containing
the `QUOTA` response code when an imposed quota rejects a command. Store quota
failures now retain a typed source marker across the owner boundary, and
mutation completion maps only that marker to `NO (QUOTA)`; even a filesystem
`StorageFull` error retains the generic failure response. Store tests exercise the
script-count boundary and reactor response tests distinguish quota from disk
errors. Independent Linux TLS acceptance
`tests/blackbox/managesieve_quota.py` uploaded 16 scripts, checked that the
17th receives exact `NO (QUOTA) "quota exceeded"`, and verified LISTSCRIPTS
still returns exactly the original 16. This does not verify Litterkeep client
interoperability.

При runtime error частичный план доставки отбрасывается атомарно и применяется
только implicit keep; committed diagnostic хранит account, версию скрипта,
transaction ID и тип ошибки. Offline-команда `sieve-errors <data-dir>
<account>` печатает TSV с колонкой `outcome=implicit-keep-only`, явно отражая
отсутствие частично применённых Sieve actions. Store regression проверяет
durable диагностику и fallback после повторного открытия; CLI unit regression
проверяет строку отчёта. Независимый сетевой сценарий подтверждает implicit
keep при redirect-limit и redirect-loop; после остановки сервера команда
запущена на тот же persistent store и подтвердила обе committed строки CLI.
Сервер теперь публикует действующую границу `MAXREDIRECTS "16"` в каждом
ManageSieve capability block. Capability и executor используют один
`MAX_REDIRECTS_PER_EVALUATION`; unit boundary test подтверждает 16 успешных
действий и отказ на 17-м.

### RFC 3894 copy и повторный fileinto

RFC 3894 `copy` реализован для `fileinto` и `redirect`; скрипт обязан явно
заявить `require "copy"`, а `fileinto` дополнительно требует `fileinto`.
`fileinto :copy` и `redirect :copy` добавляют действие, не отменяя implicit
keep. Unit tests проверяют capability gating и взаимодействие с последующим
`discard`. Независимый ManageSieve -> SMTP -> IMAP acceptance проверяет
`fileinto :copy`: полные RFC822 bytes в INBOX и `Invoices` совпадают. Новый
`tests/blackbox/sieve_redirect_copy_peer.py` активирует `redirect :copy` через
ManageSieve, проверяет исходную локальную копию через Bob IMAP, останавливает
единственного Store owner и дренирует durable job к независимому SMTP peer.
Peer envelope, точные RFC822 bytes, MIME attachment и его decoded octets
совпадают с локальной копией. Проверен независимый тестовый peer, не Litterkeep
или произвольный сторонний MTA. Правило сверено с RFC 3894 §3.

Повторный `fileinto` в одну папку не считается ошибкой и не создаёт второго
экземпляра письма согласно RFC 5228 §2.10.3. Store-level regression проверяет
сохранение единственной ссылки после restart; независимый ManageSieve -> SMTP
-> IMAP acceptance исполняет два одинаковых `fileinto :copy`, читает обе
папки и сверяет точные RFC822 bytes.

---

[Навигация по документации](README.md) · [Статус проекта](./STATUS.md) · [README](../../README.md)
