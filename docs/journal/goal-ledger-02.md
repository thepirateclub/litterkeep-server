# Goal ledger, часть 2 из 27

Фрагмент хронологического журнала [GOAL.md](../../GOAL.md): записи 25-47
в исходном порядке файла. Записи отражают состояние на дату записи.

### 2026-09-29: G20 owned client-first SCRAM transcript, PARTIAL T411

- Добавлены consuming parser-ы SCRAM client-first. POP3 и ManageSieve передают
  владение уже декодированным `String`; GS2 prefix удаляется на месте, client
  nonce хранится как диапазон внутри bare transcript. Большой client-first
  больше не копируется целиком вместе с отдельной копией nonce.
- Регрессия на 2 MiB проверяет pointer identity исходной allocation, bare
  transcript и nonce. Windows Rust 1.97.1 all-target: 1062 library + 1 CLI
  passed, 4 ignored; Linux Rust 1.97.1 all-target: 1186 library + 1 CLI passed,
  4 ignored. 56 SCRAM-тестов, строгий Clippy, fmt и diff-check прошли.
- Независимый Linux POP3 TLS peer снова завершил SCRAM-SHA-256 на 2 MiB nonce,
  проверил server signature и выполнил STAT/QUIT. Пиковая память всего сетевого
  стека не измерялась; этот результат не доказывает общий верхний предел
  доступной памяти или поведение при allocator failure. Litterkeep app interop
  не заявляется.
- Использованы существующий `rust:1.97-bookworm` и `./data`; disposable listener
  автоматически удалён, Docker image не создавался.

### 2026-09-29: G20 borrowed SCRAM attributes and transcript, PARTIAL T410

- SCRAM attribute values теперь заимствуются из исходного сообщения вместо
  отдельной `String` на каждое поле. SHA-1 и SHA-256 client-final хранят срез
  unsigned transcript, а AuthMessage формируется единым заранее выделенным
  буфером. Регрессия подтверждает, что 2 MiB значение указывает прямо в исходные
  байты.
- Windows Rust 1.97.1: 1061 library + 1 CLI passed, 4 ignored; Linux Rust 1.97.1:
  1185 library + 1 CLI passed, 4 ignored. 55 SCRAM unit tests, strict Windows
  Clippy, fmt и diff-check прошли. Независимый Linux TLS peer повторно завершил
  POP3 SCRAM-SHA-256 с 2 MiB nonce и дошёл до STAT/QUIT.
- Это уменьшает временные копии, но не peak-memory proof: Base64 decode и
  сохранённый client-first transcript по-прежнему требуют память, пропорциональную
  сообщению. T377 остаётся PARTIAL; Litterkeep app interop не заявляется.
- Повторно использованы существующий `rust:1.97-bookworm` и каталоги `./data`;
  одноразовый listener удалён, образ не создавался.

### 2026-09-29: G20 POP3 SCRAM transcript beyond fixed wire caps, PARTIAL T409

- Удалены фиксированные 700 KiB/700 KiB+136 parser limits и 1 MiB ceiling
  накопителя POP3 SASL continuation. Для POP3 SASL challenge не применяется
  общий MAX_OUTPUT; input/output Vec резервируются fallibly, а ошибка input
  reserve дренирует текущую строку до CRLF и отклоняет только AUTH session.
- SCRAM unit tests принимают 2 MiB opaque nonce и client-final field.
  Независимый Python TLS peer отправляет 2 MiB nonce: transcript Base64
  превышает 1 MiB; клиент независимо считает proof, проверяет server signature
  и доходит до `STAT`/`QUIT`. Linux Rust 1.97.1 all-target: 1185 library + 1
  CLI passed, 4 ignored; Windows: 1061 library + 1 CLI passed, 4 ignored;
  strict Windows Clippy, rustfmt и diff-check прошли.
- T377 продвинут до PARTIAL, не PASS. Реальная проверка покрывает 2 MiB, но
  декодирование и атрибуты пока создают пропорциональные копии, поэтому
  исчерпание памяти и полный произвольный диапазон не проверены. Использованы
  существующий `rust:1.97-bookworm`, локальные `./data/g32-pop3-unbounded-sasl`
  и `./data/g32-pop3-unbounded-target`; disposable контейнер автоматически
  удалён, образ и постоянный контейнер не создавались.

### 2026-09-29: G18 failure DSN RET=FULL MIME return, PARTIAL T408

- Добавлена регрессия failure DSN с `RET=FULL`: сериализованный report
  содержит исходные заголовки, MIME metadata и тело в части `message/rfc822`.
  Существующий соседний тест `RET=HDRS` продолжает проверять исключение тела.
- Windows Rust 1.97.1 all-target: 1061 library + 1 CLI passed, 4 ignored;
  strict Clippy, rustfmt и diff-check прошли. Linux Rust 1.97.1 all-target:
  1185 library + 1 CLI passed, 4 ignored. Специализированная регрессия
  RET=FULL требует полный исходный byte sequence в message/rfc822 MIME part.
- Linux Store/queue acceptance также запускает независимые downstream SMTP peers:
  после permanent RCPT failure durable job доставляет внешний DSN с RET=FULL;
  получатель сверяет MIME type, оригинальные заголовки и исходное тело.
- Проверка SMTP delivery использует независимый тестовый peer и уже сохранённую
  typed envelope, но не повторяет ingress negotiation RFC параметров. RFC 3461
  §4.3 задаёт RET как выбор полного содержимого или заголовков для failure DSN;
  Litterkeep app interop не проверялся.

### 2026-09-29: G18 outbound SMTP diagnostic in external failure DSN, PARTIAL T407

- Исходящий plain SMTP и implicit TLS теперь сохраняют точный bounded SMTP
  reply code/text и типизированную Remote-MTA identity в durable delivery job.
  После terminal failure внешний DSN содержит peer enhanced status, Diagnostic-Code
  и Remote-MTA (DNS name или RFC address literal), сохраняя RET=HDRS и recipient
  correlation из предыдущего этапа.
- Независимые unit и Linux SMTP peer проверки подтверждают восстановление
  diagnostic token, DSN-поля, null reverse-path, sender recipient и отсутствие
  исходного тела. Windows Rust 1.97.1 all-target: 1060 library + 1 CLI pass,
  4 ignored; strict Clippy и rustfmt прошли. Linux Rust 1.97.1 all-target:
  1184 library + 1 CLI pass, 4 ignored; сквозной failure DSN peer test прошёл.
- Этап остаётся PARTIAL: RFC 3461 negotiation/ENVID/RET/NOTIFY/ORCPT не полностью
  связан со всеми transport сценариями, SUCCESS/DELAY и SMTPUTF8 edge cases
  не завершены; проверялся независимый тестовый peer, не Litterkeep app.
- Использован существующий `rust:1.97-bookworm`; disposable `--rm` контейнер
  удалён автоматически. Новых образов и постоянных контейнеров не создавалось.

### 2026-09-29: G18 external failure DSN durable publication, PARTIAL T406

- Универсальная типизированная цель DSN теперь поддерживает локальный mailbox
  и исходящий адрес. Failure DSN для внешнего MAIL FROM создаётся как
  идемпотентная Store-транзакция и outbound job с пустым reverse-path; пустой
  sender и отсутствующий локальный аккаунт по-прежнему подавляются.
- Добавлен Linux-only сетевой тест: первоначальный независимый SMTP peer
  отклоняет доставку, затем тест требует durable DSN job и проверяет второй
  независимый peer на null MAIL FROM, исходного отправителя, multipart/report,
  Final-Recipient, Action, Status и ограниченное включение исходных заголовков.
- Windows Rust 1.97.1 all-target: 1053 library + 1 CLI passed, 4 ignored;
  strict Clippy, rustfmt и diff-check прошли. Linux execution не подтверждён:
  существующий Rust container не имеет рабочего linker (`cc`); попытка
  одноразового container была остановлена и сам container удалён. Linux test
  source написан, но не компилировался и не запускался. Активная goal CLI и
  подключение Litterkeep для этой проверки не использовались.

### 2026-09-29: G18 duplicate RCPT local SUCCESS intent correlation, PARTIAL T402

- Добавлена Store regression: два SMTP RCPT, разрешающиеся в один локальный
  mailbox и оба запрашивающие SUCCESS, создают одну доставленную mailbox-запись,
  но две раздельные recipient-indexed DSN intents.
- Reopen Store подтверждает сохранение обоих `(transaction_id, recipient_index)`
  ключей. Windows Rust 1.97.1 all-target: 1043 passed, 4 ignored; strict Clippy,
  rustfmt и diff-check прошли. Linux suite не запускался.
- Это local-success coverage. Один outbound redirect от coalesced account пока
  хранит один source RCPT ordinal; отдельная failure DSN корреляция остаётся GAP.

### 2026-09-29: G20 POP3 SCRAM configured-size successful proof, PARTIAL T401

- Добавлен независимый TLS POP3 acceptance для успешного SCRAM-SHA-256 на
  настроенном пределе: client-first 700 KiB и соответствующий client-final
  700 KiB + 72 октета. Python самостоятельно вычисляет client proof и
  сверяет server signature, затем проверяет `STAT` и `QUIT`.
- Linux Rust 1.97.1 release build и wire acceptance прошли; Python 3.14.7
  `py_compile` и `git diff --check` прошли. Использован существующий образ
  `rust:1.97-bookworm`; временный `--rm` контейнер удалён, новых образов нет.
- Это evidence только конечного локального предела. T377 остаётся GAP: RFC 5034
  произвольный размер механизма и RFC 5802 nonce без максимума не покрыты.
  Litterkeep app acceptance не выполнялся.

### 2026-09-29: G18 SUCCESS DSN пакетная задержка повторов, PARTIAL T400

- Ошибки пакетного SUCCESS DSN sweep больше не вызывают повтор Store-запроса
  на каждом 100 ms idle poll. Внутрипроцессная задержка растёт от 100 ms до
  максимума 30 s и сбрасывается после успешной порции.
- Deterministic unit tests проверяют начальный срок, удвоение, cap и reset.
  Полный Windows Rust 1.97.1 прогон: 1042 passed, 4 ignored; Linux Docker
  Rust 1.97.1: 1163 passed, 4 ignored; strict Clippy, fmt и diff-check прошли.
- Это пакетный in-memory pacing, а не durable per-intent retries: срок повтора
  не переживает рестарт, dead-letter policy отсутствует. RFC 3461 wire-поддержка
  не заявляется, независимый Litterkeep acceptance не выполнялся.

### 2026-09-29: G18 fair bounded SUCCESS DSN backlog continuation, PARTIAL T399

- Pending recipient intents теперь индексируются упорядоченным `BTreeSet` по
  `(transaction_id, recipient_index)`. Владелец Store переносит cursor между
  bounded страницами по 100 записей и оборачивается в начало, поэтому
  необрабатываемая ранняя запись не заслоняет остальные в текущем процессе.
  После committed report intent удаляется из pending-индекса, а recovery сразу
  фильтрует подтверждённые ключи; поэтому scan bound ограничивает и посещённые
  элементы, не только число найденных pending-результатов.
- Worker делает следующий ограниченный проход после 100 ms ожидания канала,
  поэтому backlog продолжается без новых клиентских запросов. Linux reactor
  получает coalesced wake после Store-команды или если idle sweep создал отчёты.
- Regression проверяет стабильные cursor pages и wrap-around после Store reopen.
  Runtime acceptance формирует 101 SUCCESS intent, оставляет worker idle и
  подтверждает публикацию всех отчётов и очистку intents после единственной
  последующей проверки. Это тест StorageWorker, не Litterkeep-клиент.
- Windows Rust 1.97.1 all-target: 1039 passed, 4 ignored; Linux Docker Rust
  1.97.1 all-target: 1160 passed, 4 ignored. Strict Windows Clippy, rustfmt,
  `git diff --check` и Linux suite прошли. Docker использовал существующий
  `rust:1.97-bookworm` и `./data/g24-dsn-success-order-linux-target`, контейнер
  `--rm`, образ не создавался.
- Ошибки отдельного intent пока повторяются с cadence worker-а без per-intent
  exponential backoff; pacing/DLQ policy остаются GAP. G18 остаётся ACTIVE,
  SMTP DSN wire capability выключена.
- Источник: [RFC 3461 §5.2.3](https://www.rfc-editor.org/rfc/rfc3461.html).

### 2026-09-29: G18 outbound SUCCESS DSN to external reverse-path, PARTIAL T398

- Положительное уведомление теперь получает typed target: локальный mailbox
  либо внешний reverse-path. Для внешнего адреса Store атомарно фиксирует
  очередь сообщения с пустым SMTP reverse-path и idempotency key отчёта;
  обычный outbound SMTP service доставляет его только в явно настроенный relay.
- Linux независимый SMTP peer проверяет `MAIL FROM:<>`, внешний RCPT, `Action:
  delivered`, оригинальные заголовки без исходного тела и очистку очереди после
  успешной передачи. Этот peer не является публичным MX и не доказывает DNS/MX,
  интернет-доставку или совместимость с приложением Litterkeep.
- Sweep выполняется также в Linux reactor-worker после каждой bounded-команды,
  а не только в отдельном StorageWorker loop. Это исправлено после того, как
  end-to-end тест обнаружил непубликуемый pending intent в runtime-варианте.
- Расширен typed outbound redirect recipient grammar для внешних доменов;
  server-owned локальные домены остаются запрещены как relay targets. Прямой
  SMTP RCPT путь не расширен и по-прежнему ограничен локальной маршрутизацией.
- Windows Rust 1.97.1 all-target: 1037 passed, 4 ignored; Linux Docker Rust
  1.97.1 all-target: 1158 passed, 4 ignored. Strict Clippy, rustfmt и
  `git diff --check` прошли. Переиспользован образ
  `sha256:0e2bcaef56d041a486784e54104a81aebe0da44bd03019bd70bc0401e42e4a97`,
  cache `./data/g23-dsn-external-success-linux-target`; контейнер `--rm`, образ
  не создавался.
- Fair continuation/retry pacing при backlog не проверены. EHLO DSN и MAIL/RCPT
  DSN параметры остаются выключены; G18 ACTIVE, T391 GAP.
- Источник: [RFC 3461 §5.2.3](https://www.rfc-editor.org/rfc/rfc3461.html).

### 2026-09-29: G18 automatic local SUCCESS DSN recovery sweep, PARTIAL T397

- Store owner now scans at most 100 pending positive notices when it starts and
  after each bounded storage request. Local sender accounts receive reports
  automatically after recovery without a separate protocol/client command.
- A failed sweep is written to stderr and leaves its intent durable for retry;
  source SMTP delivery success is not retroactively changed by a report error.
  A StorageWorker acceptance checks that startup processing commits one report,
  removes the intent, and a later explicit retry does not duplicate it.
- The scan is bounded per pass. Reports for external reverse-path senders are
  not yet sent through outbound SMTP and remain pending; retry pacing and fair
  continuation across a large external backlog need follow-up. SMTP DSN
  negotiation remains disabled, so G18 is still ACTIVE and T391 remains GAP.
- Windows Rust 1.97.1 all-target suite: 1035 passed, 4 ignored; Linux Docker
  Rust 1.97.1 all-target suite: 1155 passed, 4 ignored. Strict all-target
  Clippy, rustfmt, and diff checks passed. Docker reused
  `sha256:0e2bcaef56d041a486784e54104a81aebe0da44bd03019bd70bc0401e42e4a97`
  with `./data/g23-dsn-success-report-linux-verify-target`; the container was
  removed by `--rm`, and no image was created.
- Источник: [RFC 3461 §5.2.3](https://www.rfc-editor.org/rfc/rfc3461.html).

### 2026-09-29: G18 local delivered DSN consumer, PARTIAL T396

- The bounded StorageWorker now accepts a typed command to consume a committed
  local SUCCESS intent. It reloads the source reverse-path, per-recipient DSN
  policy and immutable source bytes through the Store owner, verifies that the
  sender maps to an existing local account, serializes `Action: delivered`,
  and appends the report into that sender mailbox.
- A checksummed sidecar ties the success-intent key to the report transaction.
  The report transaction is the durable acknowledgement: recovery exposes the
  intent until the report commit exists, then deduplicates retries after reopen.
  A failpoint vector verifies recovery between sidecar write and global commit.
- At this checkpoint the consumer handled only local sender mailboxes and
  required an explicit worker request. T397 and T398 subsequently add automatic
  sweep and external relay delivery. SMTP DSN negotiation is still disabled.
- Windows Rust 1.97.1 all-target suite: 1035 passed, 4 ignored; Linux Docker
  Rust 1.97.1 all-target suite: 1155 passed, 4 ignored; strict Clippy, format,
  and diff checks passed. The Linux run reused image
  `sha256:0e2bcaef56d041a486784e54104a81aebe0da44bd03019bd70bc0401e42e4a97`
  and cache `./data/g23-dsn-success-report-linux-verify-target` with Cargo
  incremental compilation disabled; `--rm` removed the container and no image
  was built. Reusing the older target cache once failed on a missing incremental
  object in the bind mount, so the final Linux run used this separate cache.
- T391 remains GAP and G18 remains ACTIVE. No SMTP peer or Litterkeep client
  was used to claim RFC 3461 wire conformance.
- Источник: [RFC 3461 §5.2.3](https://www.rfc-editor.org/rfc/rfc3461.html),
  [RFC 3464 §§2.2-2.3](https://www.rfc-editor.org/rfc/rfc3464.html).

### 2026-09-28: G18 commit-linked local SUCCESS DSN intent, PARTIAL T395

- Sieve delivery now identifies each source RCPT with explicit `NOTIFY=SUCCESS`
  when its plan contains a local mailbox target. Pure discard and redirect-only
  plans produce no local success intent; repeated RCPTs retain independent
  ordinals and policy.
- The per-RCPT intent is fsynced before the source global commit, then exposed
  in Store memory only after commit. Recovery filters intents by source commit
  ID, so a crash before commit cannot publish a success notice. The journal is
  checksummed, trims only incomplete trailing frames, and is capped at 16 MiB.
- Five Store integration vectors cover durable reopen, duplicate RCPT policy,
  FAILURE-only suppression, discard suppression, and uncommitted recovery.
- Windows Rust 1.97.1 all-target suite: 1031 library + 1 CLI passed, 4 ignored.
  Linux Docker Rust 1.97.1 all-target suite: 1151 library + 1 CLI passed,
  4 ignored. Strict all-target Clippy, rustfmt and `git diff --check` passed.
- Docker reused image ID
  `sha256:0e2bcaef56d041a486784e54104a81aebe0da44bd03019bd70bc0401e42e4a97`;
  target cache is `./data/g22-dsn-success-intent-linux-target`. The disposable
  container was removed with `--rm`, no image was created, and no test container
  remains.
- This is only durable intent discovery; no consumer generates/appends the
  report or acknowledges the intent yet. DSN wire capability remains disabled,
  so T391 stays GAP and G18 ACTIVE.
- Источник: [RFC 3461 §5.2.3](https://www.rfc-editor.org/rfc/rfc3461.html).

### 2026-09-28: G18 suppress unsolicited delivered DSN, PARTIAL T394

- Публичный success renderer теперь проверяет recipient-scoped policy и
  сериализует отчёт только при явном `NOTIFY=SUCCESS`. Отсутствующий NOTIFY,
  только FAILURE и NEVER возвращают отсутствие отчёта; это предотвращает
  unsolicited positive DSN до появления durable delivery worker-а.
- Targeted vectors прошли. Windows Rust 1.97.1 all-target suite: 1026 library
  + 1 CLI passed, 4 ignored; strict all-target Clippy, fmt и diff-check прошли.
  Linux Docker all-target suite: 1146 library + 1 CLI passed, 4 ignored.
- Для Linux переиспользован существующий `rust:1.97-bookworm`, Cargo target
  сохранён в `./data/g21-dsn-delivered-linux-target`; одноразовый контейнер
  удалён через `--rm`, image не создавался. Независимый SMTP acceptance не
  выполнялся.
- Это policy guard вокруг сериализатора, а не durable outbox: local-delivery
  commit ещё не создаёт и не восстанавливает success notice. T391 остаётся GAP,
  G18 ACTIVE.
- Источник: [RFC 3461 §5.2.3](https://www.rfc-editor.org/rfc/rfc3461.html).

### 2026-09-28: G18 RFC 3464 delivered DSN serialization, PARTIAL T393

- DSN renderer получил отдельный typed `Delivered` outcome: он формирует
  `Action: delivered`, `Status: 2.0.0` и Success summary, не используя failure
  enum/status. Для positive report исходный MIME-part всегда содержит только
  заголовки, включая при `RET=FULL`; UTF-8 media type выбирается по этим
  возвращаемым октетам. Пустой reverse-path подавляет генерацию.
- Unit-векторы проверяют поля report, отсутствие тела при обычном policy и
  `RET=FULL`, и подавление null reverse-path. Отдельный T394 проверяет, что без
  явного SUCCESS отчёт не сериализуется. Первый вектор обнаружил и помог
  исправить несоответствие MIME media type при позитивном DSN.
- Windows Rust 1.97.1 all-target suite: 1025 library + 1 CLI passed, 4 ignored;
  strict all-target Clippy, rustfmt и `git diff --check` прошли. Linux Docker
  Rust 1.97.1 all-target suite: 1145 library + 1 CLI passed, 4 ignored.
- Docker переиспользовал существующий `rust:1.97-bookworm`; test target находится
  в `./data/g21-dsn-delivered-linux-target`. Контейнер удалён через `--rm`, новых
  images не создавалось. Независимый SMTP acceptance и durable crash/recovery
  acceptance не запускались.
- Это только сериализация. Local-delivery commit ещё не создаёт durable success
  notice; report не ставится в очередь и DSN wire capability выключена. T391
  остаётся GAP, G18 ACTIVE.
- Источники: [RFC 3461 §§5.2.3, 6.2](https://www.rfc-editor.org/rfc/rfc3461.html),
  [RFC 3464 §2.3.3](https://www.rfc-editor.org/rfc/rfc3464.html#section-2.3.3).

### 2026-09-28: G18 RFC 3461 outcome eligibility policy, PARTIAL T392

- Выбор recipient-scoped NOTIFY вынесен в общую typed policy для FAILURE,
  SUCCESS и DELAY. Без NOTIFY FAILURE разрешён, SUCCESS не запрошен, DELAY
  допускается как необязательное уведомление; явный список допускает только
  перечисленные outcomes, а NEVER запрещает все.
- Три unit-вектора проверяют default, явный набор и NEVER. Windows Rust 1.97.1
  all-target suite: 1023 library + 1 CLI passed, 4 ignored; прежняя точечная
  проверка failure policy и `cargo clippy --all-targets -- -D warnings` прошли.
- Linux Rust 1.97.1 Docker all-target suite: 1143 library + 1 CLI passed,
  4 ignored. Использован существующий `rust:1.97-bookworm` image и локальный
  `./data/g20-dsn-policy-linux-target`; одноразовый контейнер удалён через
  `--rm`, новых images не создавалось.
- Это только policy helper, не генерация delivered/delayed report и не SMTP
  DSN wire support. EHLO DSN и параметры MAIL/RCPT остаются выключены; T391
  остаётся GAP, G18 ACTIVE. Независимый SMTP wire acceptance для этого шага
  не запускался.
- Источник: [RFC 3461 §§5.2.3, 5.2.5-5.2.6](https://www.rfc-editor.org/rfc/rfc3461.html).

### 2026-09-28: G18 local-delivery SUCCESS DSN conformance audit, GAP T391

- Сверка RFC 3461 §5.2.3 и §6 с `src/reactor/smtp_data.rs`,
  `src/storage_worker/local_delivery.rs`, `src/store/sieve_delivery.rs` и
  `src/store/append_transaction.rs` показывает: Store теперь фиксирует
  commit-linked success intent для явно запрошенного RCPT с локальным mailbox
  target, но ещё не сериализует/публикует report из этого intent.
- RFC определяет успешную доставку в mailbox как момент доступности письма для
  retrieval и требует `delivered` DSN, когда SUCCESS был запрошен. У нас эта
  wire-функция сейчас безопасно недоступна: `EHLO DSN` не объявляется, а
  параметризованные MAIL/RCPT отвергаются. Поэтому T391 фиксирует отсутствие
  conformance при включённом профиле, а не дефект уже рекламируемой функции.
- Durable outbound queue notice и report idempotency key всё ещё типизированы
  только для failure. Serializer и commit-linked source intent умеют отдельный
  delivered outcome/SUCCESS, но ещё отсутствуют recovery consumer, идемпотентный
  report append и durable acknowledgement pending intent.
- Acceptance для закрытия GAP: unit vectors для RFC 3461 SUCCESS/NEVER/default;
  crash recovery между local mailbox commit и report append/ack; независимый
  SMTP peer после последующего включения DSN wire должен получить ровно один
  RFC 3464 `Action: delivered` report при RET=HDRS и ни одного при NEVER.
  Независимый runtime сценарий пока не выполнен.
- Источники: [RFC 3461 §§5.2.3, 6.2-6.3](https://www.rfc-editor.org/rfc/rfc3461.html),
  [RFC 3464 §§2.2-2.3](https://www.rfc-editor.org/rfc/rfc3464.html).

### 2026-09-28: G18 durable failure DSN outbox and idempotent Store append, PARTIAL T390

- Queue terminal transition теперь атомарно записывает pending failure-notice tag
  в тот же fsync-журнал. Recovery выбирает такой terminal job для обработки до
  новых SMTP попыток; после успешного/подавленного report queue transition
  очищает notice как acknowledgement.
- Store связывает DSN report idempotency key с глобальной transaction через
  checksummed sidecar, фильтруемый по commit journal. Повтор после сбоя между
  report commit и queue acknowledgement возвращает прежний transaction ID;
  незакоммиченный mapping не скрывает retry. Есть проверки checksum/conflict,
  recovery оборванного tail и failpoint перед commit.
- Все три пути исходящей очереди используют intent, idempotent append и ack:
  reactor scheduler, bounded event-driven service и synchronous bounded drain.
  При восстановлении terminal notice не увеличивает attempts и не запускает
  повторную SMTP доставку.
- Windows Rust 1.97.1: `cargo check --all-targets`, полный suite (1020 passed,
  4 ignored) и `cargo clippy --all-targets -- -D warnings` прошли. Linux Docker,
  существующий image `rust:1.97-bookworm` ID
  `sha256:0e2bcaef56d041a486784e54104a81aebe0da44bd03019bd70bc0401e42e4a97`:
  all-target suite 1140 passed, 4 ignored. Первый Linux запуск поймал moved-value
  defect при bounded submit; после `SubmitError::Full(Box<Request>)` повторный
  запуск прошёл. Контейнер использовал `--rm`; после завершения контейнера нет,
  image не создавался. Build/cache каталоги находятся в `./data/g19-dsn-outbox-*`.
- Не выполнялись независимый runtime crash-kill acceptance и interoperability
  с приложением Litterkeep. Это recovery-unit/failpoint evidence, не полная
  RFC 3461 wire поддержка: EHLO `DSN`, MAIL/RCPT параметры остаются выключены;
  success/delay reports и RCPT aggregation остаются GAP. G18 ACTIVE.
- Источники: [RFC 3461 §§4.3, 5.2.6-5.2.7](https://www.rfc-editor.org/rfc/rfc3461.html),
  [RFC 3464](https://www.rfc-editor.org/rfc/rfc3464.html).

### 2026-09-28: G18 failure DSN crash-window audit, now PARTIAL T389

- Исходный статический аудит зафиксировал разрыв между terminal queue state и
  публикацией `AppendDsn`. Последующий commit `a609b6f` связал failure notice с
  durable queue transition: queue recovery снова выдаёт terminal delivery с
  неподтверждённым notice, Store append идемпотентен по ключу отчёта, а
  scheduler записывает acknowledgement только после публикации.
- Повторно пройдены `queue_tests::terminal_failure_notice_is_recovered_as_due_work`
  и `store::failure_matrix_tests::append_failure_matrix_has_atomic_replay_boundary`.
  Первый закрывает/reopen-ит journal и проверяет восстановление и ack. Это не
  OS process-kill acceptance. T389 теперь PARTIAL: RFC 3461 SMTP wire negotiation
  остаётся выключенной; success/delay policy и внешняя interop не покрыты.
- Источники: [RFC 3461 §§5.2.6-5.2.7](https://www.rfc-editor.org/rfc/rfc3461.html).

### 2026-09-28: G18 RFC 3461 failure DSN fields and RET=HDRS, PARTIAL T388

- Scheduler, event-driven service и bounded queue drain передают сохранённые
  recipient-scoped MAIL/RCPT параметры в Store owner. Генератор отчёта включает
  декодированный `Original-Envelope-ID`, типизированный `Original-Recipient`,
  фактический `Final-Recipient` и корректное разделение DSN-блоков.
- `RET=HDRS` возвращает только заголовки до первого `CRLF CRLF`; используются
  `text/rfc822-headers` или RFC 6533 `message/global-headers` по charset.
  UTF-8 ORCPT и адрес получателя выбирают `message/global-delivery-status`,
  ASCII-адреса сохраняют `message/delivery-status`. MIME boundary выбирается
  по реально возвращаемым байтам; unit regressions проверяют эти варианты.
- Windows Rust 1.97.1 all-target: 1014 library + 1 CLI прошли; 4 library
  теста и 2 fixture-зависимых POP3 integration-теста ignored. Строгий Clippy,
  fmt и diff-check прошли. Linux `rust:1.97-bookworm` / Rust 1.97.1 all-target:
  1134 library + 1 CLI прошли; те же 4 + 2 теста ignored. Linux Clippy не
  запускался: image не содержит `cargo-clippy`; image не менялся.
- Docker test container был запущен с `--rm` и отсутствует после тестов.
  Повторное использование bind-mounted incremental target теряло `.o`, поэтому
  итоговый полный Linux suite прошёл на изолированном
  `./data/g18-rfc3461-report-final-linux-target`; Cargo cache лежит в
  `./data/g18-rfc3461-report-cargo`. Новых image не создавалось.
- Это внутренний failure-report checkpoint, не RFC 3461 wire acceptance:
  SMTP `DSN` не рекламируется и параметры MAIL/RCPT по-прежнему отвергаются.
  Успешные/задержанные отчёты, duplicate-RCPT aggregation, полная проверка
  ENVID/ORCPT на независимом wire-клиенте и interoperability Litterkeep
  остаются неподтверждёнными. G18 остаётся ACTIVE.
- Источники: [RFC 3461 §§4.3, 6.3](https://www.rfc-editor.org/rfc/rfc3461.html),
  [RFC 3464 §§2.2-2.3](https://www.rfc-editor.org/rfc/rfc3464.html),
  [RFC 6533 §§3-4](https://www.rfc-editor.org/rfc/rfc6533.html).

### 2026-09-28: G18 RFC 3461 terminal failure NOTIFY policy, PARTIAL T387

- Store owner связывает committed outbound job с typed MAIL/RCPT DSN metadata
  через transaction ID и сохранённый ordinal; повреждённый ordinal даёт
  `InvalidData`, а не fallback на чужую RCPT policy.
- Outbound scheduler теперь применяет RFC 3461 §5.2.6 к failure DSN: без
  NOTIFY действует default failure, явный FAILURE разрешает report, SUCCESS,
  DELAY и NEVER подавляют failure report. Политика хранится в компактном
  boxed metadata, не раздувающем каждое storage Request.
- Проверены policy unit cases и Store reopen round-trip. Windows Rust 1.97.1:
  1010 library + 1 CLI прошли, 4 ignored; strict Clippy/fmt/diff прошли. Linux
  rust:1.97-bookworm Rust 1.97.1: 1130 library + 1 CLI прошли, 4 ignored.
  Повтор на прежнем bind-mounted incremental target встретил отсутствующий `.o`;
  полный запуск на отдельном `./data/g18-rfc3461-notify-linux-target` прошёл.
- Linux strict Clippy не выполнен: image не содержит `rustup`/`cargo-clippy`;
  image не изменялся. `--rm` контейнер удалён автоматически. Это не wire
  acceptance: EHLO `DSN` и параметризованные MAIL/RCPT остаются выключены;
  SUCCESS/DELAY reports, RET, ORCPT, ENVID и объединение duplicate RCPT ещё GAP.
- Источник: [RFC 3461 §5.2.6](https://www.rfc-editor.org/rfc/rfc3461.html).

### 2026-09-28: G18 RFC 3461 durable redirect recipient ordinal, PARTIAL T386

- Outbound queue frame теперь сохраняет ordinal SMTP RCPT, чей Sieve plan
  породил redirect. Queue recovery и transition сохраняют его; queue key
  различает одинаковые конечные адреса, если исходные ordinal различны.
- Совместимый reader продолжает принимать все предыдущие owned queue frame
  форматы, у которых ordinal отсутствует.
- Regression проверяет два разных локальных mailbox RCPT, переадресованных на
  одинаковый внешний адрес, после закрытия и повторного открытия Store.
- Windows Rust 1.97.1: full all-target suite 1006 library + 1 CLI, 4 ignored;
  strict Clippy и fmt прошли. Linux Rust 1.97.1 контейнер: 1126 library + 1 CLI,
  4 ignored прошли. Linux strict Clippy не выполнен: в имеющемся image отсутствуют
  `rustup` и `cargo-clippy`; образ не изменялся. Новые временные контейнеры
  использовали `--rm`, отдельные target/cache сохранены в `./data`.
- Это recipient-link groundwork, не DSN scheduling или RFC 3461 PASS. Несколько
  RCPT, схлопываемых в один локальный mailbox, ещё не агрегируются; scheduler
  не применяет сохранённый ordinal. EHLO `DSN` остаётся выключенным.

---

[GOAL.md](../../GOAL.md) · [Навигация по документации](../README.md)
