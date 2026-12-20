# Goal ledger, часть 18 из 27

Фрагмент хронологического журнала [GOAL.md](../../GOAL.md): записи 466-488
в исходном порядке файла. Записи отражают состояние на дату записи.

### 2026-09-20: G11 offline integrity checker checkpoint

- Добавлена команда `check --data-dir`, которая получает эксклюзивную блокировку
  Store, выполняет штатный recovery framing и полностью читает каждый blob,
  принадлежащий mailbox либо ожидающей исходящей доставке.
- Checker раздельно сообщает mailbox links, уникальные referenced blobs, pending
  deliveries и orphan blobs. Orphan-файлы не удаляются. Отсутствующая ссылка
  приводит к ошибке, а redirect-only очередь правильно считается владельцем.
- Linux CLI acceptance подтвердил отказ при работающем Store owner-е с текстом
  `store writer is already active`, затем успешную проверку после остановки.
  Сырые результаты сохранены в `data/g11-check/measurements.txt`; runtime data
  находились в container-local `/data`, так как bind mount не заявлен рабочим.
- PASS gate checkpoint-а: Windows strict Clippy и 182 теста; Docker Rust 1.97
  strict Linux Clippy и 212 тестов в image `litterkeep-server:g11-check-test`.
- G11 остаётся RUNNING: ещё требуются согласованный backup/restore и повторяемый
  acceptance seed с manifest и проверкой отсутствия дубликатов.

### 2026-09-20: G10 final SMTP reply-loss and completion checkpoint

- Независимый SMTP-клиент прошёл STARTTLS/AUTH/MAIL/RCPT/DATA, отправил полный
  terminator и закрыл transport, не читая финальный ответ. Исчезновение session
  generation не отменило уже принятое задание единственного Store owner-а.
- Новая STARTTLS IMAP-сессия нашла целое письмо по Subject. Затем server process
  полностью перезапущен на том же container-local `/data`; повторный IMAP SEARCH
  снова нашёл commit. После обеих фаз lifecycle baseline был нулевым.
- Сырые сведения сохранены в `data/g10-final-reply-loss/measurements.txt`.
- PASS G10: высокоуровневые и низкоуровневые storage failures/replay, lost wake
  и completion metadata plateau, two-instance peer, 2000 TCP churn connections,
  32 simultaneous IMAP IDLE, exact 10 MiB attachment, 256 deadline batch,
  10 cooperative cancellations и финальная SMTP reply-loss граница доказаны.
  Следующая активная подцель G11.

### 2026-09-20: G10 deadline and cooperative cancellation series checkpoint

- Независимый клиент одновременно занял все 256 admission slots неполным TLS
  handshake. 257-е соединение закрыто. Через пятиисекундный deadline все 256
  owners освобождены, после чего новый полный TLS handshake получил SMTP greeting.
- Отдельная серия удерживала 10 завершённых TLS-сессий. Control `tasks` показал
  десять разных TaskId и socket lease; для каждого выполнен настоящий
  `runtime cancel`. Все команды приняты, все десять клиентов увидели закрытие.
- После deadline batch и после cancel batch все task/resource/queue/wait/event
  счётчики вернулись к нулю. Server process сохранил 2 потока. Сырые значения
  сохранены в `data/g10-deadline-cancel/measurements.txt`.
- G10 остаётся RUNNING только до матрицы потери финального SMTP-ответа после
  durable commit и общей проверки накопленных black-box доказательств.

### 2026-09-20: G10 exact 10 MiB attachment and TLS streaming checkpoint

- Аудит до теста обнаружил, что прежний лимит всего MIME-сообщения 10 MiB не
  мог вместить 10 MiB binary attachment после base64. Full-message limit и
  рекламируемый SMTP SIZE увеличены до разрешённых ТЗ 25 MiB.
- Реальный тест выявил два независимых TLS backpressure-дефекта. Input терял
  непринятый хвост большого record, потому что игнорировал partial `read_tls`;
  теперь каждый record проходит цикл read/process/drain с bounded 64 KiB.
  Output пытался одним `write_all` заполнить bounded rustls buffer; теперь
  plaintext передаётся частями и остаток остаётся у session до `POLLOUT`.
- Независимый `smtplib` через STARTTLS/AUTH отправил точное вложение 10 485 760
  байт. Полный MIME имел 14 349 525 байт. `imaplib` через STARTTLS скачал RFC822,
  стандартный Python MIME parser декодировал вложение, размер совпал, SHA-256:
  `aecf3c2ab8aca74852bca07b54136cecb3fdafdc35540068ed952c0b89538e0d`.
- После передачи control socket показал нулевой lifecycle baseline; процесс
  сохранил 2 потока. Сырые значения находятся в локальном
  `data/g10-large-attachment/measurements.txt`; runtime data были container-local.
- PASS gate: Windows 179 tests и strict Clippy; Docker Rust 1.97 strict Linux
  Clippy и 209 tests прошли в image `litterkeep-server:g10-large-test`.
- G10 остаётся RUNNING до deadline/cancel series и потери финального SMTP-ответа
  после durable commit.

### 2026-09-20: G10 simultaneous IMAP IDLE plateau checkpoint

- Независимый raw socket client открыл 32 одновременные IMAP-сессии, для каждой
  выполнил STARTTLS с проверкой CA/hostname, LOGIN, SELECT и IDLE. Во время
  удержания control socket показал 32 task и 32 leased TCP/TLS resource.
- Процесс сохранил ровно 2 потока. После `DONE`, tagged completion и LOGOUT все
  task/resource/queue/wait/event счётчики вернулись к нулевому baseline.
- После первого authentication churn allocator удержал RSS 219288 KiB. Поэтому
  профиль выполнен повторно: после второго полного цикла RSS равен 219324 KiB,
  прирост только 36 KiB, число потоков осталось 2. Это bounded plateau, а не
  ложное требование возврата allocator к начальному RSS.
- Сырые значения сохранены в `data/g10-imap-idle/measurements.txt`. Runtime
  использовал container-local `/data`; shared bind mount не заявлен рабочим.
- G10 остаётся RUNNING: ещё требуются 10 MiB transfer, deadline/cancel series и
  потеря финального SMTP-ответа после durable commit.

### 2026-09-20: G10 TCP churn resource plateau checkpoint

- Независимый Python socket client выполнил исходный, не уменьшенный профиль:
  10 одинаковых циклов по 100 соединений, в каждом 50 SMTP и 50 IMAP, с
  ограниченной одновременностью 20. Затем профиль полностью повторён для
  одновременного измерения RSS и числа потоков.
- После каждого из 20 циклов настоящий local control socket вернул нулевые
  ready/wait/cancel/terminal task records, нулевые available/leased/quarantined/
  closed resources, нулевые ready queue, wait registrations и tracked events.
- Во всех десяти циклах повторного прогона Linux `docker top` показал RSS
  3316 KiB и ровно 2 потока server process. После нагрузки дополнительные
  SMTP/IMAP соединения прошли, поэтому плато не получено ценой остановки reactor.
- Сырые измерения сохранены в локальной поддиректории
  `data/g10-resource-plateau/measurements.txt`. Runtime использовал
  container-local `/data`: зависающий bind mount диска H не заявлен рабочим.
- Runtime image: `litterkeep-server:g10-churn`; container:
  `litterkeep-g10-churn`. G10 остаётся RUNNING до 32 IMAP IDLE, 10 MiB transfer,
  deadline/cancel series и границы финального SMTP-ответа.

### 2026-09-20: G10 low-level blob I/O failure checkpoint

- Production-путь публикации blob получил тестовый перехватчик пяти реальных
  I/O-операций: создание temp-файла, partial/short write, file `sync_all`,
  атомарный rename и directory sync. Проверка не подменяет код отдельной
  тестовой реализацией.
- Short-write инъекция действительно сохраняет только половину payload в temp
  и возвращает I/O error. После полного переоткрытия Store recovery удаляет
  temp, неполное письмо остаётся невидимым, а следующий append проходит.
- Ошибка directory sync моделирует неопределённость после rename: окончательное
  orphan-имя может существовать, но без transaction commit оно не публикуется.
  Следующая транзакция выбирает другой blob id и сохраняет правильные байты.
- PASS checkpoint: Windows 179 tests; strict Clippy, fmt, diff и структурный
  аудит. Docker Rust 1.97 strict Linux Clippy и 209 tests прошли в image
  `litterkeep-server:g10-blob-failures`.
- G10 остаётся RUNNING: нужны границы финального SMTP-ответа и сетевой resource
  plateau с сохранёнными сырыми измерениями.

### 2026-09-20: G10 append failure and replay boundary checkpoint

- Append pipeline получил девять типизированных failpoint-границ: публикация
  blob, запись outbound queue, Sieve diagnostics, первая mailbox frame, sync
  mailbox directory, recent journal, sync commit frame, sync transaction
  directory и граница перед публикацией результата в памяти.
- Для каждой границы тест создаёт новое хранилище, получает ошибку операции,
  проверяет переход единственного writer в `Poisoned`, запрет последующей
  записи тем же владельцем, затем полностью переоткрывает данные с диска.
- До durable commit письмо после replay невидимо. Начиная с синхронизированной
  commit frame письмо видимо и его исходные байты совпадают. Тем самым отдельно
  зафиксирована допустимая неопределённость ответа вызывающему после durable
  commit без повторной или частичной публикации сообщения.
- PASS checkpoint: Windows 178 tests; strict Clippy, fmt, diff и структурный
  аудит. Docker Rust 1.97 strict Linux Clippy и 208 tests прошли в image
  `litterkeep-server:g10-store-failure-matrix`.
- G10 остаётся RUNNING: нужны низкоуровневые инъекции short write, rename и
  fsync, а также сетевой churn plateau по live resources и buffers.

### 2026-09-20: G10 bounded event metadata plateau checkpoint

- Аудит обнаружил фактический unbounded рост: каждый уникальный scheduler
  `Completion(request_id)` оставался в `event_versions` после пробуждения.
  При долгой работе это превращало registry в бесконечную историю завершений.
- Event lifecycle вынесен в отдельный `runtime/event_control.rs`. Одноразовое
  событие удаляется только после фактического signal, снятия wait registration
  и перехода владельца в Ready/Cancelling. Сигнал без waiter сохраняет version,
  поэтому защита от lost wake не ослаблена.
- Retirement task дополнительно удаляет его Timer/Cancel metadata. Runtime
  `Stats` и CLI теперь показывают `tracked_events`, поэтому плато наблюдаемо, а
  не скрыто внутри HashMap.
- Churn test выполнил 10 000 разных completion cycles для одного task и получил
  `tracked_events=0`, `wait_registrations=0`, `ready_queue_depth=1`.
- PASS checkpoint: Windows 177 tests и strict Clippy. Docker Rust 1.97 strict
  Linux Clippy и 207 tests прошли в image
  `litterkeep-server:g10-event-plateau`. Runtime image
  `litterkeep-server:g10-runtime` через реальный control socket вернул baseline
  `tracked_events=0`.
- G10 остаётся RUNNING: требуется расширить storage failpoint/crash matrix и
  выполнить сетевой churn plateau по live resources/buffers.

### 2026-09-20: G09 two-instance exchange and completion checkpoint

- Два одновременно работающих экземпляра нашего бинарника запущены в отдельной
  Docker-сети с разными container-local `/data`: source с постоянным outbound
  scheduler и destination с собственным plaintext peer SMTP listener.
- Независимые ManageSieve/SMTP clients создали две последовательные redirect
  delivery `remote@peer.test`. Source scheduler после первой и второй job
  вернулся в Waiting, его observed event version вырос с 82 до 108.
- На destination после первой доставки реальный lifecycle показал SMTP
  `TASK id=1:1 state=Ready held=1:1`. После второй доставки сохранились тот же
  TaskId и тот же socket ResourceId. Это доказывает две SMTP transaction через
  одно принятое TCP-соединение, без второго accept/handshake.
- После полного restart destination запущен с IMAP STARTTLS. Независимый
  `imaplib` нашёл оба разных Subject в ящике `remote`, подтвердив долговечную
  доставку, а не только прохождение scheduler state machine.
- Ранее пройденные Linux real-socket tests подтверждают implicit-TLS route,
  проверку CA/SAN, deadline, dirty/reset pool policy, durable retry и DSN.
  Текущий внешний обмен проверял локальный plaintext MTA peer, что соответствует
  выбранному локальному межсерверному профилю и не заявляется публичным MTA.
- PASS G09: обмен двух экземпляров и server-side reuse доказаны вместе с
  retry/DSN/cancellation invariants. Следующая активная подцель G10.

### 2026-09-20: G08 independent runtime-error and completion checkpoint

- Новый независимый socket/smtplib/imaplib test загрузил через ManageSieve
  активный script с 17 redirect actions и отдельно script с redirect при восьми
  итоговых `Received` hops. SMTP в обоих случаях принял письмо, а IMAP доказал
  RFC-safe implicit keep вместо потери или частичного применения плана.
- После полного restart контейнера оба письма снова найдены через IMAP SEARCH.
  Offline `sieve-errors /data bob` прочитал долговечные typed diagnostics
  `redirect-limit` и `redirect-loop` с transaction/script version.
- На том же текущем бинарнике повторно прошёл полный положительный независимый
  путь ManageSieve literal/commands -> SMTP -> Sieve `fileinto Invoices` ->
  IMAP UID SEARCH/FETCH.
- Runtime image использует container-local `/data`, endpoints:
  SMTP `127.0.0.1:22587`, IMAP `127.0.0.1:22143`, ManageSieve
  `127.0.0.1:24190`. Shared host `./data` не заявлен проверенным из-за ранее
  зафиксированного зависания Docker Desktop bind I/O.
- PASS G08: сетевой upload/activate реально влияет на доставку, invalid update
  не заменяет active version, bounded execution при ошибке сохраняет письмо,
  diagnostic/replay и лимиты доказаны. Следующая активная подцель G09.

### 2026-09-20: G06 independent network and completion checkpoint

- Независимый Python `imaplib` через реальный TCP выполнил STARTTLS, LOGIN,
  APPEND и полный заявленный SEARCH matrix: persistent/session flags,
  sequence/UID sets, OR/NOT, TEXT, INTERNALDATE и RFC 5322 sent date.
- Вторая одновременно открытая IMAP-сессия прочитала тот же snapshot. После
  полного restart контейнера повторная сессия подтвердила сохранённые UID,
  flags, content/date results и переход присвоенного `Recent` в `Old`.
- Повторён обязательный сквозной smoke: независимый `smtplib` отправил письмо
  Alice через STARTTLS/AUTH, `imaplib` прочитал его у Bob, MIME-вложение совпало
  побайтно; SHA-256
  `f3a25aa93aa2fbba28d79260535bbd6a5eb0fc1c24a8b0f04e12b484c1dfe363`.
- Runtime image: `litterkeep-server:g06-network`; host endpoints проверки:
  SMTP `127.0.0.1:21587`, IMAP `127.0.0.1:21143`. Данные этой проверки жили в
  `/data` container layer, потому что Docker Desktop daemon всё ещё не способен
  завершить старые процессы на shared `./data`. Это не заявлено как проверка
  bind-mount durability.
- PASS G06: папки/Sent/Drafts, flags, UID/UIDPLUS, IDLE, две сессии, Recent,
  partial FETCH и базовый SEARCH имеют unit/integration и независимые сетевые
  доказательства; ожидающая IDLE-сессия не получает отдельный поток.
- Следующая активная подцель G08. G07 уже PASS; G08 и G09 ещё RUNNING.

### 2026-09-20: G06 sent-date SEARCH checkpoint

- SEARCH AST, parser и evaluator поддерживают `SENTBEFORE`, `SENTON` и
  `SENTSINCE`. Они сравнивают календарный UTC-день RFC 5322 `Date`, тогда как
  `BEFORE`, `ON` и `SINCE` по-прежнему используют сохранённый INTERNALDATE.
- Парсер отправленной даты вынесен в отдельный файл. Он принимает базовый RFC
  5322 date-time с необязательным weekday, временем с секундами либо без них и
  числовой timezone. Некорректная дата, obsolete named zone и отсутствие
  `Date` не подменяются INTERNALDATE и не дают ложного совпадения.
- Header block по-прежнему разбирается не более одного раза на сообщение даже
  при boolean-композиции sent-date, header и body criteria.
- PASS: Windows 176 tests, strict Clippy и format. Docker Rust 1.97 strict Linux
  Clippy и 206 tests прошли в image
  `litterkeep-server:g06-search-sent-date`.
- G06 остаётся RUNNING: полный обязательный сетевой
  SEARCH/concurrent/reconnect matrix ещё не завершён; расширения за пределами
  заявленного профиля продолжают получать BAD.

### 2026-09-20: G06 sequence-set SEARCH checkpoint

- SEARCH принимает самостоятельный message sequence-set и отдельный
  `UID <sequence-set>` criterion. Пространство фильтра не смешивается с
  `SEARCH`/`UID SEARCH` addressing, которое определяет только числа ответа.
- Существующий bounded `SequenceSet` переиспользован без строковых сравнений и
  разворачивания диапазонов. Для SEARCH добавлен allocation-free lookup с
  лимитом 64 wire-диапазона; `*` разрешается относительно snapshot maximum
  sequence либо maximum UID.
- Evaluator получает типизированные координаты одного immutable snapshot.
  Production evaluator и его unit tests разделены по файлам, оба меньше 300
  строк; прямого индексирования коллекций не добавлено.
- PASS: Windows 174 tests, strict Clippy и format. Docker Rust 1.97 strict Linux
  Clippy и 203 tests прошли в image `litterkeep-server:g06-search-sets`.
- G06 остаётся RUNNING: sent-date SEARCH criteria и независимая сетевая
  SEARCH/concurrent/reconnect matrix ещё не завершены.

### 2026-09-20: G06 complete system and session flag SEARCH checkpoint

- SEARCH AST и parser теперь типизированно поддерживают `ANSWERED`,
  `UNANSWERED`, `FLAGGED`, `UNFLAGGED`, `DRAFT`, `UNDRAFT`, `RECENT`, `OLD` и
  `NEW` вместе с ранее реализованными `SEEN`, `UNSEEN`, `DELETED` и
  `UNDELETED`.
- Persistent flags читаются из immutable mailbox snapshot. `RECENT`, `OLD` и
  `NEW` вычисляются только по session-local `selected_recent`; `NEW` означает
  `RECENT` и отсутствие `Seen`, не создавая ложного persistent-флага.
- Исправлена композиция boolean SEARCH: вложенные `NOT` и `OR`, содержащие
  `HEADER` или `BODY`, теперь заранее требуют единственный разбор header block.
  Отдельный regression test фиксирует эту границу.
- PASS: Windows 172 tests, strict Clippy, format, structural gate и
  `git diff --check`. Docker Rust 1.97 strict Linux Clippy и 200 tests прошли в
  image `litterkeep-server:g06-search-flags`.
- G06 остаётся RUNNING: sequence-set/UID и sent-date SEARCH criteria, а также
  независимая сетевая SEARCH/concurrent/reconnect matrix ещё не завершены.

### 2026-09-20: G06 SEARCH date and boolean checkpoint

- SEARCH AST поддерживает `BEFORE`, `ON`, `SINCE`, `NOT`, бинарный `OR` и
  вложенные parenthesized groups. Последовательность criteria внутри и вне
  группы остаётся неявным AND по IMAP4rev1, незакрытая или лишняя скобка
  отвергается parser-ом.
- Date parser вынесен в отдельный typed `SearchDate`: wire-строка проверяется
  существующей Gregorian/UTC арифметикой `MailDate`, после чего executor
  сравнивает только номер календарного дня с сохранённым INTERNALDATE.
- Unit tests покрывают parser tree, невалидную дату, границы ON/BEFORE/SINCE и
  short-circuit OR/NOT. Неподдержанные SENT-date и прочие keys всё ещё получают
  BAD, поэтому профиль не выдаёт неполную семантику за пустой успех.
- PASS: Windows 171 tests, strict Clippy и format. Docker Rust 1.97 strict
  Linux Clippy и 197 tests прошли в финальном image
  `litterkeep-server:g06-search-boolean-date-final`.
- G06 остаётся RUNNING: расширение остальных базовых flag/date criteria и
  независимая сетевая SEARCH/concurrent/reconnect matrix ещё не завершены.

### 2026-09-20: G06 typed content SEARCH checkpoint

- SEARCH больше не ограничен пятью flag predicates. Typed AST поддерживает
  `FROM`, `TO`, `CC`, `BCC`, `SUBJECT`, произвольный `HEADER`, `BODY`, `TEXT`,
  `LARGER`, `SMALLER` и неявный AND нескольких последовательных criteria для
  обычного и UID SEARCH. Неизвестный criterion и отсутствующий аргумент
  по-прежнему дают BAD, а не ложный пустой SEARCH.
- Сопоставление работает над immutable bytes согласованного mailbox snapshot.
  ASCII-поиск регистронезависим; BODY исключает header block, TEXT включает всё
  сообщение. MIME header block разбирается не более одного раза на сообщение и
  только для запроса, которому нужны header/body boundaries.
- PASS: Windows 169 tests, strict Clippy и format. Docker Rust 1.97 strict
  Linux Clippy и 194 tests прошли в image
  `litterkeep-server:g06-search-profile`.
- G06 остаётся RUNNING: date criteria, отрицание/OR и независимый сетевой
  SEARCH/concurrent/reconnect matrix ещё не завершены.

### 2026-09-20: G06 IDLE fan-out and Recent ownership checkpoint

- RFC 3501 оставляет неопределённым, какая из одновременно selected sessions
  увидит новое письмо с `\Recent`. Профиль продукта фиксирует более простую
  проверяемую политику: все уже selected sessions получают session-local
  marker вместе с durable EXISTS; durable кандидат остаётся до первого
  будущего SELECT, который атомарно claim-ит его. Следующий SELECT marker уже
  не получает, поэтому `\Recent` не становится persistent message flag.
- Интеграционный Store/reactor test подтверждает live notification двум
  владельцам, однократный durable claim будущим SELECT и пустой следующий
  SELECT. Отдельный профиль создаёт 32 настоящих socket lease в одном
  Orchestrator, доставляет каждому независимый bounded EXISTS buffer и
  проверяет ровно 32 task/resource без session threads.
- PASS: Windows 167 tests, strict Clippy и format. Docker Rust 1.97 strict
  Linux Clippy и 191 tests прошли в image
  `litterkeep-server:g06-idle-matrix`.
- G06 остаётся RUNNING: расширенный SEARCH профиль и независимая сетевая
  concurrent/reconnect matrix ещё не завершены; Docker bind mount `./data`
  на этой машине остаётся непригодным для честного black-box запуска.

### 2026-09-20: G06 isolated IMAP IDLE overflow checkpoint

- Unsolicited IMAP notifications больше не возвращают общую reactor error при
  переполнении bounded session output. Отстающий подписчик получает typed
  `SessionTermination::NotificationOverflow`; его неотправленные буферы
  очищаются, а lease закрывается единым путём lifecycle cleanup после dispatch.
- Остальные selected/IDLE-сессии продолжают получать durable EXISTS, FLAGS,
  EXPUNGE и COPY/MOVE projection. Отдельный Linux test заполняет очередь одного
  подписчика до `MAX_OUTPUT`, проверяет корректный EXISTS у второго и доказывает
  удаление только одного task/resource owner без утечки metadata.
- PASS: Windows `cargo test` (167 tests), strict Clippy и format. Docker Rust
  1.97 strict Linux Clippy и 189 tests прошли в image
  `litterkeep-server:g06-idle-overflow-final`.
- Docker Desktop file sharing перепроверен фактическим `alpine:3.22` bind mount
  `H:/github/mail-server/data:/data`. Обращение к `/data` снова зависло, а
  daemon не смог завершить контейнер в штатный срок. Поэтому сетевой black-box
  сценарий не объявлен выполненным, G06 остаётся RUNNING.

### 2026-09-20: G08 redirect route and loop policy checkpoint

- Общий `redirect_policy` разбирает mailbox в typed `Domain::PeerTest`,
  проверяет bounded dot-atom и канонизирует domain. Первый локальный профиль
  разрешает только `peer.test`; `litterkeep.test`, неизвестный domain и
  malformed address не могут попасть в outbound queue.
- Store применяет policy после bounded Sieve execution. Запрещённый route или
  восемь уже существующих `Received` fields отбрасывают весь частичный план,
  выполняют implicit keep и атомарно публикуют versioned Sieve diagnostic.
- Sieve projection теперь читает ordered MIME header fields напрямую, поэтому
  повторные `Received` не схлопываются `BTreeMap` и loop budget проверяет
  фактическую цепочку trace headers.
- Outbound worker повторяет ту же policy до получения connection из pool.
  Повреждённый/старый queue job не открывает socket; typed `InvalidInput`
  становится terminal `PermanentFailure` с DSN `5.7.1 RoutePolicy`, а не
  расходует transient retry budget.
- PASS: Windows `cargo test --all-targets --locked` (167 tests), strict Clippy,
  format. Docker Rust 1.97 strict Linux Clippy и 188 tests прошли в image
  `litterkeep-server:g08-redirect-policy-gate`.
- G08 остаётся RUNNING только до независимого сетевого runtime-error/loop
  matrix. Его запуск всё ещё невозможен на `./data` из-за зависшего runtime
  bind mount Docker Desktop; unit/integration доказательство не выдано за
  black-box PASS.

### 2026-09-20: G08 transactional Sieve runtime-error checkpoint

- Bounded executor возвращает typed `ExecutionError`, а не строку. При runtime
  error частично построенный DeliveryPlan отбрасывается полностью и применяется
  RFC-safe implicit keep, поэтому уже принятое письмо не теряется и redirect из
  недовыполненного плана не публикуется.
- Диагностика содержит account, точную version активного script, transaction ID
  и typed error code. Она записывается до общей Store commit-точки и при replay
  фильтруется по committed transaction IDs вместе с mailbox/queue state.
  Оборванная transaction поэтому не показывает ложную ошибку пользователю.
- Добавлена offline-команда `litterkeep-server sieve-errors <data-dir>
  <account>` со стабильным TSV-выводом. Она фактически запущена на локальном
  `./data/g08-sieve-diagnostics`; пустой новый Store вернул только корректный
  header, не создавая фиктивных записей.
- Store tests вызывают реальный runtime redirect limit: исходное письмо попадает
  в INBOX, outbound queue остаётся пустой, версия и причина переживают reopen.
  Failpoint после mailbox frame доказывает, что до global commit не видны ни
  письмо, ни предварительно записанная Sieve diagnostic.
- Повторный RCPT одного account дедуплицируется через `HashSet` до исполнения
  правила, поэтому не создаёт несколько одинаковых redirect jobs или ошибок.
- Recovery обрезает только оборванный tail diagnostic journal до выдачи writer,
  но отклоняет завершённый повреждённый frame. После ошибки записи Store
  становится poisoned и не дописывает данные за неопределённым tail.
- Diagnostic journal имеет явную квоту 1 MiB. Её исчерпание останавливает
  transaction до global commit и SMTP success, сохраняя проверяемую семантику.
- PASS: Windows `cargo test --all-targets --locked` (161 tests), strict Clippy и
  format. Docker Rust 1.97 strict Linux Clippy и 182 tests прошли в image
  `litterkeep-server:g08-runtime-error-gate`.
- G08 остаётся RUNNING: независимый сетевой runtime-error test не запускался,
  поскольку Docker Desktop bind mount по-прежнему зависает на `init /data`.
  Осталась отдельная проверка redirect route/loop policy и полный replay matrix.

### 2026-09-20: G08 Sieve implicit keep semantics checkpoint

- Исполнитель Sieve теперь хранит typed-состояние `Implicit`, `Cancelled` или
  `Explicit`. Действия `redirect`, `fileinto` и `discard` отменяют только
  implicit keep; ранее выполненный explicit `keep` сохраняется независимо от
  порядка последующих delivery actions.
- Исправлена ошибочная Store-проверка, которая считала INBOX обязательным для
  одиночного `redirect`. Теперь redirect-only transaction создаёт durable
  outbound job без mailbox link, сохраняет исходный envelope sender и после
  terminal transition не восстанавливает job при reopen.
- Отдельный Store test подтверждает составной план `keep; redirect`: INBOX link
  и outbound job фиксируются вместе и оба восстанавливаются после повторного
  открытия Store. Unit test языка дополнительно проверяет сочетание explicit
  keep, redirect и fileinto.
- Тесты Store вынесены в отдельный предметный файл, поэтому production-файл
  снова укладывается в лимит 300 строк без `mod.rs` и без смешивания тестовой и
  рабочей ответственности.
- PASS: Windows `cargo test --all-targets --locked` (156 tests), strict Clippy,
  format и `git diff --check`. Docker Rust 1.97 strict Linux Clippy и 177 tests
  прошли в image `litterkeep-server:g08-implicit-keep-gate`.
- G08 остаётся RUNNING: ещё не завершены полный runtime-error/replay matrix и
  независимый сетевой redirect-only сценарий без дополнительного `discard`.
  Его нельзя объявлять PASS по одним unit/integration тестам; runtime bind mount
  Docker Desktop ранее зависал даже после включения file sharing.

### 2026-09-20: G06 IMAP AUTHENTICATE PLAIN checkpoint

- Устранена ложная capability: `AUTHENTICATE PLAIN` теперь имеет typed
  mechanism, optional SASL initial response, continuation state, явную отмену
  `*`, общий authzid policy и асинхронную проверку тем же Argon2 Store worker,
  что LOGIN/SMTP/POP3/ManageSieve. Tagged completion различает LOGIN и
  AUTHENTICATE через enum, а не строковое восстановление команды.
- LOGIN и AUTHENTICATE запрещены до реального TLS и после уже успешной
  аутентификации. Plaintext listener больше не рекламирует `AUTH=PLAIN`.
  `SASL-IR` объявляется в TLS capability, поскольку initial response реально
  принимается и проверяется.
- Общий входной dispatcher отделён от IMAP command dispatcher; SASL
  continuation обрабатывается до обычной command grammar и остаётся
  собственностью одной session. Это сохраняет file-level ответственность и
  лимит 300 строк.
- Добавлена фактическая матрица rev1 в `docs/imap-profile.md`: реализованные
  команды, ограниченный SEARCH профиль и явно не заявленные расширения.
- PASS: Windows `cargo test --all-targets --locked` (154 tests), strict Clippy,
  format. Docker Rust 1.97 strict Linux Clippy и 175 tests прошли в image
  `litterkeep-server:g06-imap-auth-gate`. Linux integration использует реальный
  TCP socket, event wake через `poll`, account journal и Argon2 worker; отдельно
  проверены успешный continuation, cancel, plaintext denial и повторный вход.
- Независимый `tests/blackbox/imap_authenticate.py` проверяет обе wire-формы и
  capability до/после STARTTLS; `py_compile` PASS, сетевой запуск NOT RUN из-за
  зафиксированного зависания runtime bind mount Docker Desktop.
- G06 остаётся RUNNING до завершения всей concurrent-change/error matrix и
  независимой сетевой проверки AUTHENTICATE после восстановления bind-mount
  runtime Docker Desktop.

---

[GOAL.md](../../GOAL.md) · [Навигация по документации](../README.md)
