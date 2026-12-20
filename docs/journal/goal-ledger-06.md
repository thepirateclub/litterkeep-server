# Goal ledger, часть 6 из 27

Фрагмент хронологического журнала [GOAL.md](../../GOAL.md): записи 127-155
в исходном порядке файла. Записи отражают состояние на дату записи.

### 2026-09-28: G18 RFC 5322 angle-addr suffix validation, scoped PASS T284

- `parse_mailbox` previously extracted the substring inside `<...>` and silently
  discarded all text after `>`. It now accepts only trailing CFWS/comments and
  rejects arbitrary text or a second angle address. Unit regression covers both
  valid trailing comment and malformed suffixes.
- Windows Rust 1.97.1 format check, strict Clippy, and all-target tests passed
  (810 library + 1 CLI, 3 ignored). Fresh Linux Rust 1.97 Docker test stage
  passed strict Clippy, 919 library + 1 CLI tests (3 ignored), and doc-tests.
  The created test image was removed and absence verified.
- Evidence is parser/unit-only for this suffix boundary; no independent IMAP
  wire client or Litterkeep app scenario was run. Broader RFC 5322 forms remain
  incomplete, and G18 stays ACTIVE.

### 2026-09-28: G18 Preserve RFC 2231 language on Content-Disposition, scoped PASS T283

- The shared RFC 2231 parameter parser retained decoded values and BCP 47
  language hints, but `Disposition::parse` copied only the decoded parameter
  map. A language-qualified attachment filename therefore lost its language
  metadata between header parsing and the MIME entity model.
- `Disposition` now owns a typed `parameter_languages` map alongside decoded
  parameters. Regression tests cover direct parsing and full MIME-tree
  construction. The IMAP BODYSTRUCTURE encoder deliberately keeps its existing
  RFC wire shape; the language hint remains parser metadata, not an extra
  unstandardized BODYSTRUCTURE field.
- Windows Rust 1.97.1 format check, strict Clippy and all-target tests passed
  (809 library + 1 CLI, 3 ignored). A fresh Linux Rust 1.97 Docker test stage
  passed strict Clippy and 918 library + 1 CLI tests, 3 ignored, plus doc-tests.
  The created test image was removed and absence verified. This closes the
  disposition metadata loss only; registry validation and wider MIME profiles
  remain incomplete, and G18 stays ACTIVE.

### 2026-09-28: G18 RFC 2231 language-tagged filename continuation, scoped PASS T282

- RFC 2231 extended-parameter parser tests already covered segmented filename
  decoding and BCP 47 language metadata, while prior SMTP-to-IMAP acceptance
  covered other filename encodings. The language-tagged continuation had no
  end-to-end SMTP delivery and IMAP BODYSTRUCTURE evidence.
- A new independent STARTTLS peer delivered a MIME attachment from Alice to Bob
  with `filename*0*` carrying `UTF-8'en-US'` and `filename*1*` carrying the
  remaining percent-encoded name. IMAP SEARCH found the unique message;
  BODYSTRUCTURE returned the joined Unicode filename while RFC822.HEADER kept
  both original extended parameter segments and the language tag byte-exact.
- Python compilation and the Linux wire acceptance passed. The Linux Rust
  1.97 release runtime image reused the existing Rust base and cached source
  build; Rust sources were unchanged, so no new Linux Rust suite result is
  claimed. Windows Rust 1.97.1 `cargo fmt --check`, strict Clippy and all-target
  tests passed (807 library + 1 CLI, 3 ignored). TLS was negotiated with peer
  certificate verification disabled.
  Fixture `./data/acceptance-rfc2231-filename-20260928` is retained. The
  created container and runtime image were removed and absence verified. This
  is an independent peer check, not Litterkeep-app interoperability or full
  RFC 2231 charset/language registry coverage; G18 remains ACTIVE.

### 2026-09-28: G18 RFC 2047 UTF-16/UTF-32 IMAP SEARCH wire acceptance, scoped PASS T281

- MIME decoder unit coverage already included UTF-16/UTF-32 encoded-words, but
  the SMTP -> persistent message -> IMAP SEARCH path had no independent wire
  evidence for these encodings.
- A new independent STARTTLS peer sent six unique Subject fixtures through
  SMTP: generic, BE and LE variants for UTF-16 and UTF-32. Bob then searched
  each decoded Unicode value using RFC 9051 UTF-8 synchronizing literals.
  Acceptance requires exactly one matching message for every charset. The
  generic UTF-32 vector includes its registered big-endian BOM.
- Python compilation and the Linux wire acceptance passed. The Linux Rust
  1.97 release runtime image used the existing Docker Rust image and cached
  source build. TLS was negotiated, but the independent client deliberately
  disabled certificate validation; this does not verify client trust setup.
  Fixture ./data/acceptance-rfc2047-utf16-utf32-20260928 is retained.
  The created server container and runtime image are removed and absence
  verified. This is not Litterkeep-app interoperability or complete charset
  coverage; G18 remains ACTIVE.

### 2026-09-28: G18 RFC 3516 BINARY Seen/FLAGS response, scoped PASS T280

- RFC 3516 §4.2 distinguishes BINARY from BINARY.PEEK: the former implicitly
  sets Seen, while PEEK does not. The T279 completion path already shares
  durable Seen and updated-FLAGS behavior with BINARY. This checkpoint adds
  independent wire evidence for that path rather than changing Rust logic.
- Linux STARTTLS acceptance used a fresh mailbox and Base64 MIME leaf. It
  verified BINARY.PEEK omits FLAGS, BINARY returns decoded octets `01 02 62`
  and FLAGS containing `\Seen`, and repeated BINARY without a new transition
  omits the implicit FLAGS item. Python `py_compile` passed. Rust sources are
  unchanged from the T279 Linux gate: strict Clippy and 916 library + 1 CLI
  tests passed, 3 ignored. Runtime image reused cached release compilation.
- Fixture `./data/acceptance-imap-fetch-seen-flags-20260928` is retained.
  The created container and image are removed and absence verified. Acceptance
  used an independent peer, not Litterkeep app; G18 remains ACTIVE.

### 2026-09-28: G18 RFC 9051 FETCH FLAGS after Seen transition, scoped PASS T279

- RFC 9051 §6.4.5 says a FETCH response SHOULD include FLAGS if reading the
  body changes message flags. The server durably transitioned `\Seen` but
  omitted the updated FLAGS unless the client had asked for them. Completion
  now includes the updated item only for messages changed to Seen and avoids
  duplicates when FLAGS was explicitly requested.
- Two Rust unit tests verify implicit insertion and duplicate suppression.
  Independent Linux STARTTLS acceptance confirms BODY.PEEK does not receive
  implicit FLAGS, the first BODY returns FLAGS with `\Seen`, and repeated BODY
  without a new transition omits them. Fresh Linux Rust 1.97.1 Docker strict
  Clippy and tests passed (916 library + 1 CLI, 3 ignored). Windows fmt,
  strict Clippy and all-target tests passed (807 library + 1 CLI, 3 ignored).
- Fixture `./data/acceptance-imap-fetch-seen-flags-20260928` is retained.
  Created runtime container and test image are removed and absence verified.
  Acceptance used an independent peer, not Litterkeep app; G18 remains ACTIVE.

### 2026-09-28: G18 RFC 9051 UID STORE implicit UID item, scoped PASS T278

- RFC 9051 requires UID in FETCH updates caused by UID STORE. The existing
  completion path already included UID, but previous black-box coverage only
  checked the persisted flags with a later FETCH. A new independent Linux
  STARTTLS scenario APPENDs two messages, removes the first by UID, then
  applies UID STORE to the second. It verifies the immediate response carries
  UID 2 exactly once while the response number remains sequence number 1.
- Python `py_compile` and the wire acceptance passed. Rust 1.97.1 Windows
  `cargo fmt --check`, strict Clippy and all-target tests passed (807 library
  + 1 CLI, 3 ignored). The Linux runtime image reused cached release
  compilation because no Rust source changed. This is independent protocol
  peer evidence, not Litterkeep app interoperability or full IMAP4rev2 proof.
- Fixture `./data/acceptance-imap-uid-store-implicit-20260928` is retained.
  The created container and runtime image are removed and absence verified;
  G18 remains ACTIVE.

### 2026-09-28: G18 RFC 9051 UID FETCH implicit UID item, scoped PASS T277

- RFC 9051 §6.4.8 requires UID in every FETCH response caused by UID FETCH,
  regardless of the requested data items. The production serializer already
  complied; this checkpoint adds regression evidence rather than changing
  protocol behavior: UID FETCH inserts a missing UID, suppresses duplicates,
  and ordinary FETCH does not inject an unrequested UID.
- An independent Linux STARTTLS peer appended one message, compared ordinary
  FETCH with `UID FETCH (FLAGS RFC822.SIZE)`, and verified exactly one matching
  UID in the latter response. Rust 1.97.1 Windows fmt, strict Clippy and all
  targets passed (807 library + 1 CLI, 3 ignored). A fresh Linux Docker test
  build after the test-source change passed strict Clippy and 914 library + 1
  CLI tests, 3 ignored. Python `py_compile` and `git diff --check` passed.
- Fixture `./data/acceptance-imap-uid-fetch-implicit-20260928` is retained.
  Created runtime container and both test images were removed and absence
  verified. Acceptance used an independent protocol peer, not Litterkeep app;
  broader IMAP4rev2 remains PARTIAL and G18 remains ACTIVE.

### 2026-09-27: G18 RFC 9051 SELECT FLAGS existing keywords, scoped PASS T270

- The selected-mailbox `FLAGS` response now unions system flags with the
  persistent keyword atoms present in the same Store snapshot. Unit coverage
  verifies normalization and deduplication. An independent Linux STARTTLS peer
  APPENDs a unique keyword and confirms it after both SELECT and EXAMINE.
- Rust 1.97.1 Windows tests passed (807 library + 1 CLI, 3 ignored), together
  with format and strict Clippy. The Linux release wire scenario passed. This
  closes only existing keyword reporting for SELECT/EXAMINE, not full IMAP4rev2
  flag semantics. Temporary Docker image and container are removed.

### 2026-09-27: G18 RFC 9051 EXAMINE PERMANENTFLAGS, scoped PASS T269

- EXAMINE uses the shared selection response path but is read-only. It now
  returns `PERMANENTFLAGS ()` instead of advertising permanent system flags and
  keyword creation. SELECT remains read-write and retains its existing allowed
  flags. An independent Linux STARTTLS peer checks both branches, including
  `[READ-ONLY]`, LIST attributes and the existing reselect/failure behavior.
- Rust 1.97.1 Windows tests passed (807 library + 1 CLI, 3 ignored), along with
  fmt and strict Clippy. A Linux release runtime wire acceptance passed. This
  is a scoped EXAMINE permission response fix, not full IMAP4rev2 conformance.
  Its temporary container and image are removed.

### 2026-09-27: G18 RFC 9051 SELECT LIST special-use attribute, scoped PASS T268

- The mandatory SELECT/EXAMINE LIST response now serializes the folder's typed
  `SpecialUse` metadata, using the existing wire attribute mapping. It does not
  infer special use from localized or user-controlled names. Independent Linux
  STARTTLS acceptance verifies `\\Archive` on SELECT Archive, in addition to
  the required LIST name, ordinary SELECT, EXAMINE READ-ONLY and failed-select
  boundaries.
- Rust 1.97.1 Windows full tests passed (807 library + 1 CLI, 3 ignored), as did
  fmt and strict Clippy. The current Linux release runtime wire scenario passed.
  This is scoped attribute coverage; other base LIST attributes and full
  IMAP4rev2 remain unclaimed. The temporary image and container are removed.

### 2026-09-27: G18 RFC 9051 successful SELECT LIST response, scoped PASS T267

- RFC 9051 §6.3.2 requires successful SELECT/EXAMINE to include an untagged
  LIST response naming the selected mailbox. The completion now carries the
  canonical mailbox display name from the Store-owned catalog and emits that
  response before FLAGS/EXISTS. Catalog lookup avoids cloning the entire folder
  list. A Store test checks renamed Unicode names; independent Linux STARTTLS
  acceptance checks SELECT INBOX, SELECT for a unique user-created mailbox,
  and EXAMINE INBOX including its READ-ONLY result.
- Windows Rust 1.97.1 full tests passed (807 library + 1 CLI, 3 ignored), as did
  format, strict Clippy, and the Linux release runtime wire scenario. This is
  scoped RFC response coverage only, not full IMAP4rev2 or Litterkeep-app
  interoperability. The temporary stage image/container are removed after
  verification; fixture data remains under `./data`.

### 2026-09-27: G18 IMAP implicit mailbox close on SELECT, scoped PASS T266

- SELECT/EXAMINE now close any previous mailbox before starting the new Store
  selection. The session clears its selected projection and emits untagged
  `OK [CLOSED]` before new-mailbox responses. A failed selection therefore
  leaves authenticated state with no mailbox selected and does not expunge
  `\\Deleted` messages.
- Independent Linux STARTTLS acceptance verifies CLOSED ordering for repeated
  SELECT, CLOSED before a nonexistent-mailbox NO response, rejection of FETCH
  after that failure, and NOOP recovery. Windows Rust 1.97.1 fmt, strict
  Clippy and full tests passed (807 library, 1 CLI, 3 ignored). Linux Docker
  Rust 1.97.1 tests passed (906 library, 1 CLI, 3 ignored); fmt, strict Clippy
  and wire acceptance passed. Linux test artifacts used container-local
  `/tmp` after the shared Windows target produced an incremental-copy error.
  Stage runtime/gate containers were removed, the existing Rust image retained,
  and no image created. Fixture remains in
  `./data/acceptance-imap-select-reselection-20260927`.

### 2026-09-27: G18 IMAP ENABLE atom validation, scoped PASS T265

- ENABLE now validates each unquoted capability token as an IMAP atom before
  mapping it to the capability enum. Invalid atom-special characters produce
  a syntax error; valid but unknown capability atoms remain typed as
  `Unsupported` and are ignored as required. ENABLE and UTF8=ACCEPT coverage
  remain partial; this is not an IMAP4rev2 claim.
- Unit tests distinguish malformed atoms from valid unknown names.
  Independent Linux STARTTLS grammar acceptance verifies tagged BAD for
  `ENABLE X%`, an empty ENABLED response and tagged OK for `ENABLE X-UNKNOWN`,
  then completes the broader grammar scenario.
- Windows Rust 1.97.1 fmt, strict Clippy and full tests passed (807 library,
  1 CLI, 3 ignored). Linux Docker Rust 1.97.1 tests passed (906 library,
  1 CLI, 3 ignored); rustfmt, strict Clippy and the STARTTLS wire scenario
  passed. Stage containers were removed; the existing Rust image was retained
  and no image was created. Fixture remains under
  `./data/acceptance-imap-enable-atom-20260927`.

### 2026-09-27: G18 IMAP FETCH sequence-set framing, scoped PASS T264

- FETCH now consumes exactly the next token for its mandatory sequence-set;
  it no longer searches past list delimiters. This rejects the malformed wire
  form `FETCH (1 FLAGS` instead of accepting `1` after discarding the opening
  parenthesis. The change is limited to this FETCH grammar boundary and does not
  claim IMAP4rev2 conformance.
- The parser regression rejects the malformed form while existing FETCH/UID
  FETCH cases remain covered. Independent Linux STARTTLS grammar acceptance
  passed and verified NOOP recovery. Its two stale APPEND expectations were
  corrected to account for the legal literal continuation and the established
  `NO APPEND cancelled` result for an empty literal.
- Windows Rust 1.97.1 fmt, strict Clippy, and full tests passed (806 library,
  1 CLI, 3 ignored). Linux Docker Rust 1.97.1 tests passed (905 library,
  1 CLI, 3 ignored); strict Clippy and fmt passed after installing those
  toolchain components in a disposable container. The STARTTLS wire test and
  Python compile passed. Stage containers were removed; the existing Rust
  image was retained and no image was created. Fixture remains under
  `./data/acceptance-imap-fetch-grammar-20260927`.

### 2026-09-27: G18 ManageSieve SCRAM-SHA-1 dependency audit, GAP T263

- RFC 5804 §2.1 makes SCRAM-SHA-1 mandatory, and current capability lists omit
  it. Local evidence confirms production allowlist has only rustls/argon2;
  pinned rustls keeps ring hash/HMAC adapters crate-private, while account
  persistence stores only one-way Argon2id PHC verifiers. A compliant SCRAM
  exchange therefore needs a cryptographic API and per-account SCRAM verifier
  format not available in the approved implementation surface.
- No mechanism was falsely advertised and no custom cryptography or dependency
  exception was introduced. The open gap and evidence are recorded in
  `docs/dependencies.md` and `docs/sieve-coverage.md`; work continues on other
  RFC gaps under the existing constraints.

### 2026-09-27: G18 ManageSieve PLAIN SASL challenge exchange, scoped PASS T262

- `AUTHENTICATE "PLAIN"` without initial data now emits the SASL empty-string
  challenge and owns a one-response session phase. Quoted and bounded literal
  responses are parsed; `*` cancels and returns to unauthenticated command
  mode. Valid PLAIN data continues through the existing asynchronous account
  owner and TLS policy. This does not implement SCRAM-SHA-1.
- Unit tests cover no-initial-response parsing, challenge phase, response,
  cancellation/retry, malformed response strings and bounded literal
  conversion. Independent Linux STARTTLS acceptance authenticates Bob using a
  literal continuation, checks refreshed OWNER capabilities, cancels a second
  challenge, and then reauthenticates using PLAIN initial-response.
- Windows Rust 1.97.1 fmt, strict Clippy and all-target tests passed (805
  library + 1 CLI, 3 ignored). Linux Docker Rust 1.97.1 fmt, strict Clippy,
  904 library + 1 CLI passed, 3 ignored, release build and TLS wire scenario
  passed. Stage containers removed; pre-existing Rust image retained.

### 2026-09-27: G18 ManageSieve AUTHENTICATE PLAIN literal initial response, scoped PASS T261

- RFC 5804 AUTHENTICATE initial responses may use a string literal. The
  ManageSieve reactor now bounds and collects a PLAIN literal response, checks
  its UTF-8 form and final CRLF, and routes the typed command through the
  existing TLS policy and credential owner. This does not add SCRAM-SHA-1.
- Linux receiver unit coverage verifies exact initial-response bytes. The
  independent STARTTLS listener test submits a non-synchronizing PLAIN literal
  before TLS and verifies `NO "encryption required"`, demonstrating command
  parsing without attempting credential validation over cleartext.
- Windows Rust 1.97.1 fmt, strict Clippy and all-target tests passed (802
  library + 1 CLI, 3 ignored). Linux Docker Rust 1.97.1 fmt, strict Clippy,
  900 library + 1 CLI passed, 3 ignored, release build and independent STARTTLS
  wire scenario passed. Stage containers removed; pre-existing Rust image kept.

### 2026-09-27: G18 ManageSieve final-literal line framing, scoped PASS T260

- Final ManageSieve string literals now require the RFC 5804 command-line CRLF
  after exactly the declared octets; a following pipelined command remains
  buffered until that terminator arrives. PUTSCRIPT's literal name is excluded
  from final-argument handling because its body argument follows; RENAMESCRIPT
  validates the terminator after its second name, while HAVESPACE parses its
  numeric tail and line terminator in its dedicated receiver.
- Unit regressions cover split terminator arrival, pipeline preservation,
  final argument forms and literal-name/body combinations. Independent Linux
  STARTTLS socket acceptance passed against the release binary. This is a
  protocol-framing result only, not Litterkeep interoperability.
- Windows Rust 1.97.1 fmt, strict Clippy and all-target tests passed (802
  library + 1 CLI, 3 ignored). Linux Docker Rust 1.97.1 fmt, strict Clippy,
  899 library + 1 CLI passed, 3 ignored, release build and independent wire
  scenario passed. Stage containers removed; existing Rust image preserved.

### 2026-09-27: G18 ManageSieve HAVESPACE literal-name framing, scoped PASS T259

- HAVESPACE accepts the RFC 5804 string name as a bounded synchronizing or
  non-synchronizing literal, then requires one decimal script-size number.
  UTF-8 name validation, strict numeric syntax, tail bounds, and following
  pipeline preservation are enforced by the Linux reactor receiver.
- Linux tests cover split reads, numeric conversion, malformed/extra numeric
  arguments, and a pipelined command. Independent STARTTLS wire acceptance
  confirms literal-name parsing, the expected unauthenticated state refusal,
  and following NOOP. It does not prove successful authenticated quota logic.
- Windows Rust 1.97.1 fmt, strict Clippy and all-target tests passed (802
  library + 1 CLI, 3 ignored; reactor tests are excluded on Windows). Linux
  Docker Rust 1.97.1 fmt, strict Clippy, 898 library + 1 CLI passed, 3 ignored,
  release build and independent wire scenario passed. Temporary container
  removed; existing Rust image retained.

### 2026-09-27: G18 ManageSieve RENAMESCRIPT literal argument framing, scoped PASS T258

- RENAMESCRIPT now accepts either script name as a bounded synchronizing or
  non-synchronizing literal, independently of the other name's quoted/literal
  form. Per-argument size and UTF-8 validation are retained, and bytes after
  the final literal stay available to the next pipelined command.
- Linux receiver tests verify literal old + quoted new, two sync literals,
  quoted old + non-sync literal new, empty quoted old name, and pipeline
  preservation. Independent STARTTLS socket acceptance sends two non-sync
  literals followed by NOOP and verifies the command reaches the expected
  unauthenticated state refusal, then verifies NOOP is preserved. It does not
  prove a successful Store rename using literal names.
- Windows Rust 1.97.1 fmt, strict Clippy and all-target tests passed (802
  library + 1 CLI, 3 ignored; Linux reactor tests are excluded). Linux Docker
  Rust 1.97.1 fmt, strict Clippy, 895 library + 1 CLI passed, 3 ignored,
  release build and independent wire scenario passed. Rust image retained and
  disposable container removed after acceptance.

### 2026-09-27: G18 ManageSieve PUTSCRIPT literal-name framing, scoped PASS T257

- PUTSCRIPT now accepts its script name as a client literal. After consuming
  exactly the name octets, the same session-owned receiver parses the remaining
  source string as quoted or literal; literal source can independently use a
  synchronizing continuation or non-synchronizing marker. A pipelined command
  remains in the input buffer after the complete script source.
- Linux reactor tests verify name literal + quoted source, name literal +
  non-sync source, two sequential sync continuations, and exact source/name
  command conversion. Independent Linux wire acceptance checks a sync literal
  name with quoted body, non-sync name+body followed by NOOP, and confirms the
  parsed PUTSCRIPT is denied in the pre-auth FSM state. It does not prove a
  successful Store write for literal PUTSCRIPT. Windows Rust 1.97.1 fmt,
  strict Clippy and all-target tests passed (802 library + 1 CLI, 3 external
  fixtures ignored; reactor tests Linux-only). Linux Docker Rust 1.97.1 fmt,
  strict Clippy, 891 library + 1 CLI passed, 3 ignored, release build and wire
  scenario passed. Container removed, image retained. Literal RENAMESCRIPT
  names and remaining command string positions are still unsupported.

### 2026-09-27: G18 ManageSieve script-name literal arguments, scoped PASS T256

- The bounded RFC 5804 literal receiver now also handles final string values
  for GETSCRIPT, DELETESCRIPT and SETACTIVE. Literal bytes are converted to the
  typed command only after complete UTF-8 validation; an empty SETACTIVE literal
  maps to the protocol's disable-active-script value. Existing PUTSCRIPT and
  CHECKSCRIPT body handling is unchanged.
- Linux unit tests confirm typed command conversion. The independent
  `tests/blackbox/managesieve_noop_tag.py` checks synchronizing GETSCRIPT,
  non-synchronizing GETSCRIPT/DELETESCRIPT/SETACTIVE, zero-length deactivation,
  invalid UTF-8 handling, continuation bytes and the server's unauthenticated
  state rejection. Windows Rust 1.97.1 fmt, strict Clippy and all-target tests
  passed: 802 library + 1 CLI, 3 fixture-dependent ignored; reactor literal
  tests are Linux-only. Linux Docker Rust 1.97.1 fmt, strict Clippy, 889 library
  + 1 CLI passed, 3 Unicode fixtures ignored, release build passed. Container
  removed; Rust image preserved. Literal arguments in PUTSCRIPT/RENAMESCRIPT
  name positions and remaining string positions are still uncovered.

### 2026-09-27: G18 ManageSieve NOOP literal tag forms, scoped PASS T255

- RFC 5804 §1.2 and §4 allow command strings as quoted or literal values. The
  NOOP optional tag now accepts synchronizing and non-synchronizing client
  literals using the bounded session-owned ManageSieve receiver; script literal
  handling remains unchanged. The receiver consumes exactly the declared
  octets and leaves following pipelined commands untouched.
- Linux reactor regression verifies sync mode and pipeline boundary.
  `tests/blackbox/managesieve_noop_tag.py` verified continuation, non-sync
  payload, exact echoed TAG for both forms and invalid-UTF-8 rejection against
  the release listener.
  Windows Rust 1.97.1 fmt, strict Clippy and all-target tests passed (802 library
  + 1 CLI, 3 fixture-dependent ignored); the Linux-only receiver test is not
  compiled on Windows. Linux Docker Rust 1.97.1 fmt, strict Clippy, 888 library
  + 1 CLI passed, 3 external Unicode fixtures ignored, release build passed.
  Container removed; existing Rust image retained. Literal forms for the other
  ManageSieve string arguments remain unverified.

### 2026-09-27: G18 ManageSieve malformed quoted-string rejection, scoped PASS T254

- The RFC 5804 token reader previously returned a truncated token list after
  an unterminated quoted string or invalid escape, allowing a command prefix
  to be parsed as valid. Tokenization now returns an explicit error and the
  command is rejected as syntax-invalid; focused parser regression covers
  both failure forms.
- Independent `tests/blackbox/managesieve_noop_tag.py` verified exact syntax
  errors over the Linux release listener while preserving valid NOOP/TAG
  responses. Windows Rust 1.97.1 fmt, strict Clippy and all-target tests passed:
  802 library + 1 CLI, 3 external Unicode fixture tests ignored. Linux Docker
  Rust 1.97.1 fmt, strict Clippy, 887 library + 1 CLI passed, 3 ignored, and
  release build passed. Container removed and existing Rust image retained.
  SCRAM-SHA-1 remains an explicit gap because the project production dependency
  allowlist excludes required SHA-1/HMAC primitives.

### 2026-09-27: G18 ManageSieve RENAMESCRIPT response and active rename, scoped PASS T253

- RFC 5804 §2.11 recommends `ALREADYEXISTS` for a target-name collision and
  allows renaming an active script while it remains active. Typed Store errors
  now map only actual name collisions to `NO (ALREADYEXISTS)`; rename preserves
  the active script identity and source version.
- Store regression verifies collision atomicity, active rename and persistence
  after reopen. Independent Linux TLS acceptance
  `tests/blackbox/managesieve_rename.py` confirms exact response bytes, both
  scripts survive collision, and active designation plus source bytes survive
  rename. Windows Rust 1.97.1 fmt, strict Clippy, 801 library + 1 CLI tests
  passed, 3 fixture-dependent ignored. Linux Docker Rust 1.97.1 strict Clippy,
  886 library + 1 CLI passed, 3 ignored, release build and fmt passed; TLS
  black-box passed. No Litterkeep client interoperability claim. Temporary
  container removed; preexisting Rust image retained.

### 2026-09-27: G18 ManageSieve active-delete response code, scoped PASS T252

- RFC 5804 §2.10 requires rejecting DELETESCRIPT on the active script and
  recommends response code `ACTIVE`. Store errors now carry a typed
  active-script marker and return `NO (ACTIVE)` without changing the catalogue.
- The independent Linux TLS ManageSieve acceptance tries deletion while active,
  verifies exact `NO (ACTIVE)` and the unchanged ACTIVE listing, then disables
  and deletes the script. Windows Rust 1.97.1 strict Clippy and 800 library +
  1 CLI pass, 3 fixture-dependent ignored. Linux Docker Rust 1.97.1 strict
  Clippy, 885 library + 1 CLI pass, 3 ignored, release build and fmt pass.
  Litterkeep client interoperability is not claimed. Container removed; the
  existing Rust image is retained.

### 2026-09-27: G18 SETACTIVE missing-script code and active disable, scoped PASS T251

- RFC 5804 §2.8 recommends `NONEXISTENT` for an unknown active script and
  requires empty-name deactivation to succeed, including when none is active.
  Store missing-script I/O retains a typed source marker and the ManageSieve
  completion maps it to `NO (NONEXISTENT)` while preserving `NotFound`.
- Independent `tests/blackbox/managesieve_setactive.py` over Linux TLS verifies
  no-active empty SETACTIVE, missing-name rejection, successful activation,
  ACTIVE projection, empty-name deactivation, idempotent repeat and deletion.
  Windows Rust 1.97.1 strict Clippy and 799 library + 1 CLI pass, 3
  fixture-dependent ignored. Linux Docker Rust 1.97.1 strict Clippy, 884
  library + 1 CLI pass, 3 ignored, release build and fmt pass. No Litterkeep
  client interoperability claim; disposable container removed, existing Rust
  image retained.

### 2026-09-27: G18 ManageSieve quota response code, scoped PASS T250

- RFC 5804 §1.5 requires an imposed quota rejection to carry response code
  `QUOTA`. Store size, script-count and account-catalog quota errors now carry
  a typed source marker; mutation formatting maps only that marker to
  `NO (QUOTA)`, leaving filesystem `StorageFull` failures distinct.
- Store test reaches the seventeenth script boundary; Linux reactor formatter
  tests cover success, quota and ordinary I/O failure. Windows Rust 1.97.1:
  798 library + 1 CLI passed, 3 fixture-dependent ignored; formatting passed.
  Linux Docker Rust 1.97.1: strict Clippy, 883 library + 1 CLI passed,
  3 ignored, release build passed. Independent Linux TLS black-box uploads 16
  scripts, gets exact `NO (QUOTA) "quota exceeded"` on the 17th, and verifies
  the catalog remains unchanged. Container removed; preexisting Rust image
  retained. Litterkeep client interoperability remains unverified.

---

[GOAL.md](../../GOAL.md) · [Навигация по документации](../README.md)
