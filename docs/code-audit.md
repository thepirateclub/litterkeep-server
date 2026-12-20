# Code audit and workspace plan

> **About this document.** Audit of the source tree against the project rules: DDD, KISS and DRY, separate tests, a cargo workspace, strategy instead of inheritance, the ban on `unwrap` and `unsafe`, and checking existing solutions before writing a component. It records the measured state, the plan to split the code into components and the decisions that still need an answer.
>
> Documentation navigation - [docs/README.md](README.md), project status - [STATUS.md](../STATUS.md).

## Contents

- [Scope and counting method](#scope-and-counting-method)
- [Source size by area](#source-size-by-area)
- [Audit against the rules](#audit-against-the-rules)
  - [DDD and module boundaries](#ddd-and-module-boundaries)
  - [DRY: confirmed duplication families](#dry-confirmed-duplication-families)
  - [KISS, file size and test placement](#kiss-file-size-and-test-placement)
  - [Strategy and inheritance](#strategy-and-inheritance)
  - [expect, unreachable and panic](#expect-unreachable-and-panic)
  - [The unsafe boundary](#the-unsafe-boundary)
  - [Existing solutions compared](#existing-solutions-compared)
- [Proposed workspace](#proposed-workspace)
- [Migration plan](#migration-plan)
- [Risks and constraints](#risks-and-constraints)
- [Open decisions](#open-decisions)
  - [Decision A: the poll(2) boundary](#decision-a-the-poll2-boundary)
  - [Decision B: replacing expect and unreachable](#decision-b-replacing-expect-and-unreachable)
  - [Decision C: store and Sieve delivery](#decision-c-store-and-sieve-delivery)
  - [Decision D: timing of the workspace split](#decision-d-timing-of-the-workspace-split)
- [What this audit does not verify](#what-this-audit-does-not-verify)

## Scope and counting method

The snapshot is the working tree at commit `920446b` (2026-12-20), `src/` only. The tree was clean; this audit changes no code.

Files under `src/` are classified by path and name:

- generated: the directory trees `src/sasl/saslprep_data/`, `src/imap/unicode_17_ranges/`, `src/imap/unicode_17_nfc/` and `src/smtp/idna17/ranges/`;
- test: `tests.rs`, `*_tests.rs` and the test-only `src/smtp/idna17/idna_test_v2.rs` (287 lines);
- production: every other hand-written `.rs` file. `src/sieve/parser_string_test.rs` is production code (the Sieve `string` test, not a test module) and is counted as production.

Line counts are file-level and include comments, blank lines and the 3,487 lines of inline `#[cfg(test)]` modules inside production files. The 278 separate test files are counted on their own. Construct counts (`.expect`, `unreachable!`, `panic!`, `#[allow]`) are taken from production text with the inline test modules cut off. The source counts in this document were produced by a Python scan over `src/**/*.rs` and spot-checked with direct searches. Line counts are lines, not statements; no coverage, complexity or benchmark measurement was made.

## Source size by area

| Area | Production files | Production lines | Test files | Test lines | Generated files | Generated lines |
|---|---:|---:|---:|---:|---:|---:|
| files directly under `src/` (module roots, CLI, outbound, DSN, queue, DKIM, abuse) | 98 | 16,036 | 39 | 5,159 | 0 | 0 |
| `reactor/` | 100 | 12,839 | 28 | 3,409 | 0 | 0 |
| `store/` | 68 | 8,401 | 30 | 4,654 | 0 | 0 |
| `mime/` | 70 | 8,353 | 63 | 4,672 | 0 | 0 |
| `sieve/` | 32 | 5,346 | 19 | 2,178 | 0 | 0 |
| `imap/` | 34 | 4,599 | 22 | 1,907 | 44 | 4,391 |
| `smtp/` | 38 | 4,465 | 27 | 1,903 | 5 | 1,274 |
| `sasl/` | 20 | 1,812 | 16 | 958 | 100 | 19,324 |
| `pop3/` | 12 | 1,687 | 13 | 1,194 | 0 | 0 |
| `storage_worker/` | 13 | 1,420 | 5 | 543 | 0 | 0 |
| `managesieve/` | 7 | 1,010 | 4 | 699 | 0 | 0 |
| `seed/` | 5 | 672 | 0 | 0 | 0 | 0 |
| `runtime/` | 8 | 575 | 1 | 106 | 0 | 0 |
| `control/` | 2 | 498 | 0 | 0 | 0 | 0 |
| `importer/` | 3 | 470 | 1 | 523 | 0 | 0 |
| `registry/` | 1 | 464 | 1 | 385 | 0 | 0 |
| `accounts/` | 3 | 373 | 0 | 0 | 0 | 0 |
| `imap_fetch/` | 2 | 362 | 2 | 323 | 0 | 0 |
| `hooks/` | 2 | 280 | 1 | 314 | 0 | 0 |
| `poppassd/` | 1 | 248 | 1 | 328 | 0 | 0 |
| `maintenance/` | 2 | 231 | 2 | 191 | 0 | 0 |
| `dns/` | 1 | 230 | 2 | 482 | 0 | 0 |
| `platform/` | 2 | 113 | 0 | 0 | 0 | 0 |
| `dkim/` | 0 | 0 | 1 | 184 | 0 | 0 |
| **Total** | **524** | **70,484** | **278** | **30,112** | **149** | **24,989** |

Rows follow the top-level groups under `src/`. Production code of DKIM (`src/dkim.rs`, 287 lines) is in the first row; the `dkim/` row holds its test module. Of the 24,989 generated lines, 19,324 are the SASLprep tables, 4,391 are the IMAP Unicode tables and 1,274 are the IDNA tables. Almost two thirds of production lines (45,629 of 70,484) sit in the files directly under `src/`, `reactor/`, `store/` and `mime/`.

## Audit against the rules

### DDD and module boundaries

The crate has 23 top-level directory modules plus 98 production files directly under `src/`. Domain types, protocol parsers, storage, identity and outbound delivery share one dependency graph. The main cross-boundary edges are:

- `mime` and `imap` form a cycle. Six files under `src/mime/` use `crate::imap` (`bodystructure.rs`, `bodystructure_extensions.rs`, `disposition.rs`, `envelope.rs`, `envelope_address.rs`, `imap_string.rs`), and `src/imap/search.rs` and `src/imap/sent_date.rs` use `crate::mime`. IMAP-specific renderers live in the MIME module.
- Unicode tables and NFC live under `src/imap/` (`unicode_17.rs`, `unicode_17_nfc.rs`, `unicode_17_ranges/`). `src/unicode.rs` re-exports them (`#[path = "imap/unicode_17_nfc.rs"]` and `crate::imap::unicode_17::is_assigned`), and `src/smtp/idna17/ulabel.rs:59` calls them. SMTP therefore depends on the IMAP module for generic Unicode data.
- `src/store/` references `crate::smtp` in 12 files (DSN envelope, mailbox validation, limits), `crate::sieve` in 6 files (for example `src/store/sieve_delivery/planning.rs` calls `sieve::parse` and `execute_with_context`) and `crate::mime` in that planning code.
- `src/sasl/scram_client_final.rs`, `src/sasl/scram_sha256_client_final.rs`, `src/pop3/session_scram.rs`, `src/pop3/session_scram_sha256.rs`, `src/managesieve/scram_final.rs` and `src/managesieve/scram_sha256_final.rs` call `crate::mime::decode_base64`; `src/pop3/message_profile.rs` calls `crate::mime::tree::parse`.
- `src/accounts/keys.rs` and `src/accounts/scram_store.rs` depend on `crate::store::file_key` (28 references); `src/accounts/identity.rs` uses `crate::sasl::saslprep` and `crate::smtp::MAX_LOCAL_PART_SIZE`; `src/registry/record.rs` uses `crate::smtp`.
- Outbound delivery files sit directly under `src/` and use `crate::smtp`, `crate::mime`, `crate::dns`, `crate::dkim`, `crate::hooks`, `crate::storage_worker` and, in `src/outbound_service.rs:7,77`, `platform::linux_poll`. The client cannot be reused without the runtime and the Linux poll boundary.
- `reactor` (100 production files, 12,839 lines) references almost every module; `src/reactor/server_loop.rs` is the single dispatch point for all protocol sessions.

Consequence: the directories are modules, not self-contained components. Generic kernels (Unicode, codecs, platform), the domain model, protocols, storage and runtime are mixed in one crate and cannot be compiled or reused separately. This is the main DDD deviation.

### DRY: confirmed duplication families

Only families confirmed by reading the definitions are listed; automated shingle scans return mostly imports and function signatures and are not used as evidence.

| Duplicated code | Occurrences | Examples and evidence |
|---|---|---|
| FNV-1a `checksum` | 12 definitions in 12 files | same offset basis `0xcbf2_9ce4_8422_2325` and prime `0x100_0000_01b3`: `src/hooks/wire.rs:155`, `src/registry/record.rs:436`, `src/store/commit_log.rs:147`, `src/store/dsn_report_journal.rs:183`, `src/store/dsn_success_journal.rs:124`, `src/store/dsn_success_report_journal.rs:122`, `src/store/expunge_codec.rs:213`, `src/store/flag_journal.rs:195`, `src/store/folders.rs:271`, `src/store/journal.rs:258`, `src/store/recent.rs:286`, `src/store/smtp_dsn_format.rs:11` |
| `encode_hex` | 9 definitions in 9 files | `src/bootstrap.rs:254`, `src/registry/record.rs:401`, `src/sasl/scram_sha1_record.rs:117`, `src/sasl/scram_sha256_record.rs:106`, `src/smtp_reply_diagnostic.rs:208`, `src/store/dsn_report_journal.rs:150`, `src/store/file_key_codec.rs:6`, `src/store/sieve_diagnostics.rs:202`, `src/store/vacation_suppression.rs:184` |
| `hex_value` | 5 definitions in 5 files | `src/registry/record.rs:428`, `src/sasl/scram_sha1_record.rs:107`, `src/sasl/scram_sha256_record.rs:96`, `src/sieve/encoded_character.rs:247`, `src/store/file_key_codec.rs:38` |
| DSN journal codec | 3 journals | `src/store/dsn_report_journal.rs`, `src/store/dsn_success_journal.rs` and `src/store/dsn_success_report_journal.rs` each define `checksum` and `parse_number` (`:179`, `:118`, `:116`) and share framing logic |
| Single-byte charset decoders | 38 files, 3,056 lines | `src/mime/charset_*.rs`: 24 files define `decode_byte`, 8 define `lookup` (for example `src/mime/charset_iso8859_10.rs:11`, `src/mime/charset_windows1253.rs:18`) |
| IMAP `next_text` | 7 definitions | `src/imap/append.rs:79`, `src/imap/copy.rs:31`, `src/imap/fetch.rs:183`, `src/imap/folder.rs:220`, `src/imap/metadata.rs:71`, `src/imap/quota.rs:55`, `src/imap/status.rs:95` |
| `compare_code_point` | 6 definitions | `src/imap/unicode_17.rs:87`, `src/smtp/idna17.rs:63`, `src/smtp/idna17/bidi_property.rs:51`, `src/smtp/idna17/joining_property.rs:34`, `src/smtp/idna17/script_property.rs:31`, `src/smtp/idna17/virama.rs:15` |
| `sync_directory` | 4 files, 8 definitions | Unix and non-Unix pair in each: `src/bootstrap.rs:265,270`, `src/maintenance/backup.rs:197,202`, `src/registry/record.rs:447,452`, `src/store/durability.rs:11,17` |
| `take_slice` | 5 definitions | `src/store/flag_journal.rs:181`, `src/store/folder_cursor.rs:27`, `src/store/journal.rs:228`, `src/store/recent.rs:273`, `src/store/smtp_dsn_cursor.rs:30` |
| CLI/TLS argument prelude | 7 `src/main_*.rs` entrypoints call `ServerMaterial::load` | `src/main.rs:175-216` (`serve_tls`) and `src/main_managesieve.rs:9-50` repeat defaults, argument count checks, material loading, error logging and config creation |
| `#[allow(clippy::too_many_arguments)]` | 50 attributes in 21 files | 49 in 20 files under `src/reactor/` (11 IMAP handler files carry 22, `src/reactor/server_loop.rs` carries 5) plus `src/outbound_service.rs:143`; handlers pass `session`, `tag`, `slot`, `generation`, `worker`, `owners` and `request_id` separately (`src/reactor/imap_append.rs:9-19`) |

### KISS, file size and test placement

- No hand-written file exceeds 500 lines except `src/importer/tests.rs` (523 lines); it has to be split to satisfy the limit.
- Four production files are between 400 and 500 lines: `src/registry/record.rs` (464), `src/abuse.rs` (413), `src/reactor/server_loop.rs` (409) and `src/registry.rs` (407). They stay within the limit, but `server_loop.rs` combines listener and protocol dispatch for every protocol and is a natural split point when the reactor moves.
- Tests are mostly separate: 266 `#[cfg(test)]` + `#[path]` module declarations across 169 production files point to separate test files (278 test files, 30,112 lines). However 60 production files still carry an inline `#[cfg(test)] mod ... { ... }` block, 3,487 lines in total. The largest are `src/storage_worker.rs` (219 lines), `src/reactor/deadline.rs` (169), `src/imap/sent_date.rs` (154), `src/outbound_policy.rs` (138) and `src/smtp.rs` (130). These modules have to move to separate files, because the rule requires tests to be kept separately.
- The 50 `too_many_arguments` allows are covered in the DRY table: a handler context (session plus slot, generation, worker and owner table) replaces the repeated seven-argument groups.

### Strategy and inheritance

Production code has one trait, `PasswordChanger` in `src/poppassd.rs:31`, and no inheritance hierarchy; behaviour variants are expressed by enums and `match` arms. The rule is met today. When components are extracted, traits or strategy objects should appear only where two real implementations exist (for example password-changing backends, or a poll backend if Decision A chooses a dependency), not for every type.

### expect, unreachable and panic

| File | Lines | Calls |
|---|---:|---:|
| `src/imap/search.rs` | 100 | 1 |
| `src/mime/parameter_join.rs` | 30 | 1 |
| `src/reactor/managesieve_protocol.rs` | 89 | 1 |
| `src/reactor/protocol.rs` | 73 | 1 |
| `src/runtime/event_control.rs` | 36 | 1 |
| `src/runtime/lease.rs` | 19, 25 | 2 |
| `src/runtime/orchestrator.rs` | 77, 97, 127, 132 | 4 |
| `src/sasl/scram_client_first.rs` | 18 | 1 |
| `src/sieve/vacation_identity.rs` | 52 | 1 |
| `src/store/commit_log.rs` | 27, 109, 112 | 3 |
| `src/store/journal.rs` | 24, 33, 37 | 3 |
| `src/store/sieve_diagnostics.rs` | 205 | 1 |
| `src/store/vacation_suppression.rs` | 187 | 1 |

`.expect(...)` is called 21 times in 13 production files (inline test modules excluded). `.unwrap()` does not appear in production code. `unreachable!` appears four times in three files: `src/imap/unicode_17_nfc.rs:42`, `src/store/journal.rs:156,175` and `src/store/recent.rs:143`. One `panic!` exists at `src/imap/unicode_17.rs:48`; it is a compile-time `const` assertion that the generated tables match `char::UNICODE_VERSION` and does not run at runtime.

Replacing the 21 `expect` and four `unreachable!` calls with typed errors or structural guarantees is Decision B. The compile-time `panic!` can stay: it fails the build if the toolchain Unicode version changes, as documented in [unicode-data.md](unicode-data.md).

### The unsafe boundary

`Cargo.toml` sets `unsafe_code = "deny"` and `src/lib.rs:5` has `#![deny(unsafe_code)]`. Two Linux-only modules lift the ban for themselves:

- `src/platform/linux_poll.rs:2` (`#![allow(unsafe_code)]`, the `poll(2)` FFI at lines 21 and 51);
- `src/platform/linux_lock.rs:2` (`#![allow(unsafe_code)]`, the `flock(2)` FFI at lines 8 and 14).

Both are gated by `#[cfg(target_os = "linux")]` in `src/platform.rs`. The remaining occurrences of the word `unsafe` in production files are comments or error strings (`src/queue.rs:179,250`, `src/registry/record.rs:260`, `src/sieve/validate.rs:167,177`, `src/store/journal.rs:101`, `src/store/model.rs:64`, `src/store/sieve_script_name.rs:19`, `src/systemd.rs:1,13`); there are no other unsafe blocks.

The new rule "запрещены любого рода unwrap, unsafe итд" conflicts with these two modules. [architecture.md](architecture.md) and [decisions.md](decisions.md) currently document them as an accepted exception. The audit records the conflict as Decision A and does not hide it.

`flock(2)` can be removed now without a new dependency. `std::fs::File::try_lock` was stabilized in Rust 1.89; the pinned toolchain is 1.97. The standard library source shipped with 1.97 documents it as `flock` with `LOCK_EX | LOCK_NB` on Unix. The Linux branch of `src/store/platform_writer_lock.rs:10-26` already maps a held lock (`WouldBlock`) to `ErrorKind::AlreadyExists` with the message "store writer is already active", so the replacement keeps behaviour and only replaces the FFI call. `poll(2)` has no safe equivalent in `std`; it remains the subject of Decision A.

### Existing solutions compared

No benchmark was run in this audit: the comparison is about dependency policy, control over protocol behaviour and maintenance cost, not measured speed.

| Need | Existing solution | Assessment against this project | Decision in the plan |
|---|---|---|---|
| Writer lock | `std::fs::File::try_lock` | Safe, stable since 1.89, matches the existing Linux `flock` semantics; the non-Linux marker branch is unchanged. | Adopt. Removes `linux_lock.rs` without a new dependency. |
| Event waiting for the reactor | `std` has no safe poll/select; crates `mio`, `polling`, `rustix` exist | Safe wrappers, but each is a dependency outside the allowlist; `mio` and `polling` define their own readiness model and event loop, `rustix` replaces the syscall layer and changes reactor call sites. Reactor, timeout and wake semantics would have to be re-verified. | Open: Decision A. |
| Base64, quoted-printable, hex, charsets | `base64`, `hex`, `quoted_printable`, `encoding_rs` | Mature crates, but outside the allowlist; charset profiles, strict and MIME modes and error behaviour are pinned by current tests and tables. Replacing them adds dependencies and requires re-checking every profile boundary. | Keep own primitives; deduplicate hex, checksum and charset drivers in `lk-codec`. |
| Unicode, NFC, SASLprep and IDNA tables | `unicode-normalization`, `idna`, `icu_*` | The data version is controlled by the dependency; this project pins Unicode 17.0.0, checks the toolchain version at compile time and keeps generators in `tools/`. A crate swap would change the dependency tree and require a new data-pinning decision. | Keep generated tables and algorithms in `lk-unicode`. |
| SCRAM SHA-1/SHA-256, HMAC, PBKDF2 | `sha1`, `sha2`, `hmac`, `pbkdf2` crates or `ring` internals | Outside the allowlist; the existing primitives are safe Rust, compared with RFC 3174, RFC 2202 and RFC 6070 vectors and already tested. `ring` is allowed for DKIM signatures, not as the application hash API ([dependencies.md](dependencies.md)). | Keep own primitives in `mail-sasl`. |
| SMTP, IMAP, Sieve parsers | `mail-parser`, `imap-proto`, `siever` | Ready-made parsers, but outside the allowlist; the project relies on its own typed state machines, exact response codes and the IMAP4rev2 and UTF8=ONLY boundaries verified on the wire. Replacement would change tested behaviour. | Keep own parsers in protocol crates. |

## Proposed workspace

The target is 18 library crates under `crates/` plus the existing root package `litterkeep-server` as the binary crate: 19 workspace members. Every member is `publish = false`. No new dependency is added: runtime dependencies stay `argon2`, `rustls` and `ring`, the dev-dependency `rcgen` stays in the root package. The workspace uses edition 2024 and `rust-version = "1.97"`; shared dependency versions are declared once in `[workspace.dependencies]` and lints inherit `unsafe_code = "deny"` and clippy `all = "warn"` (a narrow local exception exists only if Decision A keeps `poll(2)`).

Bounded contexts map to crates and dependency arrows point downward only (kernels, then domain, then protocols and storage, then runtime and binary). The reactor stays the only `poll(2)` loop and `storage_worker` the only Store owner; splitting code must not add threads or extra writers.

| Crate | Owns | Depends on |
|---|---|---|
| `lk-unicode` | Unicode 17.0.0 tables and algorithms: assigned scalar checks, NFC, mapping data, IDNA2008 property tables (bidi, joining, scripts, marks, ranges), SASLprep tables; generators in `tools/` produce them. | none |
| `lk-codec` | Base64, quoted-printable, modified UTF-7, charset table driver, `StringMode`, hex, FNV-1a checksum, header byte helpers. | `lk-unicode` |
| `lk-platform` | Writer lock, directory sync (`sync_directory`), Linux poll boundary (subject to Decision A). | none |
| `mail-domain` | Mail addresses and local-part limits, dates, flags and keywords, local routing, redirect policy, common limit constants such as `MAX_LOCAL_PART_SIZE`. | `lk-unicode`, `lk-codec` |
| `mail-dsn` | DSN envelope and report model, notify conditions, DSN format shared by SMTP, outbound and store journals. | `mail-domain` |
| `mail-mime` | MIME headers, parameters, transfer encodings, charset profiles, message tree, dispositions; no IMAP renderers. | `lk-unicode`, `lk-codec`, `mail-domain` |
| `mail-sasl` | SCRAM-SHA-1 and SCRAM-SHA-256, Argon2id records, own SHA-1/SHA-256/HMAC/PBKDF2, SASL mechanism parsing. | `lk-unicode`, `lk-codec` |
| `mail-sieve` | Sieve lexer, parser, AST, validator, executor, variables, vacation identity, string matching. | `lk-codec`, `mail-domain`, `mail-mime` |
| `mail-store` | File Store, journals, recovery, blobs, mailboxes, quota and metadata state, queue, DSN journals, `file_key` layout, backup helpers. | `lk-codec`, `lk-platform`, `mail-domain`, `mail-dsn`, `mail-mime`, `mail-sieve` (see Decision C) |
| `mail-identity` | Accounts, registry, SCRAM credential store, identity validation, account keys. | `lk-codec`, `lk-unicode`, `mail-domain`, `mail-sasl`, `mail-store` (for `file_key`) |
| `smtp-proto` | SMTP command parser and state machine, replies, DSN parameters, `smtp_trace`. | `lk-unicode`, `lk-codec`, `mail-domain`, `mail-dsn` |
| `imap-proto` | IMAP parser and state machine, profiles, search, FETCH rendering moved out of `mime` (`bodystructure*`, `envelope*`, `imap_string`), `imap_fetch`, `next_text`. | `lk-unicode`, `lk-codec`, `mail-domain`, `mail-mime` |
| `pop3-proto` | POP3 parser and session state machine, message profile. | `lk-codec`, `mail-mime`, `mail-sasl` |
| `managesieve-proto` | ManageSieve parser and session state machine. | `lk-codec`, `mail-sasl`, `mail-sieve` |
| `mail-outbound` | Outbound SMTP client, connection pool, fixed and MX route policies, BDAT, DSN formatting, DNS resolver; reusable without the Store or runtime. | `lk-codec`, `mail-domain`, `mail-dsn`, `mail-mime`, `smtp-proto`, `mail-hooks`, `mail-dkim` |
| `mail-hooks` | External filter protocol and wire types (LKH1). | `lk-codec` |
| `mail-dkim` | DKIM signing through `ring`. | `ring` only |
| `server-runtime` | Reactor, sessions, `runtime`, `control`, `storage_worker`, outbound scheduler and wakeups (`outbound_service*`), TLS transport, poppassd listener, configuration, logging, abuse policy, limits. | all library crates above, plus `lk-platform` |
| `litterkeep-server` (root package) | Binary entrypoints (`main*.rs`), CLI modules, bootstrap, seed, importer, maintenance, admin, data preparation, systemd integration. | `server-runtime` and the domain crates its commands use |

Two refinements:

- Small crates (`mail-dsn`, `mail-hooks`, `mail-dkim`) may be merged during the migration as long as the dependency direction stays downward; the list is a target, not a reason to keep empty wrappers.
- `mail-identity` needs `mail-store` only for the shared `file_key` path mapping; if `file_key` is later extracted to a lower crate, that dependency disappears. The test `src/store/file_key_tests.rs`, which uses `Accounts`, moves to a crate above both (or is rewritten through the public `file_key` surface) so `mail-store` does not gain a dev-dependency cycle with `mail-identity`.

## Migration plan

Phases 0 to 4 keep behaviour identical. No acceptance matrix row is added for this refactor, because no protocol profile changes; a phase that changes behaviour (Decision A option 2, Decision C option 2) needs its own stage, tests and matrix entries.

Phase 0 (rule fixes, after the open decisions are answered):

- adopt `File::try_lock` in the store and delete `linux_lock.rs`; implement Decision A for `poll(2)`;
- replace the 21 `expect` and four `unreachable!` calls with typed errors or structural invariants; keep the compile-time `panic!`;
- split `src/importer/tests.rs` (523 lines) into two files;
- checks: `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked --lib` on Windows, and the Linux container `rust:1.97-bookworm` for `platform` and store lock changes. The last full run of step 3 reports 1,320 passed and 4 ignored on Windows, 1,488 passed and 4 ignored on Linux; those counts are the baseline to preserve.

Phase 1 (kernels `lk-unicode`, `lk-codec`, `lk-platform`):

- move generated tables and the Unicode, IDNA and SASLprep code; generators in `tools/` write into the new crate paths; the pinned Unicode 17.0.0 data and the compile-time assertion stay unchanged;
- merge the 12 `checksum`, 9 `encode_hex` and 5 `hex_value` definitions into single helpers; make one table-driven charset decoder and move the charset tables; move base64, quoted-printable and modified UTF-7;
- merge the four `sync_directory` implementations into `lk-platform`; move the lock and poll boundaries according to Decision A;
- break the `mime` <-> `imap` cycle for shared primitives by moving the string mode and numeric timezone helpers out of `imap`; IMAP renderers follow in Phase 3;
- checks: per-crate tests, byte-for-byte comparison of generated tables, `cargo tree --locked` showing no new external dependencies, Linux container for `platform` and reactor-dependent compilation.

Phase 2 (domain crates `mail-domain`, `mail-dsn`, `mail-mime`, `mail-sasl`, `mail-sieve`, `mail-identity`):

- move model and parsing code with their test files; replace cross-module paths with crate dependencies; `mail-mime` no longer imports IMAP; move `MAX_LOCAL_PART_SIZE` and address canonicalisation from `smtp` into `mail-domain` where identity and protocol crates share them;
- move accounts and registry into `mail-identity`, depending on `mail-sasl` and `mail-store` for `file_key`; move `file_key_tests` above both;
- checks: targeted tests per affected crate; protocol crate tests unchanged.

Phase 3 (protocol crates `smtp-proto`, `imap-proto`, `pop3-proto`, `managesieve-proto`):

- move IMAP renderers (`bodystructure*`, `envelope*`, `imap_string`) from `mime` to `imap-proto` together with `imap_fetch` and `next_text`; move `smtp/idna17` into `smtp-proto` with its generated tables in `lk-unicode`;
- move the SMTP DSN types used by `store` into `mail-dsn`; remove `mime::decode_base64` calls from SASL, POP3 and ManageSieve through `lk-codec`;
- checks: profile tests per protocol crate, strict clippy on Windows and Linux, the existing wire black-box runs as a smoke check.

Phase 4 (`mail-store`, `mail-outbound`, `mail-hooks`, `mail-dkim`, `server-runtime`, `litterkeep-server`):

- move the store, queue and journals; move the outbound client without Store or worker references; keep outbound service, scheduler and wakeup glue in `server-runtime`; move hooks and DKIM;
- move the 60 inline test modules (3,487 lines) to separate `*_tests.rs` files;
- replace the 50 `too_many_arguments` allows with a reactor handler context and extract the shared CLI/TLS argument prelude in the binary crate;
- update `docs/architecture.md`, `docs/dependencies.md`, `docs/decisions.md`, `README.md` and their Russian pairs, and update the verification commands in `AGENTS.md` and CI to run the workspace (`--workspace` where a root command no longer reaches every member);
- checks: Windows `fmt`, `clippy` and tests; Linux strict clippy, lib tests and release build; at least one live wire run from `tests/blackbox/`; no test deleted or ignored to make the split pass.

## Risks and constraints

- Linux-only code: `reactor` and `platform` compile only for Linux. Windows covers build, `fmt`, `clippy` and the rest of the tests. Any change touching the reactor, `platform`, the poppassd listener or wakeups must be checked in `rust:1.97-bookworm` (strict clippy, lib tests, release build) and, when the session loop changes, by a live wire run.
- Visibility expansion: many items are `pub(crate)`; across crates they become `pub`. Keep re-exports narrow (no glob re-exports) and do not widen an API only for a test; move the test instead.
- Behaviour preservation: wire responses, error strings, file formats, journal versions, store paths and generated tables stay byte-identical unless a stage explicitly changes them. Generated tables are compared with the current files and the Unicode version stays 17.0.0 ([unicode-data.md](unicode-data.md)).
- Single writer and single reactor: `storage_worker` remains the only Store owner and the reactor the only `poll(2)` loop; the split must not add threads, second store handles or duplicate locking.
- Unsafe policy: no new `unsafe` in any crate. `#[deny(unsafe_code)]` stays inherited; a local `#![allow(unsafe_code)]` exists only in `lk-platform` and only for `poll(2)` if Decision A keeps it, recorded in [decisions.md](decisions.md) and [architecture.md](architecture.md).
- Test baseline: 1,320 passed and 4 ignored on Windows, 1,488 passed and 4 ignored on Linux at the last full run of step 3 (commit `30c7ea1`). Each phase keeps the same assertions and test count; tests are relocated, not dropped.
- Workspace commands: after the split the root commands need `--workspace`; CI and the verification block in `AGENTS.md` change in the same commit.
- Crate count: 19 members increase compile and review surface; merge small crates that add no boundary (KISS). Dependency policy stays: only `argon2`, `rustls`, `ring` and dev `rcgen` in the lockfile, checked with `cargo tree --locked`.
- Size of the change: the split touches 524 production files. Do it after decisions A to C are approved, in small commits per phase and crate, not in one commit.

## Open decisions

These are the questions the audit cannot answer from the code and rules alone. They are written here as a document instead of being asked in chat, as `AGENTS.md` requires. The workspace split (Decision D) starts only after they are answered.

### Decision A: the poll(2) boundary

**Question.** "What should be done with the `poll(2)` call: keep one narrow `unsafe` module, add a dependency, or rewrite the reactor?"

**In simple terms.** The new rule forbids `unsafe` entirely. The reactor and the poppassd listener wait for sockets through a Linux `poll(2)` wrapper; the standard library has no safe `poll` or `select`. One of the two unsafe modules (`flock`) can be removed now through `std::fs::File::try_lock`. The other (`poll`) needs a chosen boundary: either an explicit, recorded exception or a dependency that hides the syscall.

**Options.**

1. Keep one narrow `unsafe` module in `lk-platform` for `poll(2)` only; delete `linux_lock.rs`; record the exception in [decisions.md](decisions.md) and [architecture.md](architecture.md). Consequence: one acceptable `unsafe` module remains and the new rule needs an explicit exception.
2. Add a safe wrapper dependency (`rustix`, `polling` or `mio`) and remove `unsafe` from the workspace. Consequence: a new dependency outside the allowlist requires a separate decision, a lockfile change, reactor call-site changes and Linux re-verification.
3. Rewrite the reactor without `poll(2)`. Consequence: contradicts the one-reactor design in [architecture.md](architecture.md) and [decisions.md](decisions.md), high risk and large effort; not recommended.

**Additional information.** [architecture.md](architecture.md) "Platform limits", [decisions.md](decisions.md) "The unsafe boundary", [dependencies.md](dependencies.md) allowlist. The choice affects every current caller of `linux_poll::wait`: `src/reactor.rs`, `src/reactor/server_loop.rs`, `src/reactor/listener.rs`, `src/reactor/control.rs`, `src/poppassd/listener.rs` and `src/outbound_service.rs`.

### Decision B: replacing expect and unreachable

**Question.** "How should the 21 `expect` and 4 `unreachable!` calls in production code be replaced: typed errors, structural types, or an explicit exception?"

**In simple terms.** These calls abort the process if an invariant is broken. Most rely on a preceding length, bounds or state check. The rule forbids bypasses of checks, so the audit proposes to make the invariants visible to the compiler or to return typed errors instead.

**Options.**

1. Replace every call with a typed error or a structural guarantee (`NonZero`, fixed arrays, slice patterns, `let ... else` with an error) and keep behaviour unchanged. Recommended; no runtime panic path remains except the compile-time `panic!` in the Unicode version assertion.
2. Keep internal invariant panics as a documented exception. Not recommended: conflicts with the rule and leaves process aborts on malformed state.
3. Leave as is. Conflicts with the rule.

**Additional information.** The table in [expect, unreachable and panic](#expect-unreachable-and-panic) lists each site. The compile-time `panic!` at `src/imap/unicode_17.rs:48` is not covered: it fails the build, not a running server.

### Decision C: store and Sieve delivery

**Question.** "Should `mail-store` keep the dependency on `mail-sieve`, or should delivery planning move out of the store?"

**In simple terms.** During message delivery the Store owner evaluates the user's Sieve script to choose target mailboxes and applies the append in the same write transaction (`src/store/sieve_delivery/planning.rs` calls `sieve::parse` and `execute_with_context`). Keeping this inside the store keeps one writer transaction atomic; moving it out makes the store a pure repository but requires a new transaction boundary and protocol for planning.

**Options.**

1. Keep the downward edge `mail-store -> mail-sieve` and document it as part of the delivery transaction. Smaller change, preserves atomicity. Recommended for the first workspace stage.
2. Move delivery planning into `server-runtime` or a new application crate; `mail-store` exposes primitives only. Cleaner storage boundary, but requires reworking the single-writer delivery transaction and retesting delivery and Sieve behaviour.

**Additional information.** [storage-format.md](storage-format.md) and [architecture.md](architecture.md) describe the single Store owner; the current Sieve delivery code is in `src/store/sieve_delivery.rs` and `src/store/sieve_delivery/`.

### Decision D: timing of the workspace split

**Question.** "When should the workspace split be executed: before steps 4 and 5, after them, or only Phase 0 now?"

**In simple terms.** Step 6 delivers only this audit and plan. Steps 4 (Sieve extensions) and 5 (webmail) are the next items in the goal. The split touches almost every source file; doing it before new features lets them start in the new layout, but it delays them. Doing it after them avoids changing the goal order but moves the new code later. Phase 0 (lock, expect, file limit) is small and independent.

**Options.**

1. Follow the current goal order: finish steps 4 and 5 first, then run the split as a separate approved stage. Consequence: new Sieve code is written in the current crate layout (respecting the rules inside the module boundaries) and moved later.
2. Run the split immediately after this audit and before steps 4 and 5. Consequence: steps 4 and 5 start in the target crates, but the split needs its own verification pass first.
3. Run only Phase 0 now (and optionally Phase 1), then steps 4 and 5, then the rest. Consequence: removes the lock FFI, the 25 `expect`/`unreachable!` sites and the oversized test file early, with less churn than a full split.

The audit does not choose for the project; it recommends option 1 because the goal already fixes the order and because decisions A to C affect the crate layout. If the project prefers new features in crates, choose option 2 or 3.

## What this audit does not verify

- No code was changed and no build, `clippy` or test run was made for this document. The baseline test counts come from the last full run in step 3 and are quoted from that run, not rerun here.
- Numbers are static line and occurrence counts, not runtime memory, throughput or latency. No benchmark or coverage tool was run.
- The duplication list covers only families confirmed by reading definitions; it is not an exhaustive clone detection. Automated scans of five-line fragments were noisy and are not included.
- The workspace plan is a target and has not been compiled. Crate boundaries, visibility changes and dependency edges are expectations to be checked when each phase is implemented; in particular the `mail-identity -> mail-store` edge for `file_key` and the `store -> sieve` edge (Decision C) may be adjusted.
- No new acceptance rows were added to `docs/acceptance.tsv`: this is a code audit and plan without protocol changes, so the acceptance counters stay unchanged.
