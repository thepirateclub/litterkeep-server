# Project status

This page answers three questions: how ready the server is, what already works
and has been verified, and what is still only planned. The detailed protocol
profiles stay in [`docs/`](docs/README.md), and the machine-readable acceptance
matrix is in [`docs/acceptance.tsv`](docs/acceptance.tsv).

> **In short:** this is a self-contained Rust mail server with its own protocol
> parsers, its own MIME and Sieve implementation, and its own filesystem store.
> SMTP submission, IMAP4rev1, POP3 and ManageSieve are implemented and verified
> at wire level. The project does not claim full RFC conformance. Two
> third-party clients are confirmed by live runs: the Roundcube 1.7.7 webmail
> deployment and Thunderbird 162.0 over IMAP in an isolated profile;
> third-party mobile clients were not tested.

**The Russian version of this page - [docs/ru/STATUS.md](docs/ru/STATUS.md).**

## How to read this document

The designations come from the project convention and are used the same way in
every document:

| Designation | Meaning |
|---|---|
| **PASS** | There is a typed parser, a reactor or execution state transition and a profile test. The behaviour is confirmed by an independent wire check. |
| **PARTIAL** | Deliberately limited semantics. `CAPABILITY` does not present it as a broader extension. The boundary is named explicitly. |
| **NOT STARTED** | Not implemented and not advertised. |

Review date: **2026-12-20**. Sources: `README.md`, `docs/imap-profile.md`,
`docs/protocol-coverage.md`, `docs/sieve-extension-audit.md`,
`docs/sieve-coverage.md`, `docs/sieve-vacation.md`, `docs/operations.md`,
`docs/webmail.md`, `docs/acceptance.md`.

## Readiness summary

| Subsystem | Status | What is confirmed | Details |
|---|---|---|---|
| SMTP submission | **PASS** | Implicit TLS and STARTTLS, `AUTH PLAIN`, `DSN` over EHLO, `MAIL RET`/`ENVID`, `RCPT NOTIFY`/`ORCPT`, DATA and BDAT, RFC 5321 phase timeouts. The full semantics of the resulting DSN notifications per route remain unconfirmed | [protocol-coverage](docs/protocol-coverage.md#smtp) |
| IMAP4rev1 | **PARTIAL** | The command and property groups of the matrix; the full profile is not closed yet, exact statuses and boundaries are in the [matrix](docs/imap-profile.md) | [imap-profile](docs/imap-profile.md) |
| IMAP4rev2 (RFC 9051) | **PARTIAL** | Advertised by the standard profile together with IMAP4rev1 and `UTF8=ACCEPT`. `ENABLE IMAP4rev2` turns `CHECK` into tagged BAD, `SEARCH` into ESEARCH with mandatory `COUNT`, adds `OLDNAME` on SELECT/EXAMINE, untagged `COPYUID` before `EXPUNGE` for MOVE, explicit `CHARSET` handling and RFC 5258 multi-pattern LIST. Unit tests and a live two-profile wire run (`tests/blackbox/imap_rev2_utf8_only_acceptance.py`, profile `standard`, matrix T467); OLDNAME for CREATE/DELETE/RENAME/APPEND and the full command grammar remain bounded in the matrix | [imap-profile](docs/imap-profile.md) |
| IMAP UTF8=ONLY (RFC 9755) | **PARTIAL** | Strict process profile via `imap_utf8_only = true`: CAPABILITY carries `IMAP4rev1` and `UTF8=ONLY` only; after authentication the gate answers `NO [CANNOT] ENABLE UTF8=ACCEPT required` until `ENABLE UTF8=ACCEPT`; modified UTF-7 is not decoded. Unit tests and the same live wire run (profile `utf8-only`, matrix T468); the gate starts after authentication and third-party clients were not tested | [imap-profile](docs/imap-profile.md) |
| POP3 | **PASS** | STARTTLS/STLS and implicit TLS, `USER`/`PASS`, `RETR`/`DELE`, maildrop leases, UIDL across a restart | [protocol-coverage](docs/protocol-coverage.md#pop3) |
| ManageSieve | **PASS** | STARTTLS, SASL PLAIN, SCRAM-SHA-1, SCRAM-SHA-256, SCRAM-SHA-256-PLUS, `CHECKSCRIPT`/`PUTSCRIPT`/`LISTSCRIPTS`/`GETSCRIPT`/`SETACTIVE`/`DELETESCRIPT`/`RENAMESCRIPT`, literals | [sieve-coverage](docs/sieve-coverage.md) |
| Sieve | **PARTIAL** | Basic RFC 5228 profile, `fileinto`, `redirect`, `keep`/`discard`, header/address/size tests, diagnostics; RFC 5490 `mailbox` and `mboxmetadata` (`fileinto :create`, `mailboxexists`, `metadata`, `metadataexists`), RFC 8579 `special-use` (`specialuse_exists`, `fileinto :specialuse`), RFC 5229 `variables` (`set` with six modifiers, `string`, variable expansion), RFC 5228 `encoded-character` (`${hex:...}`, `${unicode:...}`), RFC 5173 `body` (`:raw`, `:content`, `:text`) and RFC 5429 `reject`/`ereject` (protocol-level SMTP 550 5.7.1 refusal, multiline reason, failure DSN with reason) and RFC 9042 `mailboxid` (`fileinto :mailboxid`, `mailboxidexists`, server-generated RFC 8474 MAILBOXID) are advertised | [sieve-coverage](docs/sieve-coverage.md), [audit](docs/sieve-extension-audit.md) |
| Filesystem storage | **PASS** | `litterkeep-store-v2` format, durable journals, atomic blob publication, recovery, `check`, `backup`, `restore` | [storage-format](docs/storage-format.md) |
| Outgoing delivery | **PASS** | Durable queue, single-flight scheduler on Linux, retry policy, local DSN after a permanent failure, TLS route with a pinned SAN and CA. Verified against an explicit relay peer; delivery over the public internet was not tested | [protocol-coverage](docs/protocol-coverage.md#outbound-smtp) |
| Outgoing MX routing | **PARTIAL** | MX resolver and route selection: `/etc/resolv.conf` nameservers and options, MX sort by preference, CNAME chain, A/AAAA fallback, null MX, failover only on a connection error, at most 8 route pools. Covered by unit tests and a live run against a local stub resolver and a local stub MX (`tests/blackbox/mx_outbound_acceptance.py`, 5 checks, preference order and failover after a refused connection); delivery to a real remote MX was not tested | [operations](docs/operations.md#incoming-mx-and-mx-routing) |
| Incoming MX listener | **PARTIAL** | `serve-mx` and `serve-mx-starttls`: SMTP without `AUTH`, without relay, local recipients only. Reactor tests and a live wire run from an independent client (`tests/blackbox/mx_inbound_acceptance.py`, 8 checks, message read back over IMAP after a restart); `serve-mx-starttls` on the wire and a real DNSBL or rate limit front-end were not exercised | [operations](docs/operations.md#incoming-mx-and-mx-routing) |
| Registry and offline administration | **PARTIAL** | Versioned checksummed registry, built-in test profile replaced by the first explicit domain, `user`/`domain`/`alias`, `must_change_password` gate, account quotas, aliases up to 8 hops. Covered by `src/admin_tests.rs` and `src/registry/tests.rs` and by a live three-phase run (`tests/blackbox/registry_cli_acceptance.py`, 23 checks): listings and `check`, must_change login refused, alias delivery, second Store writer refused, CLI write invisible to the running snapshot and visible after a restart; registry writes from several CLI processes at the same time were not exercised | [operations](docs/operations.md#accounts-domains-and-aliases) |
| Configuration file | **PARTIAL** | Strict `server.conf` parser for limits, anti-abuse policy, log, TLS material, DKIM and hooks, covered by unit tests; start-up effects were confirmed live for limits, anti-abuse policy (three restarted configurations), log and TLS rotation | [operations](docs/operations.md#configuration-file) |
| DKIM signing | **PARTIAL** | RSA-2048 PKCS#1 v1.5 SHA-256 with relaxed/relaxed canonicalisation, `dkim-record` and `dkim-sign`; `src/dkim/tests.rs` and a live delivery whose signature was checked by an independent verifier (`tests/blackbox/dkim_live_acceptance.py`). Key rotation and validation by a real receiving MTA were not exercised | [operations](docs/operations.md#dkim) |
| Filter hooks | **PARTIAL** | Hook protocol v1 over a Unix-domain socket, verdict normalisation, quarantine only at `data_end`, 5-failure breaker; `src/hooks/tests.rs`, reactor tests and a live run with an external filter process (15 checks, `tests/blackbox/hook_live_acceptance.py`). Sieve non-execution during quarantine and the `outbound` point were not exercised | [operations](docs/operations.md#hooks) |
| IMAP QUOTA (RFC 9208) | **PARTIAL** | `GETQUOTAROOT`, `GETQUOTA` and the `STORAGE` resource in 1024-octet units; `SETQUOTA` is always refused; wire tests and a live network run (`tests/blackbox/imap_quota_metadata_acceptance.py`, APPEND within and beyond the quota, usage unchanged after a refusal) | [imap-profile](docs/imap-profile.md) |
| IMAP METADATA (RFC 5464) | **PARTIAL** | `GETMETADATA`/`SETMETADATA` over a durable `LKMD` v1 journal with entry, value and count limits; wire tests and a live network run with the limits and a restart; a value sent as a literal is refused with `BAD invalid command syntax` | [imap-profile](docs/imap-profile.md) |
| Operational tooling | **PARTIAL** | `init`, `seed`, `check` and `backup` have independent runs; `user`/`domain`/`alias`, `import-mailcow`, `backup`, `restore` and the `runtime` control commands have live runs (`tests/blackbox/registry_cli_acceptance.py`, `mailcow_import_acceptance.py`, `operations_backup_acceptance.py`, `operations_lifecycle_acceptance.py`, matrix T449, T451, T453, T454, T466); `import-maildir` and `sieve-errors` are covered by tests only (matrix T448); `mailbox-ids` has a CLI unit test only | [operations](docs/operations.md) |
| POPPASSD | **PARTIAL** | Separate implicit-TLS service, POP3-like dialogue, rotation through the Admin layer; covered by tests and by a live wire run with an independent Python TLS client (19 checks, `tests/blackbox/poppassd_password_change.py`); a third-party client was not exercised; the systemd unit was verified in the lifecycle run (T464) | [operations](docs/operations.md#poppassd) |
| Deployment on a systemd host | **PARTIAL** | Native TLS front-end, anti-abuse policy, metrics exposition with documented alert thresholds, online backup and restore at volume, and systemd unit lifecycle verified on a clean Fedora Linux 44 podman machine with a local CA (`tests/blackbox/operations_*_acceptance.py`, 185 checks in four scripts, matrix T453, T454, T463-T466). Not verified: an actual reboot (shared podman machine with a foreign container), a public CA-issued certificate, a bare-metal host and an Alertmanager deployment | [operations](docs/operations.md#deployment-checklist) |
| Maildir import and mailcow migration | **PARTIAL** | Offline Maildir++ import through the single Store owner with a resumable journal, mailcow vmail layout, aliases from an export, Sieve scripts; `import-mailcow` recognises mail_crypt and Dovecot-LZ4 files and restores CRLF line endings. Live run of 2026-12-20 against mailcow dovecot 2.3.21.1-6 in podman (`tests/blackbox/mailcow_import_acceptance.py`): dry-run counted the encrypted store, a dovecot plaintext export migrated 1 account, 2 aliases, 2 messages in INBOX and Junk and the active Sieve script, read back over IMAP and ManageSieve. A raw encrypted store is not decrypted by the importer; mailcow SQL state, password hashes and per-account quotas were not transferred | [operations](docs/operations.md#maildir-import-and-mailcow-migration) |
| Webmail (Roundcube) | **PASS** | Separate compose service `roundcube/roundcubemail:1.7.7-apache` against the native TLS ports (IMAP 143, SMTP submission 25, ManageSieve 4190), SQLite volume, loopback HTTP port and `restart: unless-stopped`. Live run of 2026-12-20 with `podman-compose` 1.6.0 on podman 6.2.0-rc1 (`tests/blackbox/roundcube_webmail_acceptance.py`, 47 checks): login, message list, view and preview, send with Cyrillic, copy in Sent, filters page, special-use LIST. Not verified: a public CA certificate, a TLS reverse proxy, attachments, backup of the volume and Docker Compose (matrix T475) | [webmail](docs/webmail.md) |
| Client interoperability | **PARTIAL** | Two third-party clients are confirmed by live runs: Roundcube 1.7.7 webmail (matrix T475) and Thunderbird 162.0 over IMAP in an isolated profile (matrix T477). Found boundaries: the server requires `BODY=8BITMIME` for high-bit bodies, so Roundcube sets `force_7bit`; Roundcube lists subscribed folders only; Thunderbird IMAP was checked without SMTP submission, ManageSieve, UI actions or attachments. Third-party mobile clients were not tested (matrix T476); the earlier TECNO CH6i run used the project's own Android client | [webmail](docs/webmail.md) |

## Acceptance in numbers

The matrix [`docs/acceptance.tsv`](docs/acceptance.tsv) contains 471 checks:

| Status | Count | Meaning |
|---|---:|---|
| `PASS` | 358 | The check was performed and confirmed by an independent observation |
| `PARTIAL` | 101 | Only part of the boundary is confirmed, the rest is named explicitly |
| `SUPERSEDED` | 8 | An earlier checkpoint replaced by a later check |
| `BLOCKED` | 1 | The check could not be performed for an external reason |
| `FAIL` | 1 | The check was performed and did not pass |
| `GAP` | 1 | A recorded gap without an attempt to check |
| `NOT RUN` | 1 | Prepared but never executed |

The column format and the meaning of the statuses are explained in
[`docs/acceptance.md`](docs/acceptance.md#the-matrix-format).

## What is done and verified

### SMTP submission

A single process accepts submission on 1465 (implicit TLS) and 1587 (STARTTLS).
The TLS handshake completes before any greeting is sent, so credentials never
travel in clear text. `AUTH PLAIN` only works after TLS.

The accepted typed envelope passes through DATA and BDAT to the single Store
owner, is stored in a commit-linked sidecar and is recovered after a reopen.
RFC 3461 `DSN` is advertised over EHLO; independent raw-socket peers confirmed
the capability, the acceptance of `MAIL RET=HDRS ENVID=...`, `RCPT
NOTIFY=FAILURE ORCPT=...`, the completion of DATA and the refusal of the same
parameters after HELO.

The delivery phase uses RFC 5321 timeouts that can be configured at process
start. An I/O error destroys the dirty connection, the durable job moves into the
retry policy and the channel is not returned to the pool.

### IMAP4rev1

`CAPABILITY`, `ID`, `NOOP`, `LOGOUT`, `STARTTLS`, `LOGIN`,
`AUTHENTICATE PLAIN` with SASL-IR, `NAMESPACE`, `ENABLE`, `CREATE`/`DELETE`/
`RENAME`, `SUBSCRIBE`/`UNSUBSCRIBE`, `SELECT`/`EXAMINE`, `APPEND`, `FETCH`,
`UID FETCH`, `SEARCH`, `UID SEARCH`, `STORE`, `UID STORE`, `COPY`/`MOVE`,
`EXPUNGE`/`UID EXPUNGE`, `CLOSE`, `UNSELECT`, `CHECK`, `IDLE`/`DONE`,
`LIST SPECIAL-USE`, `RETURN` and `CREATE USE` are working.

Key confirmed properties: `APPEND` atomically preserves the initial flags and
`INTERNALDATE` together with the UID; the event-driven IDLE wakes only selected
sessions and returns to normal commands through `DONE` after a durable APPEND;
the durable folder catalog exposes the default `SPECIAL-USE` folders; `RENAME`
keeps stable internal IDs for the whole subtree; `DELETE` retires an ID
permanently and refuses INBOX or a parent that still has children; `LSUB`
exposes missing subscriptions as `\Noselect`; `STATUS` reads mailbox counters
without selecting the folder; `EXPUNGE` rebuilds the sequence numbers without
reusing UIDs and is denied after `EXAMINE`.

The IMAP listener runs one of two process profiles selected by `imap_utf8_only`
in `server.conf`. The default standard profile advertises `IMAP4rev1`,
`IMAP4rev2` and `UTF8=ACCEPT`; `ENABLE IMAP4rev2` switches the session to the rev2
semantics and UTF-8 string mode, after which `CHECK` gets tagged BAD,
`SEARCH`/`UID SEARCH` always answer with `ESEARCH` including `COUNT`, an explicit
`SEARCH CHARSET` is allowed, `SELECT`/`EXAMINE` of a non-NFC name add the `OLDNAME`
extended data item to the unsolicited LIST, `EXAMINE` completes with
`[READ-ONLY] EXAMINE completed`, `MOVE`/`UID MOVE` send `* OK [COPYUID ...]`
before `EXPUNGE` and `LIST` accepts an RFC 5258 multi-pattern list. The strict
profile (`imap_utf8_only = true`) advertises `IMAP4rev1` and `UTF8=ONLY` instead
and requires `ENABLE UTF8=ACCEPT` for mailbox, search and fetch commands after
authentication; a synchronizing APPEND literal before `ENABLE` is refused
immediately with `NO [CANNOT]` and without a continuation. Both profiles passed
the live wire run `tests/blackbox/imap_rev2_utf8_only_acceptance.py` on the
shared Fedora Linux 44 podman machine with a release binary and a local CA
(matrix T467 and T468). Deprecated rev1 responses (`* n RECENT`, `\Recent`,
`STATUS RECENT`, `LSUB`, `SEARCH NEW`) stay available to rev1 clients, and the
named boundaries are in the matrix.

The exact line-by-line matrix with the status and the verifiable boundary is in
[`docs/imap-profile.md`](docs/imap-profile.md).

RFC 9208 QUOTA and RFC 5464 METADATA are also served, in a deliberately limited
form: `GETQUOTAROOT`/`GETQUOTA` with the `STORAGE` resource on the root `""`,
`SETQUOTA` always refused, and `GETMETADATA`/`SETMETADATA` without options over
the `/private/` and `/shared/` entries of a durable `LKMD` v1 journal. Both are
covered by wire tests in `src/reactor/imap_quota_tests.rs` and
`src/reactor/imap_metadata_tests.rs`; an independent live network run
(`tests/blackbox/imap_quota_metadata_acceptance.py`) checked the quota report,
the refusal of `SETQUOTA`, APPEND beyond the quota with unchanged usage, the
metadata limits, deletion and durability across a restart.

### POP3

`serve-pop3-starttls` on 1110 and `serve-pop3-tls` on 1995. STLS is mandatory
before `PASS`, or implicit TLS is used. The command order, the refusal of
`NOOP` outside TRANSACTION per RFC 1939 §5, the 40-character argument limit per
RFC 1939 §3, `UIDL` surviving a restart and deletion through a maildrop lease
are all verified.

### ManageSieve

All four listeners run in the same process, so the script catalog, SMTP delivery
and IMAP visibility share exactly one Store owner. STARTTLS, SASL PLAIN with
initial-response and with challenge/response flow, SCRAM-SHA-1, SCRAM-SHA-256
and SCRAM-SHA-256-PLUS when a TLS 1.3 exporter is available, synchronous and
fragmented literals and the full set of script catalog commands are
implemented.

### Sieve

The advertised capability is strictly limited to:
`fileinto subaddress envelope copy vacation vacation-seconds imap4flags mailbox mboxmetadata special-use variables encoded-character body reject ereject mailboxid`.

RFC 5490 `mailbox` and `mboxmetadata` are advertised: `fileinto :create`,
`mailboxexists`, `metadata` and `metadataexists` read the Store folder catalog
and the durable mailbox annotations of the delivering account.

RFC 8579 `special-use` is advertised as well: `specialuse_exists` tests the
special-use attributes of a named mailbox or of any mailbox of the account, and
`fileinto :specialuse` selects a mailbox by the typed special-use attribute of
the Store folder catalog, keeps the positional default mailbox when it carries
the attribute, and assigns the attribute to a mailbox created by `:create`
after a fallback. Constant attribute literals are validated on upload; a script
with `variables` may substitute the attribute and the result is checked at
runtime.

RFC 5229 `variables` is advertised: `set` with the six modifiers, the `string`
test, per-script scope, match captures and expansion of variables at execution
time in condition and action strings, `fileinto`/`redirect` targets, vacation
strings, metadata and special-use attributes, comparators and envelope-part
selectors. RFC 5228 `encoded-character` (`${hex:...}`, `${unicode:...}`) is
advertised as well. Values are kept as octets without lossy UTF-8 conversion;
strict UTF-8 is required only at textual runtime boundaries (mailbox, address,
header and annotation names, comparator and envelope-part selectors, vacation
subject and sender). `:length` and value truncation count valid UTF-8 scalar
values as one character and each invalid octet as one character. A decimal
capture reference that overflows the machine index type is rejected on upload,
and a decoded octet string for a text-only field is a parse error.

RFC 5173 `body` is advertised: `:raw` searches the undecoded body after the
first empty line even when the header block is not a valid CRLF header; `:text`
is the `:content "text"` subset, and `:content` filters MIME parts by a type or
type/subtype spec. Matches never cross part boundaries, multipart parts are
searched by their prologue and epilogue, `message/rfc822` and `message/global`
parts by the header of the nested message, and other leaves by the
transfer-decoded bytes with UTF-8 conversion for `text/*` (a part that cannot
be decoded falls back to its bytes locally). Wildcards do not set match
variables. The parse tree is cached per execution with the MIME bounds of
16 levels and 256 parts; each execution has a scan budget of 8 message sizes
clamped to 16-256 MiB and 16 million shared glob steps, and exceeding it ends
the script with `matcher-work-limit` and an implicit keep.

RFC 5429 `reject` and `ereject` are advertised: a policy refusal cancels the
implicit keep and all delivery actions; when every recipient refuses and the
reason can be sent over SMTP, nothing is written and SMTP returns 550 with the
enhanced status 5.7.1 on every line of a multiline reason. `ereject` replaces a
non-ASCII reason with an ASCII fallback for the SMTP refusal. A partial
multi-recipient refusal or a non-ASCII `reject` reason accepts the message and
publishes a failure DSN with the reason (`Action: failed`, `Status: 5.7.1`); a
null reverse-path or a NOTIFY policy without FAILURE suppresses that DSN.

RFC 9042 `mailboxid` is advertised: the server generates the RFC 8474
MAILBOXID from the account and the stable numeric folder ID, so it survives a
rename and is not reused after a delete. `fileinto :mailboxid` targets the
mailbox with the matching ID and falls back to the positional mailbox when no
mailbox matches; with `:create` the fallback creates the positional mailbox
with a new server-generated ID. `mailboxidexists` requires every listed ID to
exist, `:mailboxid` together with `:specialuse` is rejected at upload, and both
arguments expand variables at execution time. The offline command `mailbox-ids`
prints folder names and their MAILBOXIDs.

Delivery errors are available to the owner through `sieve-errors`: every line
contains the delivery transaction, the account, the script version that was
actually executed and a typed error code. The journal is limited to 1 MiB, and
exhausting the quota rejects the transaction before SMTP success rather than
accepting a message without the promised diagnostics.

### Filesystem storage

A blob is published through a temporary file, `fsync`, an atomic rename and a
directory sync. Mailbox links, flags, folders, subscriptions, Recent, Sieve,
diagnostics, the queue and global transaction commits use framed append-only
journals. A fully invalid frame counts as corruption, an incomplete tail is
safely truncated. Metadata entries use their own append-only `LKMD` v1 journal,
and `restore` writes a backup into a missing or empty destination and runs the
checker on the result.

A UID is monotonic within a mailbox and is never reused after EXPUNGE. COPY
shares an immutable blob, MOVE publishes the destination and the source
tombstone in one transaction. There is no automatic migration from earlier
development formats: an unknown or unmarked directory with mail data is
rejected.

### Operational tooling

`init` creates the local acceptance accounts with Argon2id PHC and random
passwords in `test-accounts.tsv`. `seed` fills the test mailboxes according to
the manifest `tests/fixtures/seed-manifest.tsv` and does not double the
fixtures on a repeated run. `check` takes the exclusive Store lock, performs
the standard recovery and reads every blob referenced by a mailbox or a pending
delivery; orphan blobs are only counted. `backup` requires a stopped Store
owner.
`user`, `domain` and `alias` edit the offline registry; `import-maildir` and
`import-mailcow` import mail offline through the single Store owner; `restore`
rebuilds a store from a backup; `dkim-record` and `dkim-sign` work with the DKIM
key; `serve-poppassd-tls` changes passwords over implicit TLS. `server.conf` (or
`LITTERKEEP_CONFIG`) sets limits, anti-abuse policy, log policy, TLS material,
DKIM and hooks. The systemd units under `deploy/` were exercised on a clean
Fedora Linux 44 podman machine: start, reload, restart after `SIGKILL`, graceful
shutdown with active connections and the POPPASSD unit
(`tests/blackbox/operations_lifecycle_acceptance.py`, 42 checks).

Connection admission (`max_sessions`, `max_sessions_per_ip`,
`connection_rate_limit`) and failed-login blocks (`auth_failure_limit`,
`auth_block_seconds`) apply to every client address on SMTP, IMAP, POP3 and
ManageSieve; the policy is verified by `src/abuse_tests.rs` (12 tests) and
`tests/blackbox/operations_abuse_acceptance.py` (36 checks). `runtime metrics`
exposes Prometheus text through the local control socket; recommended warning
and critical thresholds are in
[`docs/operations.md`](docs/operations.md#metrics-and-alerts). `runtime backup`
and `restore` were verified on 303 message links
(`tests/blackbox/operations_backup_acceptance.py`, 46 checks).

The runtime control socket returns only lifecycle metadata: task state,
generation-protected IDs and held resources. Message bodies, passwords and TLS
keys are neither returned nor logged. The socket is created as
`$TMPDIR/litterkeep-control-<pid>.sock` with mode 0600 and its path is stored in
`<data-dir>/runtime.control` with mode 0600.

### Webmail and client interoperability

Roundcube 1.7.7 runs as a separate compose service from
`deploy/roundcube/compose.yaml` while the server stays a native systemd
service. It connects to IMAP on 143, SMTP submission on 25 and ManageSieve on
4190 over STARTTLS, verifies the certificate and name against the mounted CA,
keeps its SQLite database in the `roundcube-db` volume and has
`restart: unless-stopped`. The live run of 2026-12-20 started both services with
`podman-compose` 1.6.0 on podman 6.2.0-rc1 and passed all 47 checks of
`tests/blackbox/roundcube_webmail_acceptance.py`: login form and cookies, message list
against IMAP EXISTS and UID, view and preview, compose and send with Cyrillic
verified by an independent IMAP reader, copy in Sent, the ManageSieve filters
page and the special-use flags on LIST. Details and boundaries are in
[docs/webmail.md](docs/webmail.md).

Two findings were recorded. The server refuses high-bit body octets without
`BODY=8BITMIME` with `552 5.3.4 message too large` (RFC 6152, covered by
`tests/blackbox/smtp_size_declaration.py`), so `roundcube.inc.php` sets
`force_7bit = true`; Roundcube 1.7.7 sends 8bit without that MAIL parameter.
Roundcube lists subscribed folders only. Account creation starts with an empty
subscription list (confirmed on a fresh stand in T477); on the T475 stand `Sent`
was subscribed, so Roundcube showed INBOX and Sent, and the remaining folders
appear after subscription in Settings > Folders. The server returns all folders
with special-use flags on `LIST`.

Thunderbird 162.0 (Windows release build 20261203224436) was checked over IMAP
in an isolated temporary profile started with `-no-remote -headless -profile`.
The live run of 2026-12-20 of `tests/blackbox/thunderbird_acceptance.py` passed
22 checks and failed 0: STARTTLS, AUTHENTICATE PLAIN, ID, ENABLE UTF8=ACCEPT,
LIST, NAMESPACE, SELECT INBOX and FETCH with only OK responses, and the seeded
message appeared in the local INBOX and INBOX.msf. Details are in
[docs/webmail.md](docs/webmail.md). T475 and T477 are PASS; T476 is PARTIAL
because third-party mobile clients were not tested (no Android device was
attached), and the earlier TECNO CH6i run used the project's own Android client.

### Registry, administration and configuration

Domains, accounts and aliases live in a versioned, checksummed registry under
`<data-dir>/registry/` (`litterkeep-registry v1` records). An empty registry
gives the built-in test profile: owned `test`, `litterkeep.test` and
`xn--bcher-kva.test` with the primary `litterkeep.test`, and peer `peer.test`;
the first explicit domain replaces it completely. `user add` creates an account
in an owned domain with a password read from a file, optional `--quota` and
optional `--must-change`; `--must-change` blocks protocol login until the
password is changed with `user passwd` or through POPPASSD. Aliases resolve only
inside owned domains, up to 8 hops, and are not logins. This is covered by
`src/admin_tests.rs` and `src/registry/tests.rs`.

### DKIM, hooks and MX

With `dkim_key`, `dkim_selector` and `dkim_domain` configured, outgoing mail is
signed with RSA-2048 PKCS#1 v1.5 SHA-256 and relaxed/relaxed canonicalisation;
covered by `src/dkim/tests.rs`. With `hook_socket` configured, an external filter
is consulted over a Unix-domain socket at `connect`, `mail_from`, `rcpt_to`,
`data_end` and `outbound`; verdicts are accept, quarantine, reject and tempfail,
quarantine is honored only at `data_end`, and 5 consecutive failures open a
60-second breaker. Covered by `src/hooks/tests.rs` and reactor tests.

`serve-mx` and `serve-mx-starttls` accept mail from other MTAs without `AUTH`
and without relay, for local recipients only. The outgoing MX policy resolves
recipient domains through `/etc/resolv.conf`, sorts MX records by preference,
falls back to A/AAAA when no MX exists, and tries the next host only after a
connection failure; the resolver and route selection are covered by unit tests.
Delivery to a public MX over the internet was not verified.

## Partially implemented

| Area | Status | What is limited |
|---|---|---|
| IMAP `CAPABILITY`, `ID`, `NOOP`, `LOGOUT` | PARTIAL | `ID` answers `* ID NIL` so that it does not expose an implementation fingerprint. Unlisted extensions are not supported |
| IMAP `LIST`, `LSUB`, `STATUS` | PARTIAL | Multi-namespace and breakout naming are not implemented; `LIST` accepts the RFC 5258 multi-pattern form, `LSUB` multi-pattern is refused and a legacy undecodable pattern is silently ignored |
| IMAP `ENABLE` | PARTIAL | `IMAP4rev2` and `UTF8=ACCEPT` are supported; in the strict `UTF8=ONLY` profile `ENABLE UTF8=ACCEPT` is required and `ENABLE IMAP4rev2` is ignored; unsupported capabilities are ignored |
| IMAP `APPEND` | PARTIAL | Internationalised headers are confirmed, but the full RFC 9755 profile gate is not closed |
| IMAP `FETCH`, `UID FETCH` | PARTIAL | A limited set of section and partial reads; the full RFC 3501 set is not closed |
| IMAP `SEARCH`, `UID SEARCH` | PARTIAL | The evaluator is implemented, but no claim on the full RFC 9051 key group is made; after `ENABLE IMAP4rev2` the answer is always ESEARCH with `COUNT` and explicit `CHARSET` is allowed |
| IMAP address groups | PARTIAL | `ENVELOPE` and the SEARCH address keys are implemented in part |
| IMAP4rev2 profile (RFC 9051) | PARTIAL | Advertised in the standard profile; the rev2 deltas are verified, OLDNAME for CREATE/DELETE/RENAME/APPEND is not implemented and deprecated rev1 responses stay for dual-version compatibility |
| IMAP `UTF8=ONLY` (RFC 9755) | PARTIAL | Strict process profile via `imap_utf8_only = true`; the gate starts after authentication, rev2 behavior is absent and no third-party client was tested |
| IMAP `QUOTA` (RFC 9208) | PARTIAL | `GETQUOTAROOT`, `GETQUOTA` and `STORAGE` in 1024-octet units; `SETQUOTA` is parsed and always refused; live network run recorded in T459 |
| IMAP `METADATA` (RFC 5464) | PARTIAL | `GETMETADATA`/`SETMETADATA` without options, `/private/` and `/shared/` entries only, limits 255/4096/64; live network run recorded in T460, a literal value is refused with `BAD invalid command syntax` |
| Sieve `variables` (RFC 5229) | PARTIAL | Advertised; the byte-exact profile and runtime rechecks are covered by unit tests, an independent ManageSieve wire run and a third-party client were not tested |
| Sieve `encoded-character` | PARTIAL | Advertised; hex and Unicode decoding reaches the byte-valued AST and actions, a live ManageSieve run with raw octets and a third-party client were not tested |
| Sieve `body` (RFC 5173) | PARTIAL | Advertised; `:raw`, `:content` and `:text` are covered by unit and Store tests, a live ManageSieve wire run and a third-party client were not tested; a part that cannot be decoded uses a local byte fallback rather than a converted string |
| Sieve `reject`, `ereject` (RFC 5429) | PARTIAL | Advertised; protocol-level SMTP 550 5.7.1 refusal, multiline reason and failure DSN with reason for a partial refusal and a non-ASCII `reject`; covered by unit, Store and StorageWorker tests, a live ManageSieve wire run and a third-party client were not tested; an RFC 5429 MDN fallback and UTF-8 SMTP response negotiation are not implemented |
| Sieve `mailboxid` (RFC 9042) | PARTIAL | Advertised; server-generated RFC 8474 MAILBOXID from the account and stable folder ID, `fileinto :mailboxid` with positional fallback and `:create`, `mailboxidexists`, and a load-time rejection of `:mailboxid` with `:specialuse`; covered by unit, Store and CLI tests; IMAP OBJECTID and a live ManageSieve wire run were not tested; IMAP OBJECTID advertisement is not implemented |
| POP3 authentication | PASS with a limit | A successful password is confirmed; other mechanisms are not |
| Linux-only reactor | Platform limit | On Windows the project builds and tests, but `serve` and the other reactor commands do not run |

## Planned but not started

| Extension or goal | RFC | What it would take |
|---|---|---|
| Sieve IMAP events | RFC 6785 | A defined event context for the Sieve execution |

The full inventory with the next necessary boundary for each extension is in
[`docs/sieve-extension-audit.md`](docs/sieve-extension-audit.md).

## Deliberate limitations

These are not defects and not tasks; they are recorded boundaries of the
project.

- **Not intended for the public internet.** It is considered a research-grade
  implementation. Native TLS listeners, an anti-abuse policy, systemd units,
  metrics exposition and backup/restore are implemented and were verified on a
  clean Linux host with a local CA, but before any public exposure it still needs
  a CA-issued certificate, host firewall and OS hardening, a monitoring and
  alerting deployment, scheduled backups, a boot test of autostart and
  interoperability checks with further real mail clients (the Roundcube 1.7.7
  webmail and Thunderbird 162.0 over IMAP were verified; third-party mobile
  clients were not).
- **One Store owner.** A second parallel writer is rejected: `check`, `backup`,
  `restore`, `sieve-errors` and the import commands work offline and therefore
  must not run in parallel with the server. `user`, `domain` and `alias` edit the
  registry without opening the Store, but a running server keeps its snapshot,
  so they also require a stopped server.
- **No automatic format migration.** Moving from earlier development formats to
  `litterkeep-store-v2` is not performed.
- **Windows does not run the server.** The reactor relies on the Linux
  `poll(2)`; a Windows host is used for building, `fmt`, `clippy` and tests.
- **Size limits.** By default DATA and the IMAP response are limited to 25 MiB,
  and the immutable-blob budget in the data directory is also 25 MiB. The
  defaults can be raised in `server.conf` (`max_message_size` up to 1 GiB and
  never above `blob_quota`, `blob_quota`); an excess is rejected before the
  temporary blob is created.
- **Outgoing mail routing.** A fixed route accepts only an explicit numeric
  `IP:port`, which excludes hidden blocking DNS from the transport worker. The
  MX policy resolves recipient domains through `/etc/resolv.conf`, prefers MX
  records with an A/AAAA fallback and delivers over plaintext SMTP to port 25;
  it never switches route after the SMTP exchange has started.
- **One route profile for a Sieve redirect** - the typed domain `peer.test`. A
  forbidden route yields an implicit keep and a Sieve diagnostic, and a
  corrupted job gets the terminal code `5.7.1` instead of meaningless retries.

## How to reproduce the verification

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
cargo build --locked --release --bin litterkeep-server
cargo run --locked -- help
```

The pinned toolchain is Rust **1.97.0** (`rust-toolchain.toml`), which is also
the version in `Cargo.toml` and in the `rust:1.97-bookworm` Docker image.

The same set runs in CI on every push: `fmt` and `clippy` on ubuntu and
windows, the tests on ubuntu and windows, plus a release build. The badge at the
top of the README shows the current state.

The black-box checks live in `tests/blackbox/`. They require a running server
and a Linux environment; the README describes the order to run them. The
machine-readable matrix of the checks that were actually performed is
`docs/acceptance.tsv`.

## Where to look for details

| Document | Subject |
|---|---|
| [`docs/README.md`](docs/README.md) | Documentation navigation and reading order |
| [`docs/ru/README.md`](docs/ru/README.md) | The same navigation in Russian |
| [`docs/architecture.md`](docs/architecture.md) | Process, resource ownership, durability |
| [`docs/runtime-lifecycle.md`](docs/runtime-lifecycle.md) | Tasks, waiting, wake-up, cancellation |
| [`docs/storage-format.md`](docs/storage-format.md) | Storage format and recovery |
| [`docs/decisions.md`](docs/decisions.md) | Architectural decisions taken and their cost |
| [`docs/dependencies.md`](docs/dependencies.md) | Production dependencies and the project's own primitives |
| [`docs/security.md`](docs/security.md) | Security profile |
| [`docs/client-setup.md`](docs/client-setup.md) | Connecting a mail client |
| [`docs/webmail.md`](docs/webmail.md) | Roundcube webmail service, client compatibility and boundaries |
| [`docs/protocol-coverage.md`](docs/protocol-coverage.md) | Detailed coverage of SMTP, IMAP, POP3, Sieve and outbound |
| [`docs/imap-profile.md`](docs/imap-profile.md) | Line-by-line IMAP matrix with statuses |
| [`docs/sieve-coverage.md`](docs/sieve-coverage.md) | Sieve and ManageSieve profile |
| [`docs/sieve-vacation.md`](docs/sieve-vacation.md) | RFC 5230 vacation action and the remaining RFC gaps |
| [`docs/sieve-extension-audit.md`](docs/sieve-extension-audit.md) | Inventory of Sieve extensions |
| [`docs/unicode-data.md`](docs/unicode-data.md) | Pinned Unicode data version |
| [`docs/code-audit.md`](docs/code-audit.md) | Code audit against the project rules and the workspace split plan |
| [`docs/acceptance.md`](docs/acceptance.md) | Final acceptance per task |
| [`docs/acceptance.tsv`](docs/acceptance.tsv) | Machine-readable acceptance matrix |
| [`docs/operations.md`](docs/operations.md) | Configuration, anti-abuse policy, control commands, metrics and alerts, TLS rotation, log, backup and restore, registry CLI, DKIM, hooks, MX, systemd deployment checklist |
| [`GOAL.md`](GOAL.md) | Index of the development journal; parts in [docs/journal/](docs/journal/) |
