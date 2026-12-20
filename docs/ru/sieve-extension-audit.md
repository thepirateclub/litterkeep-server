# Инвентарь современных расширений Sieve

> **О документе.** Инвентарь современных расширений Sieve: что рекламируется, что реализовано внутри, что не начато.
>
> Навигация по документации - [docs/ru/README.md](README.md), сводная готовность - [STATUS.md](./STATUS.md).

## Оглавление

- [Область инвентаря и рекламируемый capability](#область-инвентаря-и-рекламируемый-capability)
- [Статус расширений и следующие необходимые границы](#статус-расширений-и-следующие-необходимые-границы)
- [Позиция сервера и история реализации](#позиция-сервера-и-история-реализации)
- [RFC 5229 Variables: byte-exact профиль](#rfc-5229-variables-byte-exact-профиль)
- [RFC 5228 encoded-character: byte-exact профиль](#rfc-5228-encoded-character-byte-exact-профиль)
- [RFC 5173 body: ограниченный профиль](#rfc-5173-body-ограниченный-профиль)
- [Историческая запись T421-T429](#историческая-запись-t421-t429)
- [Развитие VariableStore и matcher backtracking](#развитие-variablestore-и-matcher-backtracking)
- [Базовый RFC 5228: адресные списки](#базовый-rfc-5228-адресные-списки)

### Область инвентаря и рекламируемый capability

Дата сверки: 2026-09-29. Инвентарь ограничен расширениями, заметно меняющими
совместимость с современными Sieve clients. Он не является полным перечнем
IANA registry и не заменяет отдельные acceptance для каждого расширения.

Реальный `SIEVE` capability из `src/managesieve/session.rs`:
`fileinto subaddress envelope copy vacation vacation-seconds imap4flags mailbox mboxmetadata special-use variables encoded-character body`.
Проверка capability unit-тестом подтверждает именно этот список. Расширение
считается поддержанным только когда оно рекламируется и имеет parser,
валидацию, typed execution semantics и профильные тесты.

Решение от 2026-12-20 (T471): после перехода на byte-exact профиль RFC 5229 и
октетные границы AST/runtime вместо текстового `VariableStore` рекламируются
и `variables`, и `encoded-character`. Остающаяся граница - живой ManageSieve
wire-прогон с сырыми октетами и сторонний клиент; реклама этого не заявляет.

Решение от 2026-12-20 (T472): `body` рекламируется после добавления
ограниченного профиля RFC 5173 с `:raw`, `:content` и `:text`, MIME-aware
обходом частей, запретом обновления match captures и бюджетами сканирования и
glob на исполнение. Остающаяся граница - живой ManageSieve wire-прогон со
скриптом body, сторонний клиент и формальный conformance corpus; реклама
этого не заявляет.

### Статус расширений и следующие необходимые границы

| Capability | RFC | Статус в litterkeep | Следующая необходимая граница |
|---|---|---|---|
| `fileinto` | RFC 5228 | Реализовано, рекламируется | Сценарии `:create` покрыты рекламируемой capability `mailbox`; современные mailbox selectors остаются за пределами базовой поддержки. |
| `subaddress` | RFC 3598 | Реализовано, рекламируется | Проверить все допустимые recipient-part варианты и межклиентские адресные соглашения. |
| `copy` | RFC 3894 | Реализовано, рекламируется | Проверить комбинации с actions и доставкой на независимом профиле. |
| `vacation-seconds` | RFC 6131 | Реализовано, рекламируется | Остальные границы vacation и взаимодействие с расширениями требуют отдельного профиля. |
| `variables` | [RFC 5229](https://www.rfc-editor.org/rfc/rfc5229.html) | Реализовано, рекламируется: `set` со всеми шестью modifier-ами, тест `string`, область видимости скрипта, match captures и раскрытие во время выполнения в строках условий и действий, целях `fileinto`/`redirect`, строках `vacation`, metadata и special-use атрибутах, comparator и envelope-part селекторах; значения и captures хранятся как октеты, строгий UTF-8 только на текстовых границах выполнения; `:length` считает валидные UTF-8 scalar values и каждый некорректный октет за один символ; decimal-ссылка на capture, переполняющая машинный индекс, отвергается при загрузке | Живой ManageSieve wire-прогон со скриптом variables и сторонний клиент остаются за пределами профиля; у namespace `variables.*` нет записываемых членов. |
| `encoded-character` | [RFC 5228 §2.4.2.4](https://www.rfc-editor.org/rfc/rfc5228.html#section-2.4.2.4) | Реализовано, рекламируется: регистрозависимый `require "encoded-character"` декодирует `${hex:...}` в произвольные октеты и `${unicode:...}` в UTF-8 scalar values в строковых token-ах после quoted escape и dot-unstuffing, до раскрытия переменных; malformed-последовательности остаются буквальными, нескалярное Unicode-значение и раскодированное не-UTF-8 значение в текстовом поле дают parse error | Живой ManageSieve wire-прогон с сырыми октетами и сторонний клиент остаются за пределами профиля; полный RFC conformance corpus не формализован. |
| `body` | [RFC 5173](https://www.rfc-editor.org/rfc/rfc5173.html) | Реализовано, рекламируется: `:raw` ищет в необработанном теле после первой пустой строки; `:text` - подмножество `:content "text"`; `:content` фильтрует MIME-части по типу или паре type/subtype с раскрытием `variables` в ключах и content types; совпадения не переходят границы частей, multipart-часть ищется в prologue и epilogue, `message/rfc822` и `message/global` в заголовке вложенного письма, остальные leaf-части в декодированных по transfer encoding байтах с приведением `text/*` к UTF-8 и локальным откатом на сырые байты; wildcard-ы не обновляют match variables; лимиты MIME 16 уровней и 256 частей, бюджет сканирования 8 размеров письма с границами 16-256 MiB и 16 миллионов общих glob-шагов | Живой ManageSieve wire-прогон со скриптом body и сторонний клиент остаются за пределами профиля; полный RFC conformance corpus не формализован; часть, которую не удалось декодировать, локально остаётся сырыми байтами вместо преобразованной строки. |
| `reject`, `ereject` | [RFC 5429](https://www.rfc-editor.org/rfc/rfc5429.html) | Не реализовано, не рекламируется | Нужна Sieve evaluation до SMTP принятия DATA для protocol-level refusal; post-accept DSN не эквивалентен `ereject`. |
| `imap4flags` | [RFC 5232](https://www.rfc-editor.org/rfc/rfc5232.html) | Реализовано, рекламируется: `setflag`, `addflag`, `removeflag`, `hasflag`, `keep :flags` и `fileinto :flags` пишут durable флаги и keywords mailbox link | Независимая клиентская совместимость и семантика флагов уже доставленного сообщения остаются за пределами профиля. |
| IMAP events | [RFC 6785](https://www.rfc-editor.org/rfc/rfc6785.html) | Не реализовано, не рекламируется | Требуется определённый event context для Sieve execution; сами IMAP-флаги уже даёт рекламируемое расширение `imap4flags`. |
| `mailboxid` | [RFC 9042](https://www.rfc-editor.org/rfc/rfc9042.html) | Не реализовано, не рекламируется | Требуются устойчивые mailbox OBJECTID, `:mailboxid` у `fileinto` и `mailboxidexists`. |
| Mailbox metadata | [RFC 5490](https://www.rfc-editor.org/rfc/rfc5490.html) | Реализовано, рекламируется: capability `mailbox` даёт `fileinto :create` и `mailboxexists`; `mboxmetadata` даёт `metadata` и `metadataexists` поверх долговечных аннотаций Store доставляемой учётной записи | Capability `servermetadata` из того же RFC, живой ManageSieve wire-прогон metadata-скрипта и клиентская совместимость остаются за пределами профиля. |
| Special-use delivery | [RFC 8579](https://www.rfc-editor.org/rfc/rfc8579.html) | Реализовано, рекламируется: `specialuse_exists` проверяет special-use атрибуты указанного ящика или ящиков учётной записи, а `fileinto :specialuse` выбирает ящик через типизированный каталог папок Store, предпочитает позиционный ящик по умолчанию, если атрибут назначен ему, и назначает атрибут ящику, созданному через `:create` после отката | Постоянные литералы атрибута проверяются при загрузке, поэтому недопустимый литерал отвергается раньше runtime-проверки RFC 8579 §4; подставленный шаблон проверяется во время выполнения. Живой ManageSieve wire-прогон и клиентская совместимость остаются за пределами профиля. |

### Позиция сервера и история реализации

RFC Editor указывает для RFC 5228 обновления RFC 5229, 5429, 6785 и 9042.
Таблица включает также RFC 5173 и базовые широко используемые extensions;
прочие стандарты Sieve, их dependencies и errata требуют дальнейшего аудита.
На дату этой записи корректная позиция сервера - частичная реализация с узким
списком рекламируемых extensions, не полный современный Sieve профиль.

T421 добавил в `src/sieve/matching/glob.rs` helper, который возвращает byte
captures для `*` и `?` по мере выполнения существующего whole-string matcher.
T422 подключил эти результаты к per-script execution state: capture zero
содержит совпавший вход, последующие captures следуют порядку wildcard-ов;
ошибочное сопоставление не перезаписывает состояние, а составные тесты
сохраняют обязательные порядок слева направо и short-circuit.

### RFC 5229 Variables: byte-exact профиль

**Состояние после T471.** `variables` рекламируется. Per-script
`VariableStore` хранит и раскрывает октеты: `set` проверяет константное имя,
однократно раскрывает текущие значения, применяет шесть modifier-ов в
RFC precedence и сохраняет результат. `:lower`, `:upper`, `:lowerfirst` и
`:upperfirst` меняют только буквы US-ASCII, `:quotewildcard` экранирует `*`,
`?` и `\`, а `:length` возвращает десятичное число символов, где валидный
UTF-8 scalar value считается одним символом, а каждый некорректный октет -
одним символом. Значения обрезаются до 4000 символов, хранится не более 128
имён, одно раскрытие ограничено 65536 символами; превышение лимита даёт
typed ошибку `VariableRuntime`. Ссылка разрешается за один проход: неизвестное
имя или недоступный индекс capture раскрываются в пустую строку, некорректная
ссылка остаётся буквальной, а `${variables.*}` не имеет записываемых членов,
тогда как неподдерживаемый namespace отвергается при загрузке скрипта.
Decimal-ссылки принимают ведущие нули; индекс в пределах машинного типа, но
вне текущего списка captures, раскрывается в пустую строку, а decimal-ссылка,
переполняющая машинный индекс, отвергается при загрузке скрипта.

Условия `header`, `address`, `envelope` и `exists` раскрывают свои строковые
аргументы прямо перед оценкой и только если скрипт требует `variables`;
`metadata`, `metadataexists`, `specialuse_exists` и `fileinto :specialuse`
делают так же. `fileinto`, `redirect` и все строковые поля `vacation`
раскрываются в точке action и повторно проходят проверки path, mailbox и MIME;
redirect по-прежнему проходит Store allowlist и hop limit. Comparator,
envelope-part и metadata/special-use селекторы раскрываются в точке условия и
повторно разбираются в поддерживаемые значения; неизвестный результат даёт
typed runtime error. Backslash quoting и декодирование RFC 5228
`encoded-character` идут до раскрытия переменных. Тест `string` сохраняет
пробелы, сравнивает октеты без lossy UTF-8, обновляет captures успешного
`:matches` и участвует в short-circuit.

Строгий UTF-8 нужен только там, где runtime-значение текстовое: имена
заголовков и адресов, имена заголовков в `exists`, comparator и envelope-part
селекторы, ящик и цель redirect, metadata и special-use атрибуты, а также
subject и отправитель `vacation`. Все остальные строки остаются произвольными
октетами через лексер, хранилище, сопоставление и действия. T443 добавил
ограниченный ManageSieve -> SMTP -> IMAP wire acceptance для dynamic
selectors, но он не покрывает сырые октеты и написан, когда capability ещё не
рекламировалась. Остающаяся граница - живой ManageSieve wire-прогон со
скриптом variables на сырых октетах, сторонний клиент и формальный RFC
conformance corpus.

### RFC 5228 encoded-character: byte-exact профиль

**Состояние после T471.** `encoded-character` рекламируется. Регистрозависимый
начальный `require "encoded-character"` включает `${hex:...}` как октеты и
`${unicode:...}` как UTF-8 scalar values во всех строковых token-ах после
quoted escape и dot-unstuffing, до раскрытия переменных RFC 5229. Имена
маркеров регистронезависимы, malformed-последовательности остаются
буквальными, вложенные последовательности обрабатываются по RFC, а корректно
оформленный недопустимый Unicode scalar даёт parse error. Декодированные
октеты доходят до byte-valued полей AST: `set`, строк `vacation`, ключей
matcher-а, целей `fileinto`/`redirect` и аргументов metadata и special-use;
декодированное значение для поля, которому нужен UTF-8 текст, отвергается как
parse error, что покрыто тестом
`decoded_non_utf8_octets_are_rejected_in_text_only_fields`. Строгий UTF-8 на
runtime применяется только там, где границе нужен текст. Векторы покрыты `src/sieve/encoded_character_tests.rs` и
затронутыми наборами action, vacation и variables; живой ManageSieve-прогон с
сырыми октетами и сторонний клиент остаются за пределами профиля.

### RFC 5173 body: ограниченный профиль

**Состояние после T472.** `body` рекламируется. Тест `body` принимает
match-tags и transform-tags в любом порядке: `:raw`, `:text` и `:content` со
списком content types, причём `:text` является transform по умолчанию.
Повторный transform даёт parse error, неизвестный тег - ошибку, а пустой
список content types - ошибку валидации; ключи, content types и comparator
раскрываются под `variables` во время выполнения.

`:raw` ищет в необработанных октетах после первой пустой строки, которую
находит сканер, считающий пустой строкой строку без содержимого или только с
CR, поэтому сообщение с синтаксически повреждённым header-блоком всё равно
ищется (RFC 5173 §5.1). У письма из одних заголовков тела нет, и совпадения
нет даже с пустым ключом. `:text` - подмножество `:content "text"`. `:content`
использует MIME-дерево сообщения: пустой spec совпадает с любой частью, spec с
одним слешем - с парой type/subtype, spec без слеша - с типом, а spec с
несколькими слешами или слешем в начале либо в конце не совпадает ни с чем;
сравнение типов регистронезависимо для ASCII. Совпадения не переходят границу
части. Multipart-часть ищется в prologue и epilogue, `message/rfc822` или
`message/global` - в заголовке вложенного письма, остальные leaf-части - в
декодированных по transfer encoding байтах. Leaf-часть `text/*` приводится к
UTF-8 через свой charset (по умолчанию `us-ascii`); часть с неизвестным
charset или ошибкой декодирования локально откатывается на декодированные или
сырые байты вместо преобразованной строки. Обходятся все дочерние части, а
wildcard-ы не обновляют match variables (RFC 5173 §6).

MIME-дерево строится один раз на исполнение и ограничено 16 уровнями и 256
частями. У исполнения есть бюджет сканирования в 8 размеров письма с границами
16-256 MiB и общий бюджет glob-шагов 16 000 000 шагов на все оценки одного
скрипта; исчерпание любого из них завершает исполнение typed ошибкой
`matcher-work-limit`, которую delivery planner превращает в implicit keep и
diagnostic.

Покрыто `src/sieve/body_tests.rs` (10 тестов), parser-тестами
`body_requires_capability_and_valid_transform_tags` и
`body_validates_variable_namespaces_and_dynamic_comparator`, тестом общего
glob-бюджета в `src/sieve/matching.rs`, Store delivery-тестом в
`src/store/sieve_body_tests.rs`, обновлённым тестом capability ManageSieve и
blackbox-ожиданиями capability на Python. **Граница:** живой ManageSieve
wire-прогон со скриптом body, сторонний клиент и формальный conformance corpus
RFC 5173 остаются за пределами профиля.

### Историческая запись T421-T429

Историческая запись T421-T429 ниже описывает состояние на даты тех этапов;
её выводы о полном отсутствии `set`/`string` superseded текущим статусом выше.
До включения capability требовалось:
реализованы интерпретация variable-ref за один проход (неизвестная переменная
становится пустой строкой, некорректная ссылка остаётся как есть), case-
insensitive имена, расширение только после обработки quoting/encoded-character,
runtime expansion на момент достижения команды, `set` только с константным
валидным именем и запретом изменения match variables, `string` test без
неявного trim, и все шесть modifier-ов с RFC precedence и запретом двух
modifier-ов одного precedence. Runtime должен поддержать минимум 128 distinct
переменных, 32 ASCII-символа имени и 4000 символов значения, а также `${0}`
и decimal match-index-ы; leading zeroes допустимы, отсутствующий index
раскрывается в пустую строку.
Нужно отдельно зафиксировать поведение Unicode character length и bounded
memory expansion. Пока эти требования не проверены совместно, `variables`
должно оставаться не рекламируемым.

### Развитие VariableStore и matcher backtracking

T425 добавил самостоятельный `VariableStore`: ASCII-регистронезависимые имена,
до 128 переменных, имена до 32 символов, сохранённые значения обрезаются до
4000 Unicode scalar values. `expand` выполняет один проход, раскрывает numeric
captures и именованные ссылки, оставляет некорректные ссылки и возвращает пустую
строку для неизвестных валидных имён. Numeric references принимают любое
decimal-представление индекса, включая leading zeroes; недоступный или
переполняющий машинный тип индекс раскрывается в пустую строку. Отдельный
локальный предел результата -
65 536 символов; его превышение возвращает typed error. Это протестированное
ядро библиотеки, но не часть AST/executor pipeline. В частности, lexer пока не
передаёт provenance escaping/encoded-character, parser не разбирает и не
валидирует variable references, а engine не подключён к typed ошибкам parser-а.
T426 добавил typed errors в
engine для валидной namespace-ссылки без включённого namespace extension;
parser-time diagnostics ещё отсутствуют. Предыдущие T426/T427 неверно
трактовали numeric references как одиночную цифру или syntax error; RFC 5229
разрешает leading zeroes и раскрывает недоступный index в пустую строку.
Расхождение исправлено в T428. `set` и `string` отсутствуют, поэтому
capability остаётся скрытым.

T428 также заменил greedy glob capture matching на backtracking, чтобы
соблюдать non-greedy распределение wildcard captures и сбрасывать значения
неудачных ветвей. Поиск ограничен одним миллионом шагов. T429 исправил путь
исчерпания бюджета: matcher возвращает typed work-limit error, evaluator
передаёт его как `ExecutionError::MatcherLimit`, а delivery planner выбирает
implicit keep и пишет diagnostic вместо ложного `NoMatch`. Store integration
test проверяет, что частичный `discard` не применяется, письмо остаётся в
INBOX, а typed diagnostic читается после переоткрытия Store.

## Базовый RFC 5228: адресные списки

Sieve `address` использует общий RFC 5322 mailbox parser. До T424 проекция
ограничивалась первыми 64 mailboxes и молча игнорировала остальную часть
валидного заголовка, что противоречило правилу «любой адрес/key match». Лимит
удалён; стоимость ограничивается максимальным размером принятого сообщения
(25 MiB). Регрессионный тест проверяет сохранение 65-го адреса. Это устраняет
только скрытое усечение и не является заявлением полной совместимости
address-test с RFC 5228.

---

[Навигация по документации](README.md) · [Статус проекта](./STATUS.md) · [README](../../README.md)
