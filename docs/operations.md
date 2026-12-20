# Operations

Day-to-day operation of a running server: configuration, anti-abuse policy,
control commands, metrics and alerts, TLS rotation, structured logs, backup and
restore, and deployment as systemd units. Every claim below names the check that
confirmed it. The operational acceptance run of 2026-12-20 used a clean
`Fedora Linux 44` podman machine with systemd and a local test CA; earlier wire
runs used `docker.io/library/rust:1.97-bookworm`.

## Configuration file

Most runtime settings come from `server.conf` inside the data directory; the
environment variable `LITTERKEEP_CONFIG` points to another file. A missing file
is not an error and keeps the defaults. Format: one `key = value` per line, `#`
comments, no sections. An unknown key, a duplicate key or a line without `=` is
rejected as a whole, so a typo never becomes a silent default. The file is
limited to 64 KiB and must be UTF-8. Values are single words; paths are absolute
or relative to the data directory.

| Key | Default | Meaning |
|---|---:|---|
| `max_message_size` | 25 MiB | SMTP DATA, IMAP literal and APPEND limit; at most 1 GiB and never above `blob_quota` |
| `blob_quota` | 25 MiB | Immutable blob budget of the data directory |
| `default_account_quota` | 0 | Mailbox quota for accounts without an explicit quota; 0 means no quota |
| `dkim_key`, `dkim_selector`, `dkim_domain` | unset | DKIM signing; the three keys are given together only |
| `hook_socket`, `hook_timeout_ms` | unset, 5000 | Filter socket and exchange timeout in ms, 1..60000; `hook_timeout_ms` requires `hook_socket` |
| `tls_certificate`, `tls_key` | unset | Listener and rotation material, PEM or DER; both keys together |
| `log_file` | stderr | Log file path |
| `log_level` | `info` | `error`, `warn`, `info` or `debug` |
| `log_max_size` | 16 MiB | Rotation threshold |
| `log_keep` | 5 | Kept generations, 1..100 |
| `max_sessions` | 256 | Concurrent client sessions, 1..65536 |
| `max_sessions_per_ip` | 64 | Concurrent sessions from one address, 1..65536 |
| `connection_rate_limit` | 120 | Connection attempts per address inside one window, 1..1000000 |
| `connection_rate_window_seconds` | 60 | Connection rate window, 1..86400 |
| `auth_failure_limit` | 10 | Failed logins per address inside one window before a block, 1..10000 |
| `auth_failure_window_seconds` | 300 | Failure counting window, 1..86400 |
| `auth_block_seconds` | 300 | Authentication block duration, 1..604800 |

Byte sizes accept an optional binary suffix `k`, `m` or `g` (case does not
matter). Zero is rejected for `blob_quota`, and an inconsistent pair such as
`max_message_size` above `blob_quota` is rejected at start-up. Every anti-abuse
value is validated the same way: zero and values above the cap are rejected.

## Anti-abuse policy

The reactor applies connection admission and a failed-login block to every
client address on the SMTP, IMAP, POP3 and ManageSieve listeners. Control socket
connections and the separate POPPASSD service are not counted.

Admission runs before a protocol greeting is sent:

- The address table holds at most 131072 peers. Idle entries are pruned first;
  when the table is still full a new address is refused with reason
  `tracking_limit`.
- Each address may make `connection_rate_limit` connection attempts in a fixed
  window of `connection_rate_window_seconds`; further attempts are refused with
  reason `connection_rate`. The attempt is counted before the session limits are
  checked, so an attempt later refused by `max_sessions` or `max_sessions_per_ip`
  still consumes the rate budget.
- At most `max_sessions` sessions may be active across all listeners; a refusal
  uses reason `max_sessions`.
- At most `max_sessions_per_ip` sessions may be active from one address; a
  refusal uses reason `max_sessions_per_ip`.

A refused connection is closed immediately without a greeting. The permit of an
accepted session is released when the session ends.

Failed logins from one address are counted inside `auth_failure_window_seconds`.
Reaching `auth_failure_limit` blocks authentication from that address for
`auth_block_seconds` and clears the failure window. A blocked address can still
open connections and use non-authentication commands, but every login attempt is
answered with the protocol temporary-unavailable text:
`454 4.7.0 authentication temporarily unavailable` for SMTP,
`NO authentication temporarily unavailable` for IMAP,
`-ERR authentication temporarily unavailable` for POP3 and
`NO "authentication temporarily unavailable"` (quoted on the wire) for
ManageSieve. Attempts during a block are not counted as new
failures and do not extend the block. A successful login clears the failure
window but does not lift an active block.

Verified by `tests/blackbox/operations_abuse_acceptance.py` on the clean host (36
checks, 0 failures) while restarting the systemd unit with three configurations:

- `auth_failure_limit = 3`, `auth_block_seconds = 6`: three SMTP failures gave
  535 each, then `auth_failures_total` grew by 3, `auth_blocks_total` by 1 and
  `auth_blocked_ips` became 1; SMTP AUTH, IMAP LOGIN and POP3 PASS were refused
  with the temporary-unavailable text; attempts during the block added no
  failures; after expiry AUTH succeeded, `auth_blocked_ips` returned to 0 and
  the block counter stayed 1.
- `max_sessions = 4`, `max_sessions_per_ip = 2`: the second session from
  127.0.0.1 was accepted and the third was closed without a greeting with
  `max_sessions_per_ip` +1; sessions from 127.0.0.2 and 127.0.0.3 filled the
  global limit and the next one was closed with `max_sessions` +1; the active
  gauge was 4, a release allowed a replacement and the accepted total grew by 5.
- `connection_rate_limit = 5`, `connection_rate_window_seconds = 5`: five
  sessions from 127.0.0.5 were accepted, the sixth was closed with
  `connection_rate` +1, and after the window a new connection was accepted, for
  an accepted total of 6.

Unit coverage: `src/abuse_tests.rs` (12 tests) covers defaults, range checks,
all four rejection reasons including the tracking cap, block expiry, window
reset and `server.conf` parsing. The default policy was also active during
`operations_tls_acceptance.py`.

## Accounts, domains and aliases

The registry lives in `<data-dir>/registry/` and is edited by the offline
commands `user`, `domain` and `alias`. They do not open the Store and do not use
the control socket, so the server must be stopped while they run: a running
process keeps its own snapshot of the registry. Every command prints one line
per record or `... ok ...`.

### Registry model

- A domain is `owned` (mail is accepted for it) or `peer` (outgoing route
  target). At least one owned domain must exist. The first owned domain becomes
  the primary domain; `--primary` demotes the others.
- With an empty registry the server uses a built-in test profile: owned `test`,
  `litterkeep.test` and `xn--bcher-kva.test` with the primary `litterkeep.test`,
  and the peer `peer.test`. The first explicit domain replaces this built-in
  profile completely, both in memory and after a restart.
- An account is identified by its full address, and the record key is the full
  address as well. `user add` accepts an owned domain only. The password is read
  from the first line of `--password-file` and never appears in argv or stdout.
  `--quota` sets `quota_bytes`; zero means the default quota from `server.conf`.
- `--must-change` sets `must_change_password`: protocol login is refused until
  the password is changed with `user passwd` (which clears the flag) or through
  POPPASSD.
- `user delete` removes the credentials and the registry record; the mailbox
  stays on disk.
- `--catch-all <address>` on `domain add` routes unknown local recipients of the
  domain to a mailbox inside the same domain.
- An alias is allowed only between owned domains, cannot point to itself and
  cannot duplicate an existing account or another alias. An alias is a
  recipient resolution target, not a login. Resolution order: exact enabled
  account, alias, catch-all, then the legacy short key (any domain while the
  registry has no accounts, otherwise the primary domain only). Alias chains are
  followed up to 8 hops.
- `domain remove` refuses the last owned domain, a domain that still has
  accounts and a domain that still has aliases.

A live run of 2026-12-20 (`tests/blackbox/registry_cli_acceptance.py`) observed
the CLI and a running server: the listings and `check` matched the records on
disk, a `must_change_password` account was refused at IMAP login, a message to
an alias was delivered to the target mailbox, a second Store writer was refused,
and a `user add` issued while the server was running stayed invisible to the
running snapshot until the restart.

Commands:

```
litterkeep-server user add <address> --data-dir <d> --password-file <path> [--quota <bytes>] [--must-change]
litterkeep-server user list --data-dir <d>
litterkeep-server user delete <address> --data-dir <d>
litterkeep-server user passwd <address> --data-dir <d> --password-file <path>
litterkeep-server user enable|disable <address> --data-dir <d>
litterkeep-server user quota <address> <bytes> --data-dir <d>
litterkeep-server domain add <name> --data-dir <d> [--primary] [--peer] [--catch-all <address>]
litterkeep-server domain list --data-dir <d>
litterkeep-server domain remove <name> --data-dir <d>
litterkeep-server alias add <address> <target> --data-dir <d>
litterkeep-server alias list --data-dir <d>
litterkeep-server alias remove <address> --data-dir <d>
```

Verified by `src/admin_tests.rs` on a real data directory: built-in profile
replacement, primary demotion, the quota limit (`StorageFull` before
publication), the must-change login block, the alias rules and persistence
across a restart.
## Control socket

The reactor owns a Unix-domain control socket. The CLI reaches it through
`litterkeep-server runtime <command> --data-dir <data-dir>`. The socket carries
no mail data and no secrets; it exposes lifecycle state only.

| Command | Answer | Notes |
|---|---|---|
| `stats` | `STATS ...` | Lifecycle counters |
| `tasks`, `resources` | one line per record | Resource values are never rendered |
| `inspect <task-id>`, `cancel <task-id>` | `TASK ...`, `CANCEL accepted` | Task id is `slot:generation` |
| `health` | `HEALTH ok sessions=<n> tls=<plain\|implicit\|starttls>` | Readiness without internals |
| `metrics` | Prometheus text | Only counters the reactor really keeps |
| `tls-reload` | `TLS reload ok` or `ERROR ...` | New material applies to new sessions |
| `shutdown` | `SHUTDOWN accepted` | Graceful stop, then the process exits |
| `backup <backup-dir>` | `BACKUP ok files=<n> bytes=<n> ...` | Online copy, see below |

A control answer is always written before the process exits: on shutdown the
reactor flushes pending control responses, so `runtime shutdown` prints
`SHUTDOWN accepted` and only then the process ends. An empty answer is treated
by the CLI as a failure.

The socket itself is created in the process temporary directory as
`$TMPDIR/litterkeep-control-<pid>.sock` with mode 0600; `<data-dir>/runtime.control`
(mode 0600) stores its path. The main systemd unit therefore does not set
`PrivateTmp=`: with a private `/tmp` the CLI cannot reach the socket and every
command fails with `runtime control connection error`. The unit uses
`ReadWritePaths=/var/lib/litterkeep /tmp` instead.

Verified: earlier `health` printed `HEALTH ok sessions=0 tls=plain`, `metrics`
printed the Prometheus exposition, `shutdown` printed `SHUTDOWN accepted` and the
process exited with code 0. On the systemd host of 2026-12-20 `health` printed
`HEALTH ok sessions=0 tls=starttls`, and `tls-reload`, `shutdown`, `backup` and
`metrics` were exercised through the same socket from `ExecReload`, `ExecStop`
and the acceptance scripts.

## Metrics and alerts

`runtime metrics` returns Prometheus text exposition through the control socket;
there is no network HTTP endpoint. Expected collection is a local timer that runs
the CLI as root and writes the output for a node exporter textfile collector, or
an equivalent local probe. Every series carries `# HELP` and `# TYPE` lines; the
live run checked this shape and the presence of the expected series names,
including all four rejection labels.

| Metric | Type | Meaning |
|---|---|---|
| `litterkeep_uptime_seconds` | gauge | Seconds since the reactor started serving (fractional) |
| `litterkeep_sessions_active` | gauge | Client sessions currently owned by the reactor |
| `litterkeep_sessions_limit` | gauge | Configured `max_sessions` |
| `litterkeep_connections_accepted_total` | counter | Accepted client connections |
| `litterkeep_connection_rejections_total{reason}` | counter | Rejections by `max_sessions`, `max_sessions_per_ip`, `connection_rate`, `tracking_limit` |
| `litterkeep_auth_failures_total` | counter | Failed authentication attempts |
| `litterkeep_auth_blocks_total` | counter | Authentication blocks started |
| `litterkeep_auth_blocked_ips` | gauge | Peer addresses blocked at scrape time |
| `litterkeep_tasks{state}` | gauge | Tasks by `ready`, `waiting`, `cancelling`, `completed`, `failed` |
| `litterkeep_resources{state}` | gauge | Resources by `available`, `leased`, `quarantined`, `closed` |
| `litterkeep_ready_queue_depth` | gauge | Ready tasks waiting for a resource |
| `litterkeep_wait_registrations` | gauge | Versioned waits currently registered |
| `litterkeep_tracked_events` | gauge | Events retained for wakeup generations |

Suggested starting thresholds, to tune for the workload. The server does not
enforce them and an Alertmanager deployment is not part of the recorded run:

| Signal | Warning | Critical | Meaning |
|---|---|---|---|
| `sessions_active / sessions_limit` | > 0.8 for 5m | > 0.95 for 1m | Session capacity is being exhausted |
| `increase(connection_rejections_total{reason="max_sessions"}[5m])` | > 0 | > 100 | Global limit reached; raise capacity or stop abuse |
| `increase(connection_rejections_total{reason="max_sessions_per_ip"}[5m])` | > 0 | > 100 | One address holds too many sessions |
| `increase(connection_rejections_total{reason="connection_rate"}[5m])` | > 0 | > 100 | Connection flood from one address |
| `increase(connection_rejections_total{reason="tracking_limit"}[5m])` | > 0 | sustained | Address table is full; distributed source or idle churn |
| `increase(auth_failures_total[5m])` | > 20 | > 100 | Password guessing or a broken client |
| `increase(auth_blocks_total[5m])` | > 0 | > 5 | Blocks are starting |
| `auth_blocked_ips` | > 0 for 5m | > 10 | Many addresses blocked at once |
| `runtime health` probe or unit state | 1 failed probe | 3 consecutive failures | Process down or not answering |
| `increase(tasks{state="failed"}[15m])` | > 0 | > 10 | Reactor task failures |
| `ready_queue_depth` | > 0 for 15m | > 100 for 5m | Resource starvation |
| `wait_registrations` | > 0 for 15m | unbounded growth | Stale waits |

Disk space, TLS certificate expiry and host load are not part of `metrics` and
must be monitored separately. The live acceptance run verified the exposition
shape, the expected series names including all four rejection labels,
`sessions_limit` = 64, the accepted connections counter, the auth failure counter
and the absence of blocks after a successful login
(`tests/blackbox/operations_tls_acceptance.py`), and the live rejection, block
and active-session counters in each anti-abuse phase; `tracking_limit` is
unit-tested only and appears as a zero-valued series.

## TLS material and rotation

`server.conf` accepts `tls_certificate` and `tls_key` only together. Both PEM
and DER are accepted; a PEM chain keeps every certificate in order and the key
is selected by its block label. The paths are registered for rotation, so every
start-up mode keeps hot reload.

Rotation without a restart:

1. Replace the certificate and key files in place.
2. Run `litterkeep-server runtime tls-reload --data-dir <data-dir>`.
3. New sessions use the new material; established sessions keep theirs.

Verified: a listener without TLS material answers
`ERROR tls reload failed: tls material paths are not configured`. On a STARTTLS
listener the SHA-256 fingerprint of the served certificate changed from
`4b89b839...` to `88072b2d...` after `tls-reload`, without restarting.

Public TLS front-end verified on the clean host by
`tests/blackbox/operations_tls_acceptance.py` (61 checks, 0 failures) with the
standard Python `ssl` client in strict mode (`CERT_REQUIRED` and
`check_hostname`): SMTP 25, IMAP 143, POP3 110 and ManageSieve 4190 serve the
leaf from `/etc/litterkeep/tls/cert.pem`, and a wrong hostname is rejected by
the client. Before STARTTLS the SMTP EHLO hides `AUTH` and advertises
`STARTTLS`; after STARTTLS it advertises `AUTH PLAIN`. Inbound mail is accepted
without AUTH over TLS and over plaintext, authenticated submission accepts the
own address and refuses a spoofed sender with 550, a wrong password answers 535
and the correct one 235. POP3 STLS, ManageSieve STARTTLS with SASL PLAIN, IMAP
STARTTLS and the delivered bodies read back over IMAP passed in the same run.
The host is offline, so a local CA generated by
`tests/blackbox/operations_pki.py` was used instead of a public CA; no
third-party mail client was involved.

Rotation under load was verified on the same host by
`tests/blackbox/operations_lifecycle_acceptance.py`: with four concurrent TLS
probe threads and an established SMTP TLS session on leaf1, leaf2 was installed
and `runtime tls-reload` answered `TLS reload ok`. New handshakes observed
leaf2, while the established session answered NOOP 250 and kept the leaf1
fingerprint; 117 handshakes completed with 0 errors and the log recorded
`material reloaded for new sessions`. Leaf1 was then restored with a second
reload.

## Structured log

One JSON object per line, written by the process itself.

| Key | Meaning |
|---|---|
| `log_file` | Path to the log file; absolute or relative to the data directory. Without it, events go to stderr |
| `log_level` | `error`, `warn`, `info` (default) or `debug` |
| `log_max_size` | Rotation threshold, byte size with optional `k`, `m`, `g` suffix |
| `log_keep` | Generations kept, from 1 to 100, default 5 |

Line shape:

```json
{"ts":"2026-12-19T22:21:34Z","level":"info","component":"reactor","message":"listeners bound","smtp":"127.0.0.1:2527","imap":"none","pop3":"none","managesieve":"none"}
```

Rotation renames the current file to `<name>.1` and shifts older generations up
to `log_keep`; the oldest generation is removed. A logging failure never stops
mail service: the write error is dropped.

Verified: `log_file = logs/server.log` produced the events `listeners bound`,
`snapshot requested`, `snapshot completed`, `snapshot failed`,
`shutdown requested` and `shutdown completed`.

## Backup

Two ways to take the same consistent copy of the data directory:

| Command | When |
|---|---|
| `litterkeep-server backup --data-dir <data-dir> --output <backup-dir>` | Server stopped, or any time you accept taking the exclusive writer lock |
| `litterkeep-server runtime backup <backup-dir> --data-dir <data-dir>` | Server running; the copy is taken by the single Store owner |

Both skip `writer.lock` and `runtime.control`, refuse a destination inside the
source or an existing destination, copy without following symlinks, sync every
file and directory, and run `check` on the copy before answering. The lock file
that `check` creates in the copy is removed afterwards, so a backup contains
neither lock nor control file. The online form never blocks the reactor:
sessions keep being served while the owner copies, and only one backup runs at
a time.

Verified on the clean host of 2026-12-20 by
`tests/blackbox/operations_backup_acceptance.py` (46 checks, 0 failures): alice
held 3 earlier messages plus 250 appended messages of 12532 bytes and bob held
50 appended messages of 6384 bytes, giving 303 message links and 3517256 bytes
in the data directory. While the service kept serving, `runtime backup`
answered
`BACKUP ok files=324 bytes=3517319 referenced_blobs=303 orphan_blobs=0` in
0.01 s, the copy had no `runtime.control` or `writer.lock`, and a second backup
to the same destination answered
`ERROR backup failed: backup destination already exists`. After the snapshot a
new message was delivered to alice (253 -> 254 messages). The unit was stopped,
the old directory renamed aside, `restore` printed
`RESTORE ok mailboxes=2 message_links=303 referenced_blobs=303 orphan_blobs=0 pending_deliveries=0`,
`check` printed
`CHECK ok mailboxes=2 message_links=303 referenced_blobs=303 orphan_blobs=0 pending_deliveries=0`,
and after `chown -R litterkeep:litterkeep` the unit started. Over IMAP the restored
mailboxes had 253 and 50 messages with UIDVALIDITY 1, identical SHA-256 and
length for control UIDs 0, 123, 249 of alice and 0, 49 of bob, and the
post-backup message was absent.

## Restore

Restore is an explicit command, never an implicit overwrite:

1. Stop the server.
2. `litterkeep-server restore --backup <backup-dir> --data-dir <data-dir>`.
   The destination must be missing or empty; a non-empty destination is
   refused with `restore destination is not empty`.
3. The command copies the backup and runs `check` on the result, printing
   `RESTORE ok mailboxes=<n> message_links=<n> ...`.
4. If the command ran as root, give the restored tree to the service account:
   `chown -R litterkeep:litterkeep <data-dir>`. When `check` is run separately
   as root before the start, run the chown again afterwards: `check` creates
   `<data-dir>/writer.lock` as the invoking user, and a root-owned lock stops
   the `litterkeep` unit from opening the Store.
5. Start the server on the restored data directory.

Verified: the live online copy created from 303 message links passed `check`
with
`mailboxes=2 message_links=303 referenced_blobs=303 orphan_blobs=0 pending_deliveries=0`,
and the profile test `restore_rebuilds_a_working_store_from_a_backup` confirms
that UID and exact message bytes survive a full restore and that neither the
copy nor the restored directory keeps the verification lock.

## Maildir import and mailcow migration

Both import commands run with the server stopped: they open the Store as the
single writer, so a running listener is refused by the writer lock. Sieve is
never executed during an import: every message is appended to the folder it
came from.

### Maildir

```
litterkeep-server import-maildir --maildir <path> --account <address> --data-dir <data-dir> [--journal <id>] [--dry-run]
```

| Source | Result |
|---|---|
| `cur`, `new` of the root | `INBOX` |
| `.Name.Sub` directory with `cur` or `new` | folder `Name/Sub`, created with its parents when missing |
| `tmp` | ignored |
| info part `:2,DSRFT` | `\Draft`, `\Seen`, `\Answered`, `\Flagged`, `\Deleted` |
| any other info letter | counted as `unknown_flags`, not applied |
| file modification time | `INTERNALDATE` |
| message larger than `max_message_size` | counted as `oversize`, not imported |
| file starting with `CRYPTED` (mail_crypt) | counted as `encrypted`, not imported |
| file starting with `Dovecot-LZ4\r` (zlib_save=lz4) | counted as `compressed`, not imported |

Existing folders are matched without case, and `Archives` and `Spam` are
mapped to the standard `Archive` and `Junk`; the mapping is counted as
`renamed`. Every published message is recorded in
`<data-dir>/imports/<id>.journal` with its relative path, size and
modification time, so an interrupted run continues instead of duplicating
mail. `--dry-run` reads only the source: no Store, no Admin, nothing is
written to the data directory. Dovecot writes Maildir messages with LF line
endings; the importer replaces every bare LF with CRLF before appending, so
stored headers are canonical. The conversion covers every octet of the
message, including a body sent with the binary content transfer encoding, so
such binary payloads are not preserved byte for byte.

### mailcow

```
litterkeep-server import-mailcow --vmail <path> --data-dir <data-dir> [--aliases <tsv>] [--passwords-out <path>] [--quota <bytes>] [--dry-run]
```

The command expects `<vmail>/<domain>/<local>/Maildir` and, when present,
`<vmail>/<domain>/<local>/sieve`. The active Pigeonhole script is named by the
symlink `<vmail>/sieve/<address>.sieve` pointing into the script directory of
that account; a regular file in place of the symlink activates nothing. It
does not read the mailcow database: aliases come from a TSV export of the
`alias` table (`address<TAB>goto`, several targets separated by commas), and
quotas come from `--quota`.

1. Domains that the registry does not know are added as owned domains.
2. Accounts that do not exist are created with a generated temporary password
   and `must_change_password`. The passwords are written only to
   `--passwords-out`, a new file that is never overwritten, and never to argv
   or stdout. When at least one account would be created, `--passwords-out` is
   required: the command refuses before changing anything, so no account is
   left with a password nobody knows.
3. Aliases with a foreign or duplicate target are skipped and reported; they
   do not abort the migration.
4. Mail is imported per account with its own journal.
5. Sieve scripts are validated by the same parser as `PUTSCRIPT`; a script
   that does not parse is counted as `sieve_rejected`. The script named by the
   active symlink is activated when it was imported; a symlink inside the
   script directory activates the script named by its target file name.
   Scripts must use CRLF line endings.

A default mailcow installation stores message files encrypted (`mail_crypt`, a
file starts with `CRYPTED`) and compressed (`zlib_save = lz4`, a file starts
with `Dovecot-LZ4\r`). The importer does not decrypt or decompress them: such
files are counted in `encrypted` and `compressed` and skipped. Export a readable
Maildir with dovecot before the import and point `--vmail` at the export root:

```
doveadm -o plugin/mail_crypt_save_version=0 -o plugin/zlib_save= backup -u <address> maildir:<export>/<domain>/<local>
```

Both overrides are required: without `plugin/mail_crypt_save_version=0` the
exported files stay encrypted, and without `plugin/zlib_save=` they stay LZ4
compressed. Copy `<vmail>/<domain>/<local>/sieve` and the symlink
`<vmail>/sieve/<address>.sieve` into the export root with the same layout.

Not migrated: password hashes, dovecot indexes, mailcow SQL state and
per-account quotas other than `--quota`.

Verified by the library profile tests on Linux and Windows: folder mapping,
flag and `INTERNALDATE` projection from the file modification time, the
`oversize` skip against an explicit run limit, resume without duplicates,
dry-run without writes, Sieve import with rejection counting and active
script activation, mail_crypt and LZ4 storage detection, LF to CRLF
normalisation and the mailcow layout and alias export parsing. Live run of
2026-12-20 with mailcow dovecot 2.3.21.1-6 in podman
(`tests/blackbox/mailcow_import_acceptance.py`): dry-run over the default
encrypted store counted 2 `encrypted` files and 0 messages; after a dovecot
plaintext export the import created 1 account and 2 aliases, skipped 1 alias
with a target that is not a local account, imported 2 messages into INBOX and
Junk and activated the `mailcow` Sieve script; after `user passwd` the messages
were read over IMAP STARTTLS and the script was listed as active over
ManageSieve (verify phase, 8 checks). Not verified: a raw encrypted store
imported without a dovecot export, dovecot index conversion, binary payloads
preserved byte for byte, mailcow SQL state, password hashes, per-account
quotas other than `--quota` and other mailcow versions.

## POPPASSD

A separate service changes a password over a POP3-like dialogue. It does not
open the Store and does not take the writer lock, so it can run next to the
mail server as its own unit (`deploy/litterkeep-server-poppassd.service`).

```
litterkeep-server serve-poppassd-tls [address] [data-dir] <certificate.der> <key.der>
```

The default address is `127.0.0.1:1996`. Only implicit TLS exists: there is no
plaintext mode and no STARTTLS, and the greeting is sent after the handshake.

| Step | Command | Answer |
|---|---|---|
| 1 | `USER <login>` | `+OK send PASS` |
| 2 | `PASS <old password>` | `+OK send NEWPASS` |
| 3 | `NEWPASS <new password>` | `+OK password changed`, then the session closes |
| any | `QUIT` | `+OK bye` |

A second `PASS` after a successful login is accepted as the new password, so
the historical variant of the protocol works as well.

Rules:

- Only an account that exists in the registry and is enabled can change its
  password. An account with `must_change_password` passes the check, and the
  flag is cleared on success.
- A failed check answers `-ERR authentication failed` without disclosing
  whether the account exists. After three failures the session closes.
- The new password is 8 to 256 octets. A line is limited to 512 octets; NUL
  octets and non-UTF-8 lines are refused.
- The handshake timeout is 30 seconds, the session timeout is 60 seconds, and
  at most 16 connections are served at once.

Verified by unit tests: the whole dialogue, the failure limit, the bounds and
the rotation through the Admin layer against a real data directory. A live wire
run with an independent Python TLS client
(`tests/blackbox/poppassd_password_change.py`, 19 checks, matrix T450) covered
the full `USER`/`PASS`/`NEWPASS` change and the refusal rules. The systemd unit
was exercised on the clean host by `operations_lifecycle_acceptance.py`: the
unit is enabled and active, serves its implicit TLS certificate, answers
`+OK poppassd ready`, `+OK send PASS` and `+OK send NEWPASS`, restarts after
`SIGKILL` with a new PID and the same certificate, stops cleanly and leaves
IMAP working. Not verified: a third-party POPPASSD client.

## Incoming MX and MX routing

Two listeners accept mail from other MTAs:

```
litterkeep-server serve-mx [smtp-address] [data-dir]
litterkeep-server serve-mx-starttls [smtp-address] [data-dir] <certificate.der> <key.der>
```

`serve-mx` is plaintext, `0.0.0.0:25` by default, with the data directory
`runtime` by default. The MX listener does not advertise `AUTH`, answers
`AUTH PLAIN` with `502 5.5.1 authentication is not offered on this listener`,
accepts `MAIL` without authentication, accepts local recipients only (an unknown
recipient gets `550 5.1.1 unknown local recipient`) and never relays.

Outgoing delivery has two route policies:

- a fixed route (`serve-all-mail-outbound-starttls`,
  `serve-all-mail-outbound-tls-starttls`, `queue-drain <data-dir> <peer-address>`):
  one explicit numeric `IP:port`;
- MX routing (`serve-all-mail-outbound-mx-starttls`,
  `queue-drain <data-dir> --mx [limit]`): the recipient domain is resolved
  through the system resolver.

One process with both the incoming MX listener and the outbound MX scheduler:

```
litterkeep-server serve-all-mail-outbound-mx-starttls [smtp] [imap] [pop3] [sieve] [data-dir] <certificate.der> <key.der>
```

Defaults: SMTP `127.0.0.1:1587`, IMAP `1143`, POP3 `1110`, Sieve `4190`, data
directory `runtime`; the listeners are the standard STARTTLS ones.

MX resolver rules (`src/dns.rs`, `src/outbound_route.rs`):

- The resolver reads `/etc/resolv.conf`: `nameserver` lines with an optional
  port, `options timeout:N` (1..30) and `options attempts:N` (1..5); the default
  timeout is 5 seconds, 2 attempts, the UDP buffer is 4096 bytes.
- Queries go over UDP with a fallback to TCP on truncation; CNAME chains are
  followed up to 5 hops; MX records are sorted by preference; a null MX means
  "no routes"; when a domain has no MX records its A/AAAA addresses are used;
  the MX port is always 25.
- MX routes use plaintext SMTP (`Route::Plain`). The next MX host is tried only
  when the connection could not be established (refused, address not available,
  not found, permission denied); after the SMTP exchange has started the route
  is not switched.
- Connection pools are kept per route, at most 8; the oldest pool is evicted.

Covered by unit tests (`src/dns/tests.rs`, `src/outbound_route.rs`, the reactor
tests of the MX listener).

A live run of 2026-12-20 drove `serve-mx` from an independent client
(`tests/blackbox/mx_inbound_acceptance.py`): EHLO without `AUTH` and without
`STARTTLS`, `AUTH PLAIN` refused with `502`, a local recipient accepted, an
unknown local recipient and a foreign domain refused with `550`, `DATA`
accepted with `250`, and the delivered message read back over IMAP STARTTLS
after a process restart.

A second live run of 2026-12-20 drained a durable job with
`queue-drain <data-dir> --mx` against a local stub resolver
(`tests/blackbox/mx_stub_dns.py`, `nameserver 127.0.0.1:5353` in
`/etc/resolv.conf`) and a local stub MX (`tests/blackbox/smtp_sink.py` on
`127.0.0.2:25`): the resolver asked MX for the recipient domain, then A and
AAAA for the first exchange by preference, moved to the second exchange after
the connection was refused, and the sink stored exactly one message.
Delivery to the public internet and to a real remote MX was not verified.

## DKIM

With `dkim_key`, `dkim_selector` and `dkim_domain` in `server.conf`, every
outgoing message is signed before the delivery attempt: RSA-2048 PKCS#1 v1.5
SHA-256 with relaxed/relaxed canonicalisation over the `from`, `to`, `subject`,
`date`, `message-id`, `mime-version` and `content-type` headers, with the
`DKIM-Signature` header prepended to the message. The key is a PEM RSA private
key, PKCS#1 (`RSA PRIVATE KEY`) or PKCS#8 (`PRIVATE KEY`); a path is absolute or
relative to the data directory.

Two offline commands use the same key:

```
litterkeep-server dkim-record <key.pem> <selector> <domain>
litterkeep-server dkim-sign <key.pem> <selector> <domain> <message-file> <output-file>
```

`dkim-record` prints `<selector>._domainkey.<domain> TXT "v=DKIM1; k=rsa; p=<base64 public key>"`.
`dkim-sign` writes the signed message to `<output-file>` and prints
`DKIM sign ok selector=<selector> domain=<domain>`.

Verified by unit tests in `src/dkim/tests.rs`: key loading, the DNS record, the
header canonicalisation and the signature. A live run of 2026-12-20 delivered a
message through an active Sieve `redirect` to a local SMTP sink
(`tests/blackbox/smtp_sink.py`) and checked the received signature with an
independent verifier (`tests/blackbox/dkim_verify.py`, RFC 6376 relaxed/relaxed
and the public key from `dkim-record`): the signature is valid and a modified
body fails on `bh`. Key rotation and validation by a real receiving MTA were not
exercised.

## Hooks

A content filter is an external process listening on a Unix-domain socket.
`hook_socket` enables consultation; `hook_timeout_ms` bounds one exchange
(default 5000, range 1..60000). The server opens a new connection for each
consultation, reads a greeting frame and performs one request/response
exchange.

Wire protocol version 1:

- Frame header, 20 octets: magic `LKH1`, kind (1 request, 2 response, 3
  greeting), three zero octets (flags), payload length as u32 big-endian and a
  FNV-1a 64-bit checksum of the payload as u64 big-endian.
- Payload: `key: value` lines terminated by CRLF, an empty line, then the body.
  Field values are limited to 512 characters, duplicate fields are rejected.
- Greeting fields: `version: 1`. Request fields: `version`, `point`, `peer`,
  `helo`, `inbound`, `tls`, `authenticated`, `size`, and `mail_from` / `rcpt_to`
  when known. The body is sent for `data_end` and `outbound`; envelope points
  carry an empty body.
- Response fields: `verdict` (`accept`, `quarantine`, `reject`, `tempfail`), an
  optional `code` (default 550 for `reject`, 451 for `tempfail`) and an optional
  `reason`, sanitized to printable ASCII and at most 200 characters.

| Point | When | Effect |
|---|---|---|
| `connect` | session accept | `reject` and `tempfail` end the session accept path with an SMTP answer |
| `mail_from` | after `MAIL FROM` | `reject` and `tempfail` answer the SMTP command |
| `rcpt_to` | after `RCPT TO` | `reject` and `tempfail` answer the SMTP command |
| `data_end` | after the DATA terminator, before publication | `quarantine` stores the message in `Junk` without Sieve and without a success DSN |
| `outbound` | before an outgoing delivery attempt | `accept` or `quarantine` proceed, `reject` is permanent, `tempfail` defers |

`quarantine` is honored only at `data_end`; at other points it is normalized to
`accept`. An unavailable socket, a broken frame or a timeout fails closed:
`451 4.7.1 filter unavailable`. After 5 consecutive filter failures the circuit
opens for 60 seconds and consultations fail as unavailable without connecting.
On Windows the Unix-domain socket is unavailable, so every consultation reports
unavailable.

Verified by unit tests in `src/hooks/tests.rs` (frame codec, field parsing,
verdict normalisation, quarantine only at `data_end`, the failure breaker) and
by reactor tests of the SMTP answer strings. A live run of 2026-12-20 drove the
running server with an external filter process (`tests/blackbox/hook_filter.py`)
and an independent client (`tests/blackbox/hook_live_acceptance.py`): 15 checks
passed, covering `reject` and `tempfail` at `rcpt_to` and `data_end`, quarantine
into `Junk` at `data_end`, quarantine normalised to `accept` at `rcpt_to`,
`451 4.7.1 filter unavailable` for a broken filter and exactly 5 filter
connections before the circuit opened. Sieve non-execution during quarantine and
the `outbound` point were not exercised.
## systemd

`deploy/litterkeep-server.service` uses `Type=notify`; the process signals
readiness and stopping through `NOTIFY_SOCKET`. `ExecReload` calls
`runtime tls-reload` and `ExecStop` calls `runtime shutdown`, so rotation and
shutdown go through the same control socket as manual operation. OS signal
handling is not used: it would require `unsafe` or a new dependency, and both
are forbidden in this project.

Unit properties that matter in operation:

- `User=litterkeep`, `Group=litterkeep`, `StateDirectory=litterkeep`.
- `ExecStart` binds ports 25, 143, 110 and 4190, all below 1024. The unit grants
  only `CAP_NET_BIND_SERVICE` through `AmbientCapabilities=` and
  `CapabilityBoundingSet=`; no other capability is kept.
- `NoNewPrivileges=true`, `ProtectSystem=strict`, `ProtectHome=true` and
  `ReadWritePaths=/var/lib/litterkeep /tmp`. `PrivateTmp=true` is deliberately
  absent because the control socket path in `runtime.control` points into
  `/tmp` (see "Control socket").
- `Restart=on-failure`, `RestartSec=5` and `LimitNOFILE=65536`.
- `deploy/litterkeep-server-poppassd.service` is `Type=simple`, runs as the same
  account and has no control socket, so it keeps `PrivateTmp=true`; port 1996 is
  above 1024 and needs no capability.

Verified on the clean host of 2026-12-20 by
`tests/blackbox/operations_lifecycle_acceptance.py` (42 checks, 0 failures):
both units reported `is-enabled` = `enabled`; `systemctl start` reached `active`
and `runtime health` answered; `systemctl reload` exited 0 and logged
`material reloaded for new sessions`; `SIGKILL` of the main PID was followed by
a new PID in `active` state (51923 -> 51974 in that run); `runtime shutdown`
with an open SMTP transaction, a TLS SMTP connection, an IMAP session and a
ManageSieve session returned `SHUTDOWN accepted`, the unit became `inactive`
with `Result=success`, the log recorded `shutdown requested` and
`shutdown completed`, all four peers observed a closed socket, and
`systemctl start` brought the unit back; the POPPASSD unit served its implicit TLS dialogue,
survived `SIGKILL` with a new PID (52017 -> 52064) and stopped cleanly without
disturbing IMAP.

Not verified: an actual reboot of the host. The shared podman machine runs a
foreign container, so a reboot was avoided; autostart is confirmed by
`systemctl enable` and `is-enabled` and by the standard `multi-user.target`
wants symlink, not by a boot observation. A bare-metal host was not available;
the clean environment is a Fedora Linux 44 podman machine.

### Deployment checklist

This is the order executed on the clean podman machine before the four
acceptance runs. Run as root on Linux with systemd and use a CA-issued
certificate in production.

1. Install the binary, the service account and the directories.

```sh
install -m 0755 target/release/litterkeep-server /usr/local/bin/litterkeep-server
useradd --system --home-dir /var/lib/litterkeep --shell /sbin/nologin --user-group litterkeep
install -d -m 0755 /etc/litterkeep /etc/litterkeep/tls
install -d -m 0750 -o litterkeep -g litterkeep /var/lib/litterkeep
```

2. Install the CA, certificate chain and key. The certificate must cover every
   client-facing DNS name and IP in its SAN; the service needs read access to
   the key and clients need the issuing CA.

```sh
install -m 0644 -o root -g root ca.pem /etc/litterkeep/tls/ca.pem
install -m 0644 -o root -g litterkeep cert.pem /etc/litterkeep/tls/cert.pem
install -m 0640 -o root -g litterkeep key.pem /etc/litterkeep/tls/key.pem
```

For the offline acceptance run only, the local CA and two leaves were generated
with
`python3 tests/blackbox/operations_pki.py --out /etc/litterkeep/tls/pki --name mail.litterkeep.test`,
the PKI directory was set to mode 0700, leaf 1 was installed as `cert.pem` and
`key.pem`, and `mail.litterkeep.test` resolved to 127.0.0.1 through
`/etc/hosts` for the duration of the run.

3. Create accounts from password files outside the repository. The file holds
   one password line; it is never passed in argv or printed. For the acceptance
   scripts create `alice@litterkeep.test`, `bob@litterkeep.test` and
   `changer@litterkeep.test`.

```sh
umask 077
mkdir -p /root/litterkeep-secrets
python3 -c "import secrets; print(secrets.token_hex(16))" > /root/litterkeep-secrets/alice.pw
litterkeep-server user add alice@litterkeep.test --data-dir /var/lib/litterkeep --password-file /root/litterkeep-secrets/alice.pw
```

Use 8 to 40 characters when POP3 is used: RFC 1939 limits the `USER` and
`PASS` arguments to 40 characters, and a longer `PASS` is treated as an invalid
command with `-ERR invalid command for state`.

4. Write `server.conf` and give the data directory to the service account.
   The explicit values below are the ones used by the acceptance run; without
   the file the defaults from the configuration table apply, and
   `operations_tls_acceptance.py` expects `litterkeep_sessions_limit` = 64.

```sh
cat > /var/lib/litterkeep/server.conf <<'EOF'
log_file = logs/server.log
log_level = info
max_sessions = 64
max_sessions_per_ip = 16
connection_rate_limit = 1000
connection_rate_window_seconds = 60
auth_failure_limit = 10
auth_failure_window_seconds = 300
auth_block_seconds = 10
EOF
chown -R litterkeep:litterkeep /var/lib/litterkeep
chmod 0640 /var/lib/litterkeep/server.conf
```

5. Install and enable the units, start the main service and check readiness.

```sh
install -m 0644 deploy/litterkeep-server.service deploy/litterkeep-server-poppassd.service /etc/systemd/system/
systemctl daemon-reload
systemctl enable litterkeep-server litterkeep-server-poppassd
systemctl start litterkeep-server
systemctl is-active litterkeep-server
litterkeep-server runtime health --data-dir /var/lib/litterkeep
```

Expected: `active` and `HEALTH ok sessions=0 tls=starttls`. Open only the
required ports in the firewall (25, 143, 110, 4190) and restrict 1996 to trusted
networks or loopback; the shipped unit binds `0.0.0.0` for all listeners.

6. Check reload, metrics and a maintenance stop.

```sh
systemctl reload litterkeep-server
systemctl show -p Result --value litterkeep-server
litterkeep-server runtime metrics --data-dir /var/lib/litterkeep
litterkeep-server runtime shutdown --data-dir /var/lib/litterkeep
systemctl start litterkeep-server
```

`reload` exits 0 and logs `material reloaded for new sessions`; `metrics`
prints the Prometheus exposition; `shutdown` answers `SHUTDOWN accepted` and
the unit reaches `inactive` with `Result=success`; `systemctl start` brings it
back. A crash can be simulated with
`kill -9 $(systemctl show -p MainPID --value litterkeep-server)`; systemd
restarts the unit after `RestartSec=5` with a new PID.

7. The acceptance scripts used in the recorded run (they need the accounts and
   config above):

```sh
python3 tests/blackbox/operations_tls_acceptance.py --alice-password-file /root/litterkeep-secrets/alice.pw
python3 tests/blackbox/operations_abuse_acceptance.py --alice-password-file /root/litterkeep-secrets/alice.pw
python3 tests/blackbox/operations_lifecycle_acceptance.py --changer-password-file /root/litterkeep-secrets/changer.pw --alice-password-file /root/litterkeep-secrets/alice.pw
python3 tests/blackbox/operations_backup_acceptance.py --alice-password-file /root/litterkeep-secrets/alice.pw --bob-password-file /root/litterkeep-secrets/bob.pw
```

They passed 61, 36, 42 and 46 checks with 0 failures. The abuse script and the
other scripts rewrite `server.conf` and restart the unit during the run; after
running them, restore the intended `server.conf` and restart the unit. The
backup check appends 300 messages to the alice and bob mailboxes, stops the
unit, renames the data directory aside, restores it and removes its temporary
directories; run it only on an acceptance host.
