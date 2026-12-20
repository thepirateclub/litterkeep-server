# Goal ledger, часть 15 из 27

Фрагмент хронологического журнала [GOAL.md](../../GOAL.md): записи 389-417
в исходном порядке файла. Записи отражают состояние на дату записи.

### 2026-09-25: G17 Sieve RFC 5228 string-list grammar checkpoint

- Квадратный `string-list` теперь требует одну или более строк; соседние
  элементы разделяются ровно одной запятой. Пустые списки, пропуск разделителя,
  ведущая/завершающая и повторная запятые отклоняются во всех командах и тестах,
  использующих общий parser.
- PASS: Windows Rust 1.97.1, fmt, 311 тестов, strict Clippy и diff check;
  Linux Docker Rust 1.97, strict Clippy и 351 тест. Независимый ManageSieve
  STARTTLS acceptance отверг список без запятой и принял корректный список;
  полный SMTP -> Sieve -> IMAP сценарий прошёл. Stage
  `./data/g17-sieve-string-list`; тестовый контейнер удалён,
  `litterkeep-g12-phone` оставлен. Интеграция с приложением Litterkeep не
  проверялась. G17 остаётся RUNNING.

### 2026-09-25: G17 Sieve RFC 5228 test-list grammar checkpoint

- `allof`/`anyof` теперь требуют `test-list` в круглых скобках, разделённый
  запятыми и содержащий минимум один тест. Квадратная форма string-list
  больше не принимается на этом месте; проверки покрывают пустой список,
  пропущенную/висячую запятую и вложенные тесты.
- PASS: Windows Rust 1.97.1, fmt, 310 тестов, strict Clippy и diff check;
  Linux Docker Rust 1.97, strict Clippy и 350 тестов. Независимый ManageSieve
  STARTTLS-клиент отверг квадратный `allof`, принял nested parenthesized
  `allof`/`anyof`, сохранил и активировал script. Сквозная SMTP -> Sieve ->
  IMAP доставка в `Invoices` прошла. Stage `./data/g17-sieve-test-list`;
  временный контейнер удалён, `litterkeep-g12-phone` сохранён. Интеграция с
  приложением Litterkeep не проверялась. G17 остаётся RUNNING.

### 2026-09-25: G17 Sieve RFC 5228 quoted-string checkpoint

- Quoted-string лексер сохраняет CRLF, принимает quoted-other escape как
  символ после обратной косой черты и отвергает NUL. Вне строки допускаются
  только space, HTAB и пары CRLF; непарные CR/LF отвергаются.
- PASS: Windows Rust 1.97.1, fmt, 309 тестов, strict Clippy и diff check;
  Linux Docker Rust 1.97, strict Clippy и 349 тестов. Независимый ManageSieve
  STARTTLS-клиент через CHECKSCRIPT принял CRLF в строке и `\a`, отверг NUL и
  одиночный LF, затем сохранил/активировал script. SMTP -> Sieve -> IMAP
  доставка в `Invoices` прошла. Stage `./data/g17-sieve-quoted-string`;
  временный контейнер удалён, `litterkeep-g12-phone` сохранён. Проверка
  приложения Litterkeep не выполнялась. G17 остаётся RUNNING.

### 2026-09-25: G17 Sieve RFC 5228 require-order checkpoint

- Parser отклоняет `require`, если до него встретилась любая обычная команда;
  несколько `require` до первой команды остаются допустимыми. Проверка
  закреплена unit regression и независимой ManageSieve сетевой загрузкой.
- PASS: Windows Rust 1.97.1, fmt, 307 тестов, strict Clippy и diff check;
  Linux Docker Rust 1.97, strict Clippy и 347 тестов. Независимый ManageSieve
  клиент проверил отказ позднего `require`, сохранил и активировал корректный
  script, после чего SMTP доставил письмо в `Invoices` и IMAP его прочёл.
  Stage `./data/g08-sieve-require-order`; временный контейнер удалён,
  `litterkeep-g12-phone` сохранён. Проверка приложения Litterkeep не заявляется.
  G17 остаётся RUNNING.

### 2026-09-25: G16 POP3 RFC 1939 repeated DELE checkpoint

- `DELE n` теперь возвращает `-ERR`, если `n` уже отмечен до `RSET`; решение
  кодируется типизированным `DeleteError`, а не проверкой текста. Это правило
  RFC 1939 §5, в котором номер удалённого сообщения недопустим для повторной
  команды DELE.
- PASS: Windows Rust 1.97.1, 306 тестов, strict Clippy, fmt, Python compile и
  diff check. Linux Docker test target: strict Clippy и 346 тестов. Независимый
  Python POP3-клиент отправил два письма по SMTP и проверил отказ повторного
  DELE, видимость STAT/LIST/UIDL, RSET и durable QUIT. Stage
  `./data/g16-pop3-dele-repeat-final2`; временный контейнер удалён,
  `litterkeep-g12-phone` сохранён. Интеграция с приложением Litterkeep не
  проверялась. G16 остаётся RUNNING.

### 2026-09-25: G14 RFC 3501 legacy RFC822 section FETCH checkpoint

- Реализованы обязательные для рекламируемого IMAP4rev1 data items
  `RFC822.HEADER` и `RFC822.TEXT`. Ответы сохраняют legacy labels, используют
  общий BODY section selector и возвращают точные байты. Header не меняет
  `\\Seen`; чтение TEXT сначала durable фиксирует `\\Seen`.
- PASS: Windows Rust 1.97.1, 306 тестов, strict Clippy, fmt и diff check;
  Linux Docker Rust 1.97, strict Clippy и 346 тестов. Независимый SMTP-to-IMAP
  acceptance проверил исходные header/body octets, response labels и Seen
  до/после обоих items. Stage `./data/g14-rfc822-fetch`. Тестовый контейнер
  удалён, `litterkeep-g12-phone` сохранён. Интеграция с приложением Litterkeep
  не проверялась. G14 остаётся RUNNING.

### 2026-09-25: G14 RFC 2047 address phrase checkpoint

- RFC 2047 encoded-word теперь распознаётся в отдельных словах unquoted
  display-name/group phrase; пробел между соседними encoded-word игнорируется.
  Некорректное слово сохраняется как видимый текст, чтобы оно не мешало
  обработке сообщения, а quoted display-name остаётся буквальным.
- PASS: Windows Rust 1.97.1, 305 тестов, strict Clippy, fmt и diff check;
  Linux Docker Rust 1.97, strict Clippy и 345 тестов. Независимый Linux
  STARTTLS IMAP acceptance проверил ENVELOPE и FROM SEARCH на encoded phrase,
  плюс Sender и quoted Reply-To. Stage `./data/g14-rfc2047-address-phrase`.
  Временный контейнер удалён; `litterkeep-g12-phone` сохранён. Интеграция с
  приложением Litterkeep не проверялась. G14 остаётся RUNNING.

### 2026-09-25: G16 POP3 RFC 1939 deleted-message visibility checkpoint

- Исправлено правило UPDATE: после `DELE` отмеченное сообщение немедленно
  исключается из `STAT`, многострочных `LIST`/`UIDL` и отклоняется для одиночных
  `LIST n`/`UIDL n`; номера остальных сообщений сохраняются в snapshot.
  `RSET` восстанавливает отображение, а успешный `QUIT` durable удаляет только
  отмеченный UID. Это соответствует RFC 1939 §§5-6.
- PASS: Windows Rust 1.97.1, 287 тестов и strict Clippy; Linux Docker Rust
  1.97, strict Clippy и 327 тестов. Независимый Linux runtime acceptance
  доставил два сообщения через SMTP и проверил POP3 STAT/LIST/UIDL после DELE,
  восстановление через RSET и окончательное удаление ровно одного UID по QUIT.
  Stage `./data/g16-pop3-deleted-visibility-final2`; тестовый контейнер удалён,
  `litterkeep-g12-phone` сохранён.
- G16 остаётся RUNNING.

### 2026-09-25: G16 POP3 RFC 8314 QUIT shutdown checkpoint

- После успешного POP3 QUIT reactor дожидается отправки `+OK`, инициирует
  TLS `close_notify`, и освобождает session/maildrop lease только после flush
  alert. QUIT в authorization и завершённый durable UPDATE проходят одним
  выходным lifecycle; plaintext POP3 также дожидается ответа перед закрытием.
- PASS: Windows Rust 1.97.1: 286 тестов и strict Clippy. Linux Docker Rust 1.97
  strict Clippy и 326 тестов. Независимый implicit-TLS socket test проверил
  greeting/authentication/QUIT и завершил TLS `unwrap()` без EOF/truncation;
  значит сервер отправил close alert после `+OK`. Stage `./data/g16-pop3-rfc8314-close-final`;
  тестовый контейнер удалён, `litterkeep-g12-phone` сохранён.
- Peer-initiated close alert без QUIT и аварийные transport closures остаются
  вне graceful-shutdown guarantee. G16 остаётся RUNNING.

### 2026-09-25: G16 POP3 MIME binary CTE checkpoint

- MIME tree рекурсивно определяет `Content-Transfer-Encoding: binary` во всех
  распознаваемых сущностях, в том числе в `multipart/*` подтипах, ранее
  трактовавшихся как непрозрачные листья. POP3 `TOP` и `RETR` отклоняют такое
  сообщение и в UTF8 mode, как требует RFC 6856 §2.1.
- PASS: Windows Rust 1.97.1: 286 тестов и strict Clippy. Linux Docker Rust
  1.97: strict Clippy и 326 тестов. Независимый Linux runtime acceptance
  сделал IMAP STARTTLS/APPEND multipart письма с `binary` CTE и NUL в теле,
  затем подтвердил отказ POP3 TOP/RETR даже после UTF8. Повторно прошли SMTP
  UTF8 delivery, POP3 LANG/UTF8/STLS сценарии. Данные находятся в
  `./data/g16-pop3-binary-cte-nested`; тестовый контейнер удалён, постоянный
  `litterkeep-g12-phone` сохранён.
- Ограничение: если MIME parser не строит дерево, наличие вложенного binary CTE
  не устанавливается и не считается проверенным. RFC 6856 в целом, conversion
  legacy charset и UTF-8 credentials остаются непокрытыми. G16 остаётся RUNNING.

### 2026-09-25: G16 POP3 SASL PLAIN over TLS checkpoint

- Реализован POP3 `AUTH PLAIN` с initial response и continuation, отменой `*`,
  строгой Base64/PLAIN-разборкой и credential path через существующую
  аутентификацию. До TLS механизм не рекламируется и AUTH отклоняется; после
  STLS capability меняется на `SASL PLAIN`, а `STLS` исчезает. После успешной
  аутентификации capability остаётся доступной, повторный AUTH отклоняется.
- PASS: Windows Rust 1.97.1: 276 тестов и strict Clippy. Чистая Linux Docker
  сборка Rust 1.97: strict Clippy и 316 тестов. Независимый socket acceptance
  подтвердил оба варианта AUTH PLAIN, cancel, TLS capability и ошибки для
  неподдерживаемого SCRAM. Проверка использовала отдельный
  `./data/g16-pop3-sasl-plain`; временный контейнер удалён,
  `litterkeep-g12-phone` сохранён.
- Последующая сверка RFC 5034 §4 выявила важную семантику: отказ AUTH не должен
  менять состояние так, будто AUTH не выполнялся, чтобы клиент мог повторить
  попытку или продолжить прежнюю USER/PASS пару. Добавлено восстановление этого
  состояния при malformed PLAIN, отмене, отказе backend и занятом maildrop.
- PASS update: Windows Rust 1.97.1: 278 тестов и strict Clippy; чистый Linux
  Docker Rust 1.97: strict Clippy и 318 тестов. Независимый Linux-target
  `tests/blackbox/pop3_reply_lines.py` повторил AUTH после неверного пароля и
  прошёл прежние SASL/CAPA/line-limit сценарии на отдельном
  `./data/g16-pop3-auth-failure-final`. Runtime image собран отдельно от
  verification target; тестовый контейнер удалён, постоянный
  `litterkeep-g12-phone` оставлен.
- G16 по-прежнему покрывает только SASL PLAIN. SCRAM и прочие механизмы,
  полная RFC 5034 совместимость и взаимодействие с litterkeep не проверены.

### 2026-09-25: G16 POP3 UTF8 mode checkpoint

- CAPA сообщает `UTF8` без аргумента `USER`, так как имена/пароли учётных
  записей остаются ASCII. Команда `UTF8` переключает сессию в UTF-8 mode;
  до переключения `LIST`, `TOP` и `RETR` отвечают типизированным `-ERR [UTF8]`,
  если письмо содержит корректные UTF-8 символы вне ASCII. `STLS` после UTF8
  отклоняется согласно разрешённому RFC 6856 поведению.
- PASS: Windows Rust 1.97.1, 281 тест и strict Clippy; чистый Linux Docker
  Rust 1.97, 321 тест и strict Clippy. Независимый socket клиент проверил
  SMTP 8BITMIME-доставку UTF-8 письма, `-ERR [UTF8]` на LIST/TOP/RETR до
  переключения, сохранение точных байтов после UTF8 command, capability
  до/после TLS и порядок STLS. На свежем `./data/g16-pop3-utf8-cache` прошли
  прежние POP3 SASL/RESP-CODES/line-limit regressions и UTF8 content acceptance
  с окончательным кэшем maildrop. Все временные
  контейнеры удалены, `litterkeep-g12-phone` сохранён.
- Это частичный RFC 6856 профиль: conversion из legacy charset и UTF-8
  credentials не реализованы; соответствие MIME binary CTE не проверялось.
  Детектор блокирует корректные
  non-ASCII UTF-8 последовательности, не классифицируя произвольные невалидные
  octets как UTF-8. G16 остаётся RUNNING.

### 2026-09-25: G16 POP3 LANG checkpoint

- Добавлена RFC 6856 capability `LANG`: сервер перечисляет `en English`,
  принимает регистронезависимый диапазон `en` и серверный выбор `*`, а
  синтаксически корректные неподдерживаемые диапазоны отклоняет без смены языка.
  Проверка command parser использует типизированный результат запроса.
- PASS: Windows Rust 1.97.1: 282 теста, strict Clippy, `cargo fmt --check`,
  Python syntax check и `git diff --check`. Linux Docker Rust 1.97: strict
  Clippy и 322 теста. Независимый socket acceptance на Linux runtime проверил
  CAPA и LANG listing/selection в AUTHORIZATION, CAPA и `LANG EN` после входа,
  выбор `*`, отказ `de`, UTF8/STLS семантику и байты UTF-8 письма. Отдельный
  чистый `./data/g16-pop3-lang-regression` прошёл прежние SASL, line-limit,
  длинный RETR и RESP-CODES regressions. Использован UTF8 stage
  `./data/g16-pop3-lang`; временные контейнеры удалены, постоянный
  `litterkeep-g12-phone` сохранён.
- Доступна только английская локаль, поэтому успешный выбор не меняет тексты;
  многоязычная локализация, conversion из legacy charset, UTF-8 credentials и
  соответствие MIME binary CTE не реализованы/не проверены. G16 остаётся RUNNING.

### 2026-09-25: G16 POP3 RFC 1939 LIST/UIDL checkpoint

- `LIST n` и `UIDL n` теперь сериализуются как одиночные `+OK` строки; формы
  без аргумента остаются многострочными. Maildrop кэширует размер, рассчитанный
  по передаваемым CRLF строкам, не считая дополнительный dot-stuffing октет.
- PASS: Windows Rust 1.97.1: 284 теста и strict Clippy. Linux Docker Rust 1.97:
  strict Clippy и 324 теста. Независимый Linux socket тест проверил одиночные
  ответы LIST/UIDL, многострочные формы, 700-октетную строку RETR, совпадение
  LIST octet count с unstuffed RETR и предыдущие SASL/RESP-CODES сценарии.
  Unit-тест проверил LF-only хранимое сообщение с dot-leading строкой и
  CRLF-нормализацией. Отдельно повторён UTF8/LANG acceptance. Данные изолированы
  в `./data/g16-pop3-list-uidl` и `./data/g16-pop3-list-uidl-utf8`; тестовые
  контейнеры удалены, `litterkeep-g12-phone` оставлен.
- Остальные требования RFC 1939 и полного POP3 профиля не покрыты; G16 остаётся
  RUNNING.

### 2026-09-25: G16 POP3 SASL empty initial response checkpoint

- RFC 5034 задаёт единственный `=` как wire representation пустого initial
  response. POP3 command parser теперь переводит его в отдельный enum вариант,
  не передавая маркер Base64 decoder-у. Для поддерживаемого PLAIN нулевой payload
  закономерно отклоняется как некорректные credentials, при этом AUTH состояние
  восстанавливается и следующая AUTH попытка остаётся возможной.
- PASS: Windows Rust 1.97.1: 285 тестов, strict Clippy, fmt и Python syntax.
  Linux Docker Rust 1.97: strict Clippy и 325 тестов. Независимый TLS socket
  acceptance проверил `AUTH PLAIN =`, отказ, повтор с неверным и затем верным
  payload; прошли существующие CAPA, AUTH PLAIN, response limits и POP3 delivery
  regressions. Stage `./data/g16-pop3-sasl-empty`; временный контейнер удалён,
  `litterkeep-g12-phone` сохранён.
- Другие SASL-механизмы и полный RFC 5034 профиль не реализованы; G16 остаётся
  RUNNING.

### 2026-09-25: POP3 RFC 1939 USER/PASS sequencing checkpoint

- AUTHORIZATION FSM различает состояние после успешного `USER`: повторный
  `USER` отклоняется и сбрасывает прежний выбор; неудачный пароль также очищает
  имя и требует новый `USER` перед следующей попыткой `PASS`. Пароль без `USER` отвечает
  `-ERR USER required`. STLS и отказ `IN-USE` также очищают незавершённый выбор.
- PASS: Windows Rust 1.97.1: 270 тестов, strict Clippy, fmt, diff и Python
  syntax checks. Чистый Linux Docker Rust 1.97: strict Clippy и 310 тестов.
  Независимый STLS socket acceptance подтвердил повторный USER rejection,
  failed PASS, запрет PASS retry без USER и затем `[IN-USE]` после нового USER.
- Сценарий использовал `tests/blackbox/pop3_reply_lines.py` и изолированный
  `./data/g15-pop3-auth-state`; SMTP delivery, CAPA response limits и длинная
  RETR строка остались зелёными. Runtime-контейнер удалён;
  `litterkeep-g12-phone` сохранён.
- Это проверка USER/PASS переходов, а не полной RFC 1939 auth grammar или POP3
  совместимости. Другие протоколы и G15 остаются в работе.

### 2026-09-25: POP3 RFC 2449 RESP-CODES/IN-USE checkpoint

- Объявленная `RESP-CODES` capability теперь подкреплена типизированным
  `ResponseCode::InUse`: после успешной проверки пароля конфликт занятого
  maildrop возвращает `-ERR [IN-USE] ...` через общий ограниченный wire encoder.
- PASS: Windows Rust 1.97.1: 269 тестов, strict Clippy, fmt, diff и Python
  syntax checks. Чистый Linux Docker Rust 1.97: strict Clippy и 309 тестов.
  Независимый STLS acceptance проверил RESP-CODES до и после AUTH, успешную
  первую maildrop lease и `[IN-USE]` при одновременном PASS второго клиента.
- Сквозной тест также подтвердил POP3 line limits и точную 700-октетную RETR
  строку после SMTP-доставки. Использованы `tests/blackbox/pop3_reply_lines.py`
  и `./data/g15-pop3-resp-codes`; runtime контейнер удалён, постоянный
  `litterkeep-g12-phone` сохранён.
- Проверены только RESP-CODES/IN-USE и указанные wire-сценарии. Прочие коды,
  расширения и POP3 состояния не объявляются полностью совместимыми; G15 RUNNING.

### 2026-09-25: POP3 RFC 1939/2449 response-line bound checkpoint

- POP3 status-строки сериализуются с пределом 512 октетов вместе с CRLF;
  CAPA/LIST/UIDL multiline frames проверяют каждую строку и dot terminator.
  RETR/TOP типизированы отдельно: их status ограничен, но RFC822 message lines
  не обрезаются протокольным лимитом.
- PASS: Windows Rust 1.97.1: 268 тестов, strict Clippy, fmt, diff и Python
  syntax checks. Чистый Linux Docker Rust 1.97: strict Clippy и 308 тестов.
  Независимый STLS клиент получил корректные ограниченные greeting/CAPA/LIST/
  UIDL ответы, доставил Alice->Bob сообщение и прочёл в RETR точную 700-октетную
  строку тела.
- Тест: `tests/blackbox/pop3_reply_lines.py`; отдельные stage data/TLS:
  `./data/g15-pop3-reply-lines`. Временный контейнер удалён;
  `litterkeep-g12-phone` оставлен.
- Проверены только перечисленные response-line и long-message сценарии.
  Остальные состояния POP3, extension semantics и совместимость клиентов не
  сертифицированы; G15 остаётся RUNNING.

### 2026-09-25: POP3 RFC 2449 command-line bound checkpoint

- POP3 parser принимает только завершённые CRLF команды из printable ASCII,
  разделённые одиночным SP. Предел CAPA-enabled RFC 2449 равен 255 октетам
  целиком с CRLF; более длинная строка получает `-ERR`, уже потреблённая строка
  не ломает синхронизацию следующей команды.
- PASS: Windows Rust 1.97.1: 263 теста, strict Clippy, fmt и diff checks.
  Linux Docker Rust 1.97: release image, strict Clippy и 303 теста. Независимый
  STLS клиент подтвердил 255 accepted, 256 rejected, затем успешные USER/PASS,
  STAT и QUIT в той же сессии.
- Тест: `tests/blackbox/pop3_command_length.py`; stage data/TLS:
  `./data/g15-pop3-command-length`. Временный контейнер удалён;
  `litterkeep-g12-phone` оставлен.
- Это только POP3 command framing/grammar checkpoint. Остальные состояния,
  ответы, extension semantics и взаимодействие с клиентами продолжают аудит.

### 2026-09-25: G15 RFC 5321 Postmaster acceptance checkpoint

- RCPT принимает bare `<Postmaster>` без домена и локальный
  `postmaster@domain` без учёта регистра local-part; сравнение domain следует
  DNS case-insensitive правилам. Оба варианта направляются в отдельный
  системный mailbox `postmaster`, не создавая парольную account-запись.
- PASS: Windows Rust 1.97.1: 259 тестов, strict Clippy, fmt и diff checks.
  Чистая Linux Docker Rust 1.97 сборка прошла strict Clippy и 299 тестов.
  Независимый STARTTLS SMTP black-box принял bare и qualified Postmaster,
  отклонил необслуживаемый домен 550, отправил DATA и подтвердил непустой
  долговечный `mailboxes/postmaster.journal`.
- Тест: `tests/blackbox/smtp_postmaster.py`; отдельные данные:
  `./data/g15-smtp-postmaster`. Временный контейнер удалён;
  `litterkeep-g12-phone` оставлен.
- Системный mailbox сохранён, но текущая account-аутентификация не предоставляет
  операторский доступ к нему. Quoted mailbox, address-literals, source routes и
  SMTPUTF8 остаются непокрытыми; G15 остаётся RUNNING.

### 2026-09-25: G15 RFC 5321 dot-atom mailbox checkpoint

- SMTP parser проверяет обычный ASCII dot-atom local-part и DNS domain labels
  в обеих командах MAIL FROM/RCPT TO: запрещены пустые/краевые/повторные точки,
  пустые или более 63 октетов labels, дефис по краям и не-ASCII домен.
- PASS: Windows Rust 1.97.1: 256 тестов, strict Clippy, fmt и diff checks.
  Linux Docker Rust 1.97: release image, strict Clippy и 296 тестов.
  Независимый STARTTLS SMTP black-box получил 501 для malformed mailbox в MAIL
  и RCPT, 250 для корректных путей; recipient-limit black-box и доставка Bob
  через IMAP также прошли.
- Проверки: `tests/blackbox/smtp_mailbox_syntax.py` и прежний
  `tests/blackbox/smtp_recipient_limit.py`; данные `./data/g15-smtp-mailbox-syntax`.
  Временный контейнер удалён, `litterkeep-g12-phone` оставлен.
- На момент G15 quoted local-parts, domain literals, source routes и SMTPUTF8
  не принимались; следующий G17 checkpoint закрыл только quoted local-parts.
  Остальные ограничения сохраняются, поэтому RFC 5321 профиль не закрыт.

### 2026-09-25: G15 RFC 5321 recipient buffer limit checkpoint

- SMTP проверяет вместимость envelope до асинхронной проверки локальной политики.
  Первые 100 RCPT принимаются, следующий получает `452 4.5.3`; уже принятые
  адресаты и возможность завершить DATA сохраняются.
- PASS: Windows Rust 1.97.1: 251 тест, strict Clippy, fmt и diff checks. Linux
  Docker Rust 1.97: release-сборка, strict Clippy и 291 тест. Независимый
  STARTTLS SMTP/IMAP black-box принял 100 RCPT, получил 452 на 101-й, отправил
  DATA и нашёл сообщение у Bob через IMAP.
- Black-box: `tests/blackbox/smtp_recipient_limit.py`; stage data/TLS:
  `./data/g15-smtp-recipient-limit`. Временный контейнер удалён;
  `litterkeep-g12-phone` оставлен.
- G15 остаётся RUNNING: лимит буфера RCPT не является полной реализацией
  RFC 5321 и современных ESMTP-расширений.

### 2026-09-25: G15 RFC 5321 local-part octet checkpoint

- Для обычного SMTP mailbox адреса парсер ограничивает local-part 64 октетами;
  единая проверка действует для reverse-path MAIL FROM и forward-path RCPT TO.
  Ограничение учитывает UTF-8 byte length, а не число Unicode scalar values.
- PASS: Windows Rust 1.97.1: 251 тест, strict Clippy, fmt и diff checks.
  Linux Docker Rust 1.97: release image, strict Clippy и 291 тест.
  STARTTLS black-box подтвердил 64-октетный mailbox на parser/policy границе
  и `501` при 65 октетах для MAIL/RCPT; также прошли path, command, SIZE,
  8BITMIME и SMTP-to-IMAP regression проверки.
- Функциональный тест `tests/blackbox/smtp_local_part_length.py` проходит
  py_compile и runtime. Данные этапа `./data/g15-smtp-local-part`; временный
  контейнер удалён, `litterkeep-g12-phone` оставлен.
- G15 остаётся RUNNING: не реализованы полная RFC mailbox/address грамматика,
  Postmaster routing, SMTPUTF8 и прочие обязательные проверки профиля.

### 2026-09-25: G15 RFC 5321 reverse/forward path limit checkpoint

- SMTP parser измеряет reverse-path и forward-path в октетах вместе с `< >`.
  Пути длиной до 256 принимаются грамматикой, 257 отклоняются как syntax error;
  одинаковое правило применяется к MAIL FROM и RCPT TO.
- PASS: Windows Rust 1.97.1: 250 тестов, strict Clippy, fmt и diff checks.
  Linux Docker Rust 1.97: release-сборка, strict Clippy и 290 тестов.
  Независимый SMTP runtime проверил границы обоих путей, затем повторно прошли
  command-line 512/513, SIZE/8BITMIME и фактическая SMTP-to-IMAP доставка.
- Black-box `tests/blackbox/smtp_path_length.py` проходит py_compile и runtime.
  Stage data/TLS находятся в `./data/g15-smtp-path-length`; временный контейнер
  удалён, `litterkeep-g12-phone` оставлен.
- G15 остаётся RUNNING: ограничения адресных компонентов и полный RFC 5321
  профиль требуют отдельных проверок.

### 2026-09-25: G15 RFC 5321 command-line length checkpoint

- SMTP command reader проверяет полную строку вместе с CRLF до разбора команды.
  Строка длиннее 512 октетов получает 500; уже отделённая CRLF строка полностью
  потреблена, последующие команды остаются синхронизированы. DATA продолжает
  использовать отдельный лимит RFC 5321 для text lines.
- PASS: Windows Rust 1.97.1: `cargo test --all-targets` (249 тестов), strict
  Clippy, `cargo fmt --check`, `git diff --check`. Linux Docker Rust 1.97:
  release-сборка, strict Clippy, 289 тестов. Независимый runtime клиент получил
  250 на строку длиной 512, 500 на строку длиной 513 и 250 на следующий NOOP.
  Существующий SMTP SIZE/8BITMIME плюс доставка SMTP-to-IMAP повторно прошли.
- Black-box файлы разделены по функциям: `tests/blackbox/smtp_command_line.py`
  и `tests/blackbox/smtp_size_declaration.py`; оба проходят py_compile.
  Данные и тестовый TLS key этапа в `./data/g15-smtp-command-line`. Временный
  runtime контейнер удалён, `litterkeep-g12-phone` оставлен.
- G15 остаётся RUNNING: базовый command line bound не закрывает RFC 5321 целиком.

### 2026-09-25: G15 RFC 5321 repeated MAIL transaction checkpoint

- Открытая SMTP transaction теперь отклоняет повторный MAIL ответом 503; FSM
  сохраняет исходного sender и список RCPT. Отдельно проверены доменный FSM-тест
  и live delivery, после отказа отправив DATA прежнему получателю.
- PASS: Windows Rust 1.97.1: 249 тестов, строгий Clippy, fmt и diff checks.
  Linux Docker Rust 1.97: release image, strict Clippy и 289 тестов.
  Независимый Python black-box по TLS SMTP отправил повторный MAIL, проверил
  доставку исходного конверта и нашёл уникальное сообщение Bob через IMAP.
  Тем же прогоном проверен существующий SIZE/8BITMIME набор.
- Данные `./data/g15-smtp-mail-repeat`, включая stage-local тестовый TLS key.
  Временные контейнеры удалены; `litterkeep-g12-phone` оставлен.
- G15 остаётся RUNNING: этот transaction-order checkpoint не закрывает весь
  RFC 5321 и современные ESMTP расширения.

### 2026-09-25: G15 RFC 5321 greeting and transaction reset checkpoint

- В SMTP session введены `NotEstablished`, `Basic` и `Extended` greeting mode.
  MAIL/RCPT/DATA до HELO/EHLO получают 503. HELO разрешает базовый SMTP, но
  блокирует ESMTP параметры, AUTH и STARTTLS. Успешные HELO/EHLO сбрасывают
  незавершённый envelope и body mode; STARTTLS возвращает session к новому EHLO.
- PASS: Windows Rust 1.97.1: 248 тестов и строгий Clippy. Linux Docker Rust
  1.97: release-сборка, строгий Clippy, 288 тестов и независимый STARTTLS
  black-box. Клиент проверил MAIL до greeting, HELO extension gate, сброс
  envelope повторным HELO/EHLO и полный прежний SMTP SIZE/8BITMIME набор.
- Данные `./data/g15-smtp-rfc-greeting`; временный контейнер удалён,
  `litterkeep-g12-phone` оставлен. Коммит `9f64945`.
- G15 остаётся RUNNING: это начальный RFC 5321 transaction state, не полная
  SMTP-командная и ESMTP-совместимость.

### 2026-09-25: G15 RFC 5321 VRFY, EXPN, HELP and NOOP checkpoint

- SMTP parser распознаёт VRFY/EXPN/HELP и принимает необязательную строку NOOP.
  VRFY всегда возвращает privacy-safe 252 без раскрытия mailbox; EXPN возвращает
  502, поскольку mailing-list expansion не реализован. HELP предоставляет
  многострочный список команд. Эти команды не мутируют активный envelope.
- PASS: Windows Rust 1.97.1: 248 тестов и строгий Clippy. Linux Docker Rust
  1.97: release-сборка, строгий Clippy, 288 тестов и независимый STARTTLS
  black-box: VRFY=252, EXPN=502, HELP multiline, NOOP с параметром, сохранение
  активного envelope при VRFY/RCPT. Данные `./data/g15-smtp-rfc-commands`;
  временный контейнер удалён, `litterkeep-g12-phone` оставлен.
- G15 остаётся RUNNING: это совместимость команд RFC 5321, а не полный профиль.

### 2026-09-25: G15 RFC 6152 8BITMIME checkpoint

- Добавлена typed грамматика `BODY=7BIT/8BITMIME`; сервер рекламирует 8BITMIME
  только с поддержкой полного high-bit octet пути. DATA проверяет SMTP line
  limit и ASCII в 7BIT режиме; избыточное тело отбрасывается до terminator.
- Независимая проверка отправляет MIME text с UTF-8 octets через STARTTLS,
  читает BODY.PEEK[TEXT] через IMAP и сравнивает исходные bytes. Та же проверка
  убеждается, что high-bit DATA без BODY=8BITMIME отклоняется после dot и
  соединение остаётся синхронизировано.
- PASS: Windows Rust 1.97.1: 248 тестов, строгий Clippy. Linux Docker Rust
  1.97: release-сборка, строгий Clippy, 288 тестов и независимый SMTP/IMAP
  STARTTLS black-box. Подтверждены UTF-8 payload octets, 7BIT rejection,
  oversized DATA drain и последующий NOOP. Все изменённые исходники короче
  300 строк. Данные: `./data/g15-smtp-8bitmime`; временный контейнер удалён,
  `litterkeep-g12-phone` сохранён.
- Результат покрывает профиль передачи high-bit MIME text и проверенный
  round-trip, но не является исчерпывающей сертификацией RFC 6152 для всех
  MIME валидаторов и SMTP peer комбинаций. SMTPUTF8 ещё не рекламируется.

---

[GOAL.md](../../GOAL.md) · [Навигация по документации](../README.md)
