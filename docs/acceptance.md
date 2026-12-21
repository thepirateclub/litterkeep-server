# Final acceptance

> **About this document.** Final acceptance per task: what was confirmed and how. The machine-readable matrix is in acceptance.tsv.
>
> Documentation navigation - [docs/README.md](README.md), project status - [STATUS.md](../STATUS.md).

## The matrix format

The full acceptance is in [`acceptance.tsv`](acceptance.tsv) - it is a TSV
without escaping, 472 data rows plus the column header:

| Column | Value |
|---|---|
| `id` | Task identifier, for example `T383` |
| `status` | Task result, see the list of values below |
| `layer` | Verification layer: RFC profile, wire acceptance, storage, lifecycle |
| `evidence` | What exactly confirms the result: commands, versions, the extent of the runs and the boundaries that remained unchecked |

The `status` values and their actual count in the current matrix:

| Status | Count | Value |
|---|---:|---|
| `PASS` | 359 | The check was performed and confirmed by an independent observation |
| `PARTIAL` | 101 | Only part of the boundary is confirmed, the rest is named explicitly in `evidence` |
| `SUPERSEDED` | 8 | An earlier checkpoint replaced by a later check |
| `BLOCKED` | 1 | The check could not be performed for an external reason |
| `FAIL` | 1 | The check was performed and did not pass |
| `GAP` | 1 | A recorded gap without an attempt to check |
| `NOT RUN` | 1 | Prepared but never executed |

The `evidence` column always contains both the confirmation and the explicitly
named limitations. A row with the `PARTIAL` status does not mean that the task
is not done: it means that the performed part is confirmed, and the unconfirmed
boundary is listed explicitly.

The sections below break the acceptance down by topic.

## RFC 3461 SMTP DSN negotiation

T405: after enabling the RFC 3461 wire capability independent Python raw-socket
clients check `250-DSN` in EHLO, the acceptance of `MAIL RET=HDRS ENVID=...` and
`RCPT NOTIFY=FAILURE ORCPT=...`, a completed DATA transaction, as well as the
refusal of the same parameters after HELO. The runs were
`tests/blackbox/smtp_dsn_negotiation.py` and
`tests/blackbox/smtp_dsn_refusal.py` against a Linux Rust 1.97.1 release server
in a separate Store. This proves the ESMTP negotiation and the envelope
acceptance, not the sending of the final DSN over the network, not a downstream
relay and not the interaction with the Litterkeep app. The earlier T349/T350
record the old refusal state before enabling the capability and do not describe
the current server.

T406: the own implementation now publishes a failure DSN to the external
original sender through a durable outbound job with an empty reverse-path. The
Linux-only test checks a permanent RCPT refusal, the preservation of the job
after the reopen, a second SMTP connection, the multipart/report and the absence
of the original body with RET=HDRS. The Windows full suite (1053 library + 1
CLI, 4 ignored), strict Clippy and rustfmt passed. The Linux test itself has
not been compiled yet: the available Rust container does not contain a working
`cc` linker. Therefore T406 remains PARTIAL and not a network PASS; the
Litterkeep app was not connected.

The machine-readable matrix is in `docs/acceptance.tsv`. The G12 status is not
inflated: 44 G12 checks have PASS, T23 has NOT RUN, T25 has BLOCKED. A separate
G17 T28 was added to the same matrix and does not change the G12 assessment.

The G17 vacation acceptance used a separate Linux Store
`data/g17-sieve-vacation-rfc45`. An independent client installed an active
vacation script through ManageSieve, transferred three original messages over
SMTP and checked after the restart through IMAP that all three remained in the
Bob INBOX. The Linux `queue-drain` transferred exactly one auto-reply to an
independent SMTP peer: the second replying address was suppressed by the
history, and the letter with a foreign To did not trigger a reply. The peer
checked `MAIL FROM:<>`, RCPT and Auto-Submitted/To/Subject. This is the
server-side protocol acceptance, not a check of the Litterkeep app and not
third-party MTA interoperability.

T82 checks the obsolete form of the SMTP source-route from RFC 5321 §4.1.2
separately for MAIL FROM and RCPT TO. An independent STARTTLS peer transferred
quoted local addresses with route elements, and an independent IMAP STARTTLS
peer confirmed both messages in the Bob INBOX. The check proves the local
delivery to the final mailbox; the external forwarding by the source-route is
not performed. This is not a check of the interaction with the Litterkeep app.

T83 checks IPv4 and the registered tagged IPv6 form in MAIL FROM and RCPT TO.
An independent STARTTLS client distinguishes a malformed literal (`501`) and a
syntactically correct but non-local address (`553` for the sender and `550` for
the recipient); this confirms the passage of the parser without weakening the
local routing or enabling the relay. In the same runs the source-routed
delivery and the reading of an ordinary Bob letter via IMAP STARTTLS remain
working. The scenario: `tests/blackbox/smtp_mailbox_syntax.py`.

T98 checks RFC 5321 §4.2.2: unknown SMTP commands get 500, an argument of a
recognized DATA gets 501; NOOP after the refusals stays synchronized in the
same connection. The repeatable scenario:
`tests/blackbox/smtp_unknown_command.py`. The check by an independent raw-TCP
client, not the Litterkeep application.

The G17 outbound SMTP reply parser accepts a bare reply code and an empty reply
text according to RFC 5321 §4.2. The unit coverage checks the line formats; an
independent TCP peer ran the whole delivery transaction with empty greeting,
EHLO, MAIL, RCPT, DATA, completion and QUIT texts. This is not a test with
Litterkeep or an external MTA.

T100 checks RFC 2045 §6.7: the literal SP/TAB before the terminating `=` soft
break are preserved as the content of the `qp-segment`, and the
transport-padding before the hard CRLF is removed. Independent SMTP STARTTLS ->
IMAP STARTTLS BINARY.PEEK and ManageSieve STARTTLS CHECKSCRIPT confirmed the
exact octets and the acceptance of a correct MIME form. These are the tests of
an independent client, not Litterkeep.

T292 checks the RFC 5322 obs-qp in the domain-literal: the unit test covers the
obs-NO-WS-CTL ranges, the quoted/unquoted NUL/CR/LF; an independent imaplib
client places a test message with a quoted NUL through APPEND and reads the
ENVELOPE. The response uses the IMAP synchronizing literal; its 11 octets
contain the decoded host without the semantically invisible quoting backslash.
The initial check mistakenly counted the backslash as part of the address and
was fixed. This is one control character and one ENVELOPE path without
comments. An additional parser regression checks an escaped closer in an
address with a trailing comment. This is not a complete interoperability proof
of RFC 5322/9051.

## Clean G12 run

On a new container-local `/data` bootstrap created four accounts. The repeat
did not change the passwords, the PHC or the CA. The seed gave
`created=35 existing=0`, the repeat and the repeat after a process restart gave
`created=0 existing=35`. An independent Python client confirmed 35 fixture IDs
and the SHA-256 of eight decoded attachments.

After the Android sending an independent STARTTLS IMAP client with the full
login Bob found exactly one letter `G12-Litterkeep-UI`. After stopping the
writer `check` reported 5 mailboxes, 37 links, 36 referenced blobs, 0 orphans
and 0 pending deliveries. The final backup copied 63 files and 14,381,601
bytes; the restored copy passed the checker. The previous clean backup also
confirmed the identical SHA-256 of the secret file and the CA.

## Evidence layers

- `server-protocol`: Rust tests and independent Python wire clients.
- `client-integration`: a physical TECNO CH6i and the installed litterkeep.
- `manual-device`: UI observation without clearing the existing app data/cache.

Litterkeep indeed checked the TLS/CA, connected Alice, obtained the folder
catalogue and sent a plain message to Bob. The attachment UI was absent, and
the Bob setup did not complete, therefore the receiving and downloading of the
attachment by the application is not claimed.

## Not executed

T23 was not run because a separate third-party MTA was not configured. T25 is
blocked by the current client UI/second account setup, and not by the server
Python test. The raw local measurements are saved under `data/g12-clean` and
are not included in Git, because they contain the local PKI and runtime
artifacts.

## RFC 3461/3464 update, T412-T413

The old T385/T404 rows in `acceptance.tsv` are historical checkpoints. The
current state differs: the SMTP DSN negotiation is independently verified in
T405, and the Store and the failure serializer store and output a separate
recipient group for each eligible original RCPT. T412 checks two such groups
by a unit regression and the full Windows/Linux Rust gate. An independent
network scenario with several report groups has not been run yet; this is not a
check of the Litterkeep application. In T413 independent TCP peers confirmed
the forwarding of the MAIL/RCPT DSN parameters for one source recipient and
the Deferred multi-origin up to MAIL/RCPT. The RFC 6533 UTF-8 ORCPT is encoded
as 7-bit-safe unitext. The reaction to a peer without DSN, the downstream
SUCCESS/DELAY reports and the multi-origin forwarding policy remain incomplete.

## Subsystems of waves 1-6, T451-T462

T451-T462 record the subsystems added in waves 1-6 that had no matrix row before:
the registry and the offline admin CLI, the `server.conf` parser, PEM material and
TLS rotation, log policy and the lifecycle control commands, the hook protocol v1
with quarantine, DKIM signing, the incoming MX listener, outgoing MX routing,
IMAP QUOTA, IMAP METADATA, Sieve `imap4flags` with `fileinto :create`, and the
wave 6 decision not to advertise Sieve `variables`. The rows describe the wave 6
state: T453 and T454 became PASS in step 2, T462 is SUPERSEDED because step 4
advertises `variables` (T471), and the remaining rows are `PARTIAL`. The
behaviour of those rows was covered by unit and reactor tests and by the wave 6
gate, and the boundary that was not observed independently is named in
`evidence`.

## Operational readiness on a clean systemd host, T453-T454 and T463-T466

Step 2 of the operations plan closed the operational boundary on a clean Fedora
Linux 44 podman machine with systemd and a local CA, with four independent
Python clients recorded in `tests/blackbox/operations_tls_acceptance.py` (61
checks), `operations_abuse_acceptance.py` (36),
`operations_lifecycle_acceptance.py` (42) and
`operations_backup_acceptance.py` (46), 185 checks in total and 0 failures. T453
and T454 became PASS: rotation under four concurrent TLS probe threads with an
established SMTP TLS session kept the old certificate on the existing session
and served the new leaf to new handshakes, and the systemd unit started,
reloaded, restarted after SIGKILL and shut down gracefully with active SMTP,
IMAP and ManageSieve sessions. T463 records the public TLS front-end and the
anti-abuse policy (connection admission, per-IP session limits, connection rate
and failed-login blocks) plus 12 unit tests in `src/abuse_tests.rs`; T465
records the metrics exposition and the recommended alert thresholds, with the
Alertmanager deployment explicitly not part of the run; T466 records online
backup and restore of 303 message links with content verification. T464 stays
PARTIAL: the systemd lifecycle was verified, but an actual reboot was avoided
because the shared podman machine runs a foreign container, so autostart is
confirmed only by `systemctl enable`, `is-enabled` and the `multi-user.target`
wants symlink. The host was offline, so a local CA from
`tests/blackbox/operations_pki.py` was used and no public CA or third-party mail
client was involved. The deployment checklist is in
[`operations.md`](operations.md#deployment-checklist).

## IMAP4rev2 and UTF8=ONLY profiles, T467-T468

Step 3 of the operations plan added the two IMAP process profiles and their
network acceptance. The standard profile (the default, `imap_utf8_only = false`)
advertises `IMAP4rev1`, `IMAP4rev2` and `UTF8=ACCEPT`; `ENABLE IMAP4rev2`
switches the session to the rev2 semantics, where `CHECK` receives tagged BAD,
legacy `SEARCH` becomes `ESEARCH` with the mandatory `COUNT`, explicit `CHARSET`
is allowed, `SELECT`/`EXAMINE` of a non-NFC name add the `OLDNAME` extended data
item, `MOVE`/`UID MOVE` send untagged `* OK [COPYUID ...]` before `EXPUNGE`, and
`LIST` accepts the RFC 5258 multi-pattern mailbox list. The strict profile
(`imap_utf8_only = true`) advertises `IMAP4rev1` and `UTF8=ONLY` only and, after
authentication, answers `NO [CANNOT] ENABLE UTF8=ACCEPT required` to mailbox,
search and fetch commands until `ENABLE UTF8=ACCEPT`; a synchronizing APPEND
literal before `ENABLE` is refused without a continuation.

The live run of 2026-12-20 used the release binary built from the tree on the
shared Fedora Linux 44 podman machine and a local CA from
`tests/blackbox/operations_pki.py`: two `serve-starttls` listeners were started
on 127.0.0.1:25251/21143 and 127.0.0.1:25252/21144, each with its own data
directory and `server.conf` (`imap_utf8_only = false` and `true`), and
`tests/blackbox/imap_rev2_utf8_only_acceptance.py` ran with `--profile standard`
and `--profile utf8-only`. Both profiles passed. T467 and T468 stay PARTIAL: the
wire run confirms the listed profile steps, while OLDNAME for
CREATE/DELETE/RENAME/APPEND is not implemented, the deprecated rev1 responses
stay for dual-version compatibility, the strict profile gate starts after
authentication and no third-party IMAP client was tested. The profile matrix is
in [`imap-profile.md`](imap-profile.md#command-matrix-by-session-state).

## Sieve mailbox metadata, T469

Step 4 of the operations plan added the RFC 5490 `mboxmetadata` capability to the
internal Sieve profile and the ManageSieve advertisement. The `metadata` test
takes optional match type and comparator, the mailbox, the annotation name and
the key list; the default is `:is` with `i;ascii-casemap`, and a successful
`:matches` updates the RFC 5229 captures. `metadataexists` is true only when
every listed annotation exists. Both tests read the Store folder catalog and
durable metadata through the typed `MailboxQueries` port, reject unsafe mailbox
and annotation values, and expand RFC 5229 variables when the script requires
`variables`. Entry names follow the shared RFC 5464 contract (`/private/` or
`/shared/`, no wildcards) in `src/metadata_entry.rs`. The advertised `SIEVE`
capability is now
`fileinto subaddress envelope copy vacation vacation-seconds imap4flags mailbox mboxmetadata`.

The 2026-12-20 gate ran `cargo fmt --check`, strict
`cargo clippy --locked --all-targets -- -D warnings` and the full library suite
on Windows Rust 1.97.0: 1331 passed, 4 ignored. T469 stays PARTIAL: the parser,
validation, bounded execution and the Store delivery are covered by tests, while an independent
ManageSieve wire run of a metadata script, a third-party client and the
`servermetadata` capability of RFC 5490 were not exercised.

## Sieve special-use, T470

Step 4 of the operations plan added the RFC 8579 `special-use` capability to the
internal Sieve profile and the ManageSieve advertisement. `specialuse_exists`
accepts an optional mailbox and a list of use-attr attributes: with a mailbox it
is true only when that mailbox carries all listed attributes, without a mailbox
it is true only when every listed attribute belongs to at least one account
mailbox. `fileinto :specialuse` resolves the attribute through the typed Store
folder catalog, must use the positional default mailbox when it carries the
attribute, otherwise uses the first catalog mailbox carrying it, and after a
fallback assigns the attribute to the mailbox created by `:create` when the
attribute is one of the typed values. Constant attribute literals are checked
on upload, and a template substituted under `variables` is checked at runtime.
The advertised `SIEVE` capability is now
`fileinto subaddress envelope copy vacation vacation-seconds imap4flags mailbox mboxmetadata special-use`.

Covered by `src/sieve/special_use_tests.rs` (5 tests),
`src/store/sieve_special_use_tests.rs` (4 tests through the real delivery path),
the updated ManageSieve capability test and the affected parser suite. The
2026-12-20 gate ran `cargo fmt --check`, strict
`cargo clippy --locked --all-targets -- -D warnings` and the full library suite
on Windows Rust 1.97.0: 1340 passed, 4 ignored. T470 stays PARTIAL: the
plan-level fallback field is covered, while a Sieve-created folder with a known
attribute cannot be reached through the public Store because default accounts
recreate the five special-use folders; the Store `create_special_folder` path
is covered by existing Store tests. An independent ManageSieve wire run of a
special-use script and a third-party client were not exercised; the blackbox
Python capability expectations were updated but not executed.

## Sieve variables and encoded-character, T471

Step 4 of the operations plan completed the byte-exact RFC 5229 `variables`
profile and the RFC 5228 `encoded-character` decoding and advertised both in
ManageSieve. The per-script `VariableStore` stores and expands octets without a
lossy UTF-8 roundtrip: `set` validates the constant name, expands the current
values once, applies the six modifiers in the RFC precedence and stores the
result; `:length` and value truncation count a valid UTF-8 scalar value as one
character and each invalid octet as one character. Unknown names and unavailable
capture indexes expand to an empty string, malformed references stay literal,
and an unsupported namespace is rejected at script load; a decimal capture
reference that overflows the machine index type is rejected at load. Conditions
and actions re-validate the expanded mailbox, redirect, MIME and selector
values; strict
UTF-8 is required only at textual runtime boundaries such as mailboxes,
addresses, header and annotation names and the `vacation` subject and sender,
while `set`, the `vacation` reason and handle, matcher keys and
`encoded-character` strings keep arbitrary octets. The hex and Unicode decoding runs after the
quoted escape and dot-unstuffing and before the variable expansion; a decoded
non-UTF-8 value for a text-only field is a parse error. The
advertised `SIEVE` capability is now
`fileinto subaddress envelope copy vacation vacation-seconds imap4flags mailbox mboxmetadata special-use variables encoded-character`.

Covered by `src/sieve/variables_tests.rs` (15 tests),
`src/sieve/execution_variables_tests.rs` (22 tests),
`src/sieve/execution_vacation_variables_tests.rs` (4 tests),
`src/sieve/encoded_character_tests.rs` (9 tests), the vacation suites, the
updated ManageSieve capability test and the blackbox Python capability
expectations. The 2026-12-20 gate ran `cargo fmt --check`, strict
`cargo clippy --locked --all-targets -- -D warnings` and the full library suite
on Windows Rust 1.97.0: 1347 passed, 4 ignored. T471 stays PARTIAL: an
independent ManageSieve wire run with a variables or encoded-character script
and raw octets, a third-party client and a formal RFC 5228 conformance corpus
were not exercised; the blackbox Python capability expectations were updated
but not executed.

## Sieve body, T472

Step 4 of the operations plan added the RFC 5173 `body` test to the internal
Sieve profile and the ManageSieve advertisement. The parser accepts the match
tags and the transform tags in any order with `:raw`, `:text` and `:content`
and rejects a repeated transform, an unknown tag and an empty content type
list. `:raw` searches the undecoded octets after the first empty line, found
without a strict CRLF header parser; `:text` is the `:content "text"` subset,
and `:content` filters the MIME parts by type or type/subtype with `variables`
expansion in keys, content types and comparator. Matches never cross a part
boundary; a multipart part is searched by prologue and epilogue, a
`message/rfc822` or `message/global` part by the nested header, and the other
leaves by the transfer-decoded bytes with UTF-8 conversion for `text/*` (a part
that cannot be decoded falls back to its bytes locally). Wildcards do not set
match variables. The MIME tree is cached per execution with the bounds of 16
levels and 256 parts; each execution has a scan budget of 8 message sizes
clamped to 16-256 MiB and 16 million shared glob steps, and exceeding it ends
the script with `matcher-work-limit` and an implicit keep. The advertised
`SIEVE` capability is now
`fileinto subaddress envelope copy vacation vacation-seconds imap4flags mailbox mboxmetadata special-use variables encoded-character body`.

Covered by `src/sieve/body_tests.rs` (10 tests), the parser tests
`body_requires_capability_and_valid_transform_tags` and
`body_validates_variable_namespaces_and_dynamic_comparator`, the shared glob
budget test in `src/sieve/matching.rs`, the Store delivery test in
`src/store/sieve_body_tests.rs`, the updated ManageSieve capability test and
the blackbox Python capability expectations. The 2026-12-20 gate ran
`cargo fmt --check`, strict
`cargo clippy --locked --all-targets -- -D warnings` and the full library suite
on Windows Rust 1.97.0: 1361 passed, 4 ignored. T472 stays PARTIAL: an
independent ManageSieve wire run with a body script, a third-party client and a
formal RFC 5173 conformance corpus were not exercised; the blackbox Python
capability

## Sieve reject and ereject, T473

Step 4 of the operations plan added the RFC 5429 `reject` and `ereject` actions
to the internal Sieve profile and the ManageSieve advertisement. Both actions
take one string reason, have no tagged arguments and require the capability of
the same name. A literal reason must be valid UTF-8 unless `variables` is
required and the reason contains a template; the expanded reason is checked for
UTF-8 at execution time. A script may contain at most one reject or ereject
action, checked at load, and neither is allowed with `vacation`; a second
refusal in a constructed AST returns `reject-limit`. Executing a refusal cancels
the implicit keep and all delivery actions; `set` and `stop` keep their usual
order.

When every recipient refuses and every reason is protocol-eligible, the Store
writes nothing and SMTP returns 550 with the enhanced status 5.7.1 on every line;
a CRLF-separated reason becomes a multiline RFC 5321 reply. `ereject` replaces a
non-ASCII reason with the ASCII fallback `message refused by recipient policy`
for the SMTP refusal. A partial multi-recipient refusal or a non-ASCII `reject`
reason accepts the message and publishes a failure DSN to the reverse-path with
the reason and `Action: failed`, `Status: 5.7.1`; an empty reverse-path and a
NOTIFY policy without FAILURE suppress it, and a DSN publication error without
an accepted message returns an error instead of a silent SMTP success. The
advertised `SIEVE` capability is now
`fileinto subaddress envelope copy vacation vacation-seconds imap4flags mailbox mboxmetadata special-use variables encoded-character body reject ereject`.

Covered by `src/sieve/reject_tests.rs` (7 tests), `src/store/sieve_reject_tests.rs`
(4 tests), `src/storage_worker/reject_reply_tests.rs` (5 tests),
`src/storage_worker/sieve_reject_tests.rs` (5 tests), the Linux reactor test
`src/reactor/smtp_hook_tests.rs` (2 tests) and the updated ManageSieve capability
test and blackbox Python capability expectations. The 2026-12-20 gate ran
`cargo fmt --check` and strict `cargo clippy --locked --all-targets -- -D warnings`
on Windows and in the Linux container; the full library suite on Windows Rust
1.97.0 passed 1382 tests with 4 ignored, and the Linux container ran the two
smtp_hook tests. T473 stays PARTIAL: an independent ManageSieve wire run with
reject or ereject scripts, an SMTP refusal acceptance with a third-party client
and a formal RFC 5429 conformance corpus were not exercised; the blackbox Python
capability expectations were updated but not executed; the RFC 5429 semantic MDN
fallback and UTF-8 SMTP response negotiation are not implemented, a rejection
DSN is a failure DSN.

## Sieve mailboxid, T474

Step 4 of the operations plan added the RFC 9042 `mailboxid` extension to the
internal Sieve profile and the ManageSieve advertisement. The server generates
the RFC 8474 MAILBOXID of a folder from the account and the stable numeric folder
ID (`M` + hex(account bytes) + `_` + decimal folder ID), so the value survives a
rename, is not reused after a delete and differs between accounts without a new
folder journal field. `fileinto :mailboxid` delivers to the mailbox with the
matching ID and falls back to the positional mailbox when no mailbox matches;
with `:create` the fallback creates the positional mailbox with a new
server-generated ID, while a matched ID ignores `:create`. `mailboxidexists`
requires every listed ID to belong to an existing folder of the account.
Combining `:mailboxid` and `:specialuse` is rejected on upload, constant objectid
literals are validated on upload and variable templates are validated at
execution time. The offline command `mailbox-ids <data-dir> <account>` prints the
folder names and their MAILBOXIDs as TSV. The advertised `SIEVE` capability is now
`fileinto subaddress envelope copy vacation vacation-seconds imap4flags mailbox mboxmetadata special-use variables encoded-character body reject ereject mailboxid`.

Covered by `src/mailbox_id_tests.rs` (2 tests), `src/sieve/mailbox_id_tests.rs`
(3 tests), `src/store/sieve_mailbox_id_tests.rs` (2 tests), the CLI test in
`src/main_mailbox.rs` (1 test), the updated ManageSieve capability test and the
blackbox Python capability expectations. The 2026-12-20 gate ran
`cargo fmt --check`, strict `cargo clippy --locked --all-targets -- -D warnings`
and the full library suite on Windows Rust 1.97.0: 1389 passed, 4 ignored; the
binary tests passed 2 tests. T474 stays PARTIAL: IMAP OBJECTID (RFC 8474) is not
implemented or advertised, so a client cannot retrieve MAILBOXID over IMAP; an
independent ManageSieve wire run with a mailboxid script, a live offline
`mailbox-ids` run and a third-party client were not exercised; the blackbox
Python capability expectations were updated but not executed.

## Webmail Roundcube, T475

Step 5 of the operations plan added Roundcube as a separate compose service
(`deploy/roundcube/`) against the native server: IMAP on 143 by STARTTLS, SMTP
submission on 25 by STARTTLS and ManageSieve on 4190 by STARTTLS, all with peer
and name verification against the CA mounted at `/run/litterkeep/ca.pem`. The
image is `roundcube/roundcubemail:1.7.7-apache`, the SQLite database lives in
the volume `roundcube-db`, the HTTP port is bound to loopback by default, the
service has `restart: unless-stopped` and `compose.same-host.yaml` maps
`MAIL_HOST` to `host-gateway`. The compose files were checked with
`podman-compose` 1.6.0 on podman 6.2.0-rc1 (required-variable syntax, restart
policy in `podman inspect`, `extra_hosts` as `--add-host`). The live run of
2026-12-20 started both services with `podman-compose up -d` and ran
`tests/blackbox/roundcube_webmail_acceptance.py`: `webmail: passed=47 failed=0`. The
checks cover the login form and cookies, the mail task environment, the AJAX
list against IMAP EXISTS and UID, view and framed preview, compose and send
with Cyrillic verified by an independent IMAP reader and a copy in Sent, the
ManageSieve filters page and the IMAP LIST special-use flags.

Two findings were recorded. The server refuses high-bit body octets without
`BODY=8BITMIME` (RFC 6152) with `552 5.3.4 message too large`, so Roundcube
1.7.7, which sends 8bit without that MAIL parameter, is configured with
`force_7bit = true` in `roundcube.inc.php`; the server behaviour stays as
covered by `tests/blackbox/smtp_size_declaration.py`. Roundcube lists
subscribed folders. On the T475 stand `Sent` was subscribed, so Roundcube showed
INBOX and Sent; the remaining folders appear after subscription in Settings >
Folders. Account creation itself starts with an empty subscription list
(confirmed on a fresh stand in T477: `LSUB` and `LIST (SUBSCRIBED)` returned no
entries for alice, bob and qa). The server returns all account folders with
special-use flags on `LIST "" "*"`, adds `\Subscribed` only to subscribed
folders on `LIST "" "*" RETURN (SUBSCRIBED)`, and `LIST (SUBSCRIBED)` and `LSUB`
return only subscribed folders.

Not verified: a public CA-issued certificate, a TLS reverse proxy and remote
browser access, attachment upload and download through Roundcube, backup and
restore of the `roundcube-db` volume, saving or activating a Sieve script
through the Roundcube ManageSieve plugin, and Docker Compose (only podman-compose
was exercised).

## Client compatibility, T476

In the T476 run the only third-party mail client exercised against the server
was the Roundcube 1.7.7 webmail from T475, which drives IMAP, SMTP submission
and ManageSieve filters through the PHP libraries it uses, including PEAR
Net_IMAP and Net_SMTP. The earlier TECNO CH6i run used the project's own Android
client (clean G12 run) and is not third-party compatibility evidence.
Thunderbird 162.0 was installed on the Windows workstation, but the T476 run did
not exercise it: a Thunderbird session was already open on the workstation, and
an attempt without `-no-remote` ended without initialising a separate profile.
Thunderbird 162.0 IMAP compatibility was later verified in an isolated profile
in T477 (see below). Third-party mobile clients were not tested because no
Android device was attached. No client discrepancy beyond the two T475 findings
was found. T476 stays PARTIAL because third-party mobile clients remain
unverified.

## Thunderbird client compatibility, T477

Thunderbird 162.0 (Windows release build 20261203224436) was exercised against
the Linux release server built from the current HEAD over STARTTLS, in an
isolated temporary profile started with `-no-remote -headless -profile`. The
script `tests/blackbox/thunderbird_acceptance.py` seeds a message with a
Cyrillic subject and body over SMTP, confirms it over IMAP with an independent
reader, initialises the profile, imports the test CA into `cert9.db` through the
NSS API of the installed Thunderbird, writes SDR-encrypted logins for
`imap://127.0.0.1` and `smtp://127.0.0.1` into `logins.json` and starts
Thunderbird with IMAP and SMTP protocol logging. The live run of 2026-12-20
finished with `thunderbird: passed=22 failed=0`.

The protocol log shows STARTTLS, AUTHENTICATE PLAIN, `ID ("name" "Thunderbird"
"version" "162.0")`, `ENABLE UTF8=ACCEPT`, `LIST (SUBSCRIBED) "" "*" RETURN
(SPECIAL-USE)`, `SELECT "INBOX"`, `UID FETCH 1:* (FLAGS)`, UID FETCH of
`BODY.PEEK[HEADER.FIELDS (...)]` and `BODY.PEEK[]`, and `NAMESPACE`; all tagged
responses were OK (BAD=0, NO=0). The local mbox `ImapMail/127.0.0.1/INBOX`
contains the seeded subject and body, and `INBOX.msf` contains the subject. The
fresh account had no subscriptions (`LSUB` and `LIST (SUBSCRIBED)` returned no
entries for alice, bob and qa); Thunderbird accepted the empty list without
errors.

Not verified: Thunderbird SMTP submission, the ManageSieve add-on, UI actions
(flags, move, delete, search), attachments and third-party mobile clients. T476
stays PARTIAL for mobile clients.

---

[Documentation navigation](README.md) · [Project status](../STATUS.md) · [README](../README.md)
