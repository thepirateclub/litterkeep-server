# Goal ledger, часть 27 из 27

Фрагмент хронологического журнала [GOAL.md](../../GOAL.md): записи 716-726
в исходном порядке файла. Записи отражают состояние на дату записи.

### 2026-09-29: G18 RFC 5229 variable store and expansion core, T425 PARTIAL

- Добавлен отдельный библиотечный `VariableStore` с ASCII-case-insensitive
  именами, поддержкой минимум 128 переменных, 32 символов имени и 4000 Unicode
  символов значения. Значения сверх лимита обрезаются по символам. One-pass
  expansion обрабатывает `${name}` и numeric captures, неизвестные корректные
  имена дают пустую строку, некорректные ссылки остаются буквальными.
- Для защиты от раздувания результата установлен явный локальный предел 65 536
  символов с typed `ExpansionLimit`; в RFC capability это не заявляется.
  Capability `variables` по-прежнему не рекламируется: новый engine ещё не
  подключён к AST, Sieve strings, `set`, `string` и modifiers; validation
  `${10}` и namespaces также не реализована.
- Windows Rust 1.97.1 all-target: 1095 library + 1 CLI passed, 4 ignored;
  strict Clippy, rustfmt и diff check pass. Linux Docker Rust 1.97.1 all-target:
  1221 library + 1 CLI passed, 4 ignored; release build passes. Повторное
  использование общей старой target-папки дало incremental-cache copy error;
  успешный прогон выполнен в `./data/g18-variables-linux-target`. Существующий
  image и Cargo cache переиспользованы, контейнер с `--rm` удалён, image не
  создавался. Linux Clippy/rustfmt в образе отсутствуют.
- Это проверенное reusable ядро, но не RFC 5229 conformance; G18 остаётся ACTIVE.

### 2026-09-29: G18 RFC 5229 expansion reference errors, T426 PARTIAL

- Уточнено поведение expansion engine: syntactically valid numeric ссылки выше
  поддерживаемого диапазона `${0}`..`${9}` возвращают отдельную typed ошибку,
  а syntactically valid namespace-ссылка завершается `UnsupportedNamespace`,
  пока соответствующее extension не подключено. Невалидные ссылки остаются
  буквальными, включая dotted text с незаконным identifier.
- Все 6 unit tests Variables engine проходят; полный Windows Rust 1.97.1
  all-target: 1095 library + 1 CLI passed, 4 ignored. Strict Clippy, rustfmt и
  diff check pass.
- Это hardening отдельно тестируемого ядра. Parser-time diagnostics, expansion
  из Sieve AST и Variables capability по-прежнему отсутствуют; RFC 5229
  conformance не заявляется, G18 остаётся ACTIVE.

### 2026-09-29: G18 RFC 5229 single-digit capture syntax, T427 PARTIAL

- Исправлен lexical разбор числовой ссылки: engine принимает только одну
  цифру `${0}`..`${9}`; `${01}` больше не нормализуется в capture `${1}`.
- Тесты Sieve Variables (6/6), strict Clippy, rustfmt и `git diff --check`
  проходят на Windows Rust 1.97.1.
- Это проверка отдельного expansion core, не AST/runtime интеграция. `set`,
  string test, modifiers, parser diagnostics и capability остаются незавершёнными.

### 2026-09-29: G18 RFC 5229 numeric captures and Sieve wildcard backtracking, T428 PARTIAL

- Повторная сверка с первичным RFC 5229 исправила ошибочную трактовку T426/T427:
  numeric match-variable допускает ведущие нули; десятичный индекс вне списка
  captures раскрывается в пустую строку. Переполняющее `usize` значение также
  безопасно трактуется как отсутствующий индекс. `${01}` теперь эквивалентен `${1}`.
- Исправлен glob capture matcher: bounded backtracking выбирает кратчайшие
  подходящие значения wildcard-ов, удаляет captures устаревших ветвей и
  сохраняет capture-порядок. Добавлены тесты отката ранней `*` и нескольких `*`.
  Бюджет matcher-а ограничивает суммарное число шагов.
- Sieve glob tests: 7/7; полный Windows Rust 1.97.1 all-target: 1098 library
  + 1 CLI passed, 4 ignored; строгий Clippy, rustfmt и `git diff --check` pass.
- Linux Docker Rust 1.97.1 all-target: 1224 library + 1 CLI passed, 4 ignored.
  Использованы существующий `rust:1.97-bookworm`, `./data/g23-cargo-home` и
  `./data/g18-rfc5229-target`; одноразовый контейнер `--rm` удалён, новый образ
  не создавался. Linux Clippy/rustfmt в образе не проверялись.
- Это исправляет matcher/capture semantics, но Variables extension всё ещё
  отсутствует в AST/parser/actions, не объявляет `set`/`string`/modifiers и не
  рекламируется; полная RFC conformance не заявляется.
- Ограничение: при исчерпании 1 000 000 шагов glob matcher сейчас возвращает
  `NoMatch`; дорогой валидный шаблон может дать false negative. Это не RFC
  семантика и записано как открытая задача для typed resource error или
  гарантированно корректного bounded алгоритма.

### 2026-09-29: G18 Sieve matcher budget error propagation, T429 PARTIAL

- Исчерпание glob work budget теперь возвращает typed matcher error, проходит
  через condition evaluation и становится `ExecutionError::MatcherLimit`, а не
  Sieve `NoMatch`. Существующий delivery planning fallback сохраняет implicit keep
  и добавляет typed diagnostic, не публикуя частичный delivery plan.
- Регрессионные тесты проходят от matcher до Store: delivery отвергает частичный
  `discard`, оставляет сообщение в INBOX, записывает `MatcherLimit`, а diagnostic
  сохраняется и читается после переоткрытия Store.
- Windows Rust 1.97.1 all-target: 1100 library + 1 CLI passed, 4 ignored;
  strict Clippy, rustfmt и diff check pass. Linux Docker Rust 1.97.1 all-target:
  1226 library + 1 CLI passed, 4 ignored; Linux Clippy/rustfmt не установлены.
  Использованы `rust:1.97-bookworm`, `./data/g23-cargo-home` и отдельный
  `./data/g18-rfc5229-budget-target`; disposable `--rm` container удалён,
  новых образов нет. G18 остаётся ACTIVE.

### 2026-09-29: G18 Sieve glob reference corpus, T430 PARTIAL

- Добавлен независимый non-greedy reference matcher и исчерпывающая проверка
  всех 42 315 пар: шаблоны длиной до 5 из `a`, `b`, `*`, `?` и значения длиной
  до 4 из `a`, `b`. Сверяются и факт совпадения, и каждый wildcard capture.
- Все 8 glob tests проходят. Это усиливает регрессионную базу RFC 5228/5229,
  не меняет runtime semantics и не означает полного Sieve conformance.
- Полный Windows Rust 1.97.1 `cargo test --all-targets`: 1 101 библиотечный
  и 1 CLI-тест прошли, 4 пропущены; strict Clippy, rustfmt и `git diff --check`
  прошли. Linux Docker `rust:1.97-bookworm`: 1 227 библиотечных и 1 CLI-тест
  прошли, 4 пропущены. Переиспользованы существующий образ и `./data`; контейнер
  запущен с `--rm`, образ не создавался. Linux Clippy/rustfmt в образе отсутствуют.

### 2026-09-29: G18 Sieve case-insensitive tagged arguments, T431 PARTIAL

- RFC 5228 §2.1 и §8.1 устанавливает нечувствительность syntax tokens кроме
  строк; §6.1 отдельно делает capability identifiers регистрозависимыми.
  Исправлен wire parsing `:copy` у `fileinto`/`redirect` и параметров RFC 5230
  `vacation`; parser теперь также отвергает неверный регистр capability.
- Новые mixed-case регрессии подтверждают успешный parse и ожидаемый delivery
  plan. Проверки: copy 3/3, vacation 16/16, capability 2/2; Windows all-target
  1 104 library и 1 CLI прошли, 4 ignored; strict Clippy, rustfmt и diff check прошли.
  Linux Docker на существующем rust:1.97-bookworm: 1 230 library и 1 CLI прошли,
  4 ignored; контейнер `--rm`, без создания образа, target в `./data`.
- Исправление покрывает только эти tags, vacation parameters и точность
  capability identifiers, не весь Sieve grammar и не RFC 5229 Variables; G18
  остаётся ACTIVE.

### 2026-09-29: G18 RFC 5229 modifier engine, T432 PARTIAL

- Добавлено ограниченное применение `:lower`, `:upper`, `:lowerfirst`,
  `:upperfirst`, `:quotewildcard` и `:length` перед сохранением значения
  `VariableStore`. Modifiers исполняются по RFC precedence, конфликт одной
  группы возвращается typed `InvalidModifiers`; case conversion остаётся ASCII,
  длина измеряется Unicode scalar values.
- 5 новых тестов проверяют precedence, ASCII casing, Unicode length,
  wildcard-экранирование и конфликт; Variables suite 11/11. Windows Rust 1.97.1
  all-target: 1 109 library + 1 CLI прошли, 4 ignored; strict Clippy, rustfmt и
  diff check прошли. Linux Docker all-target: 1 235 library + 1 CLI прошли,
  4 ignored; существующий образ/registry reused, disposable `--rm` контейнер,
  target `./data/g18-rfc5229-modifier-target`, image не создавался.
- Это engine API, ещё не `set` AST/parser, `string` test или раскрытие остальных
  string arguments. `variables` не рекламируется и остаётся GAP; G18 ACTIVE.

### 2026-09-29: G18 RFC 5229 expanded set engine, T433 PARTIAL

- Добавлен атомарный `VariableStore::set_expanded`: проверяет constant-name,
  раскрывает текущие именованные и numeric match variables одним проходом,
  применяет modifiers в RFC порядке и сохраняет с существующим 4 000-character
  truncation. Runtime callers получают один нормативный путь без возможности
  случайно применить modifiers до expansion.
- Regression использует сохранённую переменную и capture `${1}`, затем проверяет
  lower/upperfirst precedence и `:quotewildcard`. Windows Rust 1.97.1 all-target:
  1 110 library + 1 CLI прошли, 4 ignored; strict Clippy, rustfmt и diff check
  прошли. Linux Docker all-target: 1 236 library + 1 CLI прошли, 4 ignored;
  существующий образ/registry reused, `--rm`, target `./data/g18-rfc5229-set-expanded-target`,
  image не создавался.
- Это всё ещё standalone engine API: Sieve `set` AST/parser/runtime, `string`
  test и expansion в остальных script strings отсутствуют. Capability не
  рекламируется; G18 остаётся ACTIVE.

### 2026-09-29: G18 RFC 5229 implementation-boundary audit, T423 PARTIAL

- Rechecked the current Variables design against the RFC Editor's RFC 5229 text.
  The extension is still not advertised. The audit now records single-pass
  reference expansion, case-insensitive names, quoting/encoded-character order,
  runtime-at-command expansion, unknown-reference behavior, `set` restrictions,
  `string` semantics, modifier precedence, and minimum implementation limits.
- The audit explicitly requires `${0}` and `${1}`..`${9}`, rejects unsupported
  higher capture indices, and calls out Unicode character-length behavior and
  bounded expansion as acceptance criteria before capability advertisement.
- Documentation-only checkpoint. No protocol conformance or runtime support is
  claimed; code tests were not rerun because no code remains changed in this
  checkpoint. G18 stays ACTIVE.

### 2026-09-29: G18 Sieve address-list evaluation beyond 64 entries, T424 PARTIAL

- Removed an undocumented `take(64)` from Sieve address projection. RFC 5228
  requires the address test to match any address in supported structured
  headers; the former cap silently produced false negatives for later entries.
  Parsing remains bounded by the server's 25 MiB message limit.
- A regression builds a 65-mailbox address-list and verifies the final mailbox
  is retained. Windows Rust 1.97.1 all-target: 1089 library + 1 CLI passed, 4
  ignored; strict Clippy, rustfmt and diff check pass. Linux Docker Rust 1.97.1
  all-target: 1215 library + 1 CLI passed, 4 ignored; release build passes.
  Existing image and `./data` Cargo/target paths reused; disposable container
  used `--rm`; no image created. Linux Clippy/rustfmt unavailable in image.
- This proves removal of one Sieve address projection cap, not all RFC 5228
  semantics or Litterkeep application interoperability; G18 remains ACTIVE.

---

[GOAL.md](../../GOAL.md) · [Навигация по документации](../README.md)
