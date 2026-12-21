# Webmail and client interoperability

> **About this document.** Roundcube as a separate compose service, Thunderbird 162.0 over IMAP in an isolated profile, the live runs and the client compatibility boundaries.
>
> Documentation navigation - [docs/README.md](README.md), project status - [STATUS.md](../STATUS.md).

## Where webmail runs

Webmail is not part of the server process. The server stays a native systemd
service on a Linux host (`deploy/litterkeep-server.service`), and Roundcube runs
as a separate container service from `deploy/roundcube/compose.yaml`. The
service uses the image `roundcube/roundcubemail:1.7.7-apache`, keeps its SQLite
database in the named volume `roundcube-db` and has the restart policy
`restart: unless-stopped` (confirmed in `podman inspect`). An actual host reboot
was not exercised.

| File | Purpose |
|---|---|
| `deploy/roundcube/compose.yaml` | Roundcube service: image, environment, volumes, loopback port |
| `deploy/roundcube/compose.same-host.yaml` | Adds `MAIL_HOST:host-gateway` to `extra_hosts` when the server runs on the same host |
| `deploy/roundcube/roundcube.inc.php` | TLS verification, ManageSieve endpoint, UTF-8 folder names and `force_7bit` |
| `deploy/roundcube/.env.example` | Template for `MAIL_HOST`, `ROUNDCUBEMAIL_DES_KEY` and optional paths |

## Own webmail service

The own webmail `litterkeep-webmail` is a workspace package `webmail/`: a JSON
API and the SPA from `webmail-ui/`, talking to IMAP 143, SMTP submission 25 and
ManageSieve 4190 over STARTTLS and never opening the Store. The image from
`deploy/webmail/Dockerfile` builds `webmail-ui` with `npm ci && npm run build`
(`node` stage), builds `litterkeep-webmail` in release (`rust:1.97-bookworm`)
and keeps `/usr/local/bin/litterkeep-webmail` and `/srv/webmail` in
`debian:bookworm-slim`. `deploy/webmail/compose.yaml` builds the `webmail`
service from the repository root, publishes
`${WEBMAIL_HOST_BIND:-127.0.0.1}:${WEBMAIL_HOST_PORT:-8080}:8080`, uses
`restart: unless-stopped` and mounts the CA read-only at
`/run/litterkeep/ca.pem`; `.env.example` lists the `WEBMAIL_*` variables.
The file also carries the three host-side variables `WEBMAIL_HOST_BIND`,
`WEBMAIL_HOST_PORT` and `WEBMAIL_HOST_CA_PATH`.

From `deploy/webmail` copy `.env.example` to `.env`, put the CA bundle at
`./ca.pem` (set `WEBMAIL_IMAP_ADDR`, `WEBMAIL_SMTP_ADDR`, `WEBMAIL_SIEVE_ADDR`
to the host reachable from the container and keep `WEBMAIL_SERVER_NAME` as the
certificate SAN), run `podman-compose up -d` and check
`curl http://127.0.0.1:8080/healthz` for `ok`. The container listens on
`0.0.0.0:8080`; `WEBMAIL_HOST_BIND` and `WEBMAIL_HOST_PORT` select the host side.
`tests/blackbox/webmail_acceptance.py` checks this API (matrix T479), the image
and stand are T478; the Roundcube script stays as
`tests/blackbox/roundcube_webmail_acceptance.py` (T475).

## Configuration

Copy `.env.example` to `.env`; the `.env` file is ignored by Git. The value of
`MAIL_HOST` must match a name in the SAN of the server certificate.

| Variable | Default | Meaning |
|---|---|---|
| `MAIL_HOST` | `mail.litterkeep.test` | Server name for IMAP and SMTP; required |
| `ROUNDCUBEMAIL_DES_KEY` | none | Session encryption key, generate with `openssl rand -base64 24`; required |
| `ROUNDCUBE_BIND` | `127.0.0.1` | Host address of the published HTTP port |
| `ROUNDCUBE_PORT` | `8080` | Host port of the web interface |
| `ROUNDCUBE_CA_PATH` | `./ca.pem` | CA bundle mounted read-only at `/run/litterkeep/ca.pem` |
| `ROUNDCUBE_CONFIG_PATH` | `./roundcube.inc.php` | PHP fragment mounted at `/var/roundcube/config/90-litterkeep.inc.php` |
| `ROUNDCUBE_IMAGE` | `roundcube/roundcubemail:1.7.7-apache` | Image tag |

The service connects to the server on the native TLS ports of the systemd
profile:

| Protocol | Setting | Port | Protection |
|---|---|---|---|
| IMAP | `tls://${MAIL_HOST}` | 143 | STARTTLS |
| SMTP submission | `tls://${MAIL_HOST}` | 25 | STARTTLS |
| ManageSieve | `tls://%h:4190` | 4190 | STARTTLS |

All three connections verify the peer certificate and name against
`/run/litterkeep/ca.pem` (`verify_peer` and `verify_peer_name` are true for
`imap_conn_options`, `smtp_conn_options` and `managesieve_conn_options`). The
image enables the `archive`, `zipdownload` and `managesieve` plugins with the
`elastic` skin; folder names in ManageSieve are sent as UTF-8.

### Why force_7bit is enabled

The server follows RFC 6152 strictly: a body with octets above 0x7F is accepted
only when the SMTP transaction declares `BODY=8BITMIME`. Roundcube 1.7.7 sends
UTF-8 text with `Content-Transfer-Encoding: 8bit` and no such MAIL parameter,
and the server answers `552 5.3.4 message too large`. An independent check with
`smtplib.send_message` confirmed the same for `cte=8bit`: without
`BODY=8BITMIME` it is refused, with the parameter or with quoted-printable it
is accepted. The server behaviour is intentional and is fixed by
`tests/blackbox/smtp_size_declaration.py`, so the fix is on the Roundcube side:
`$config['force_7bit'] = true;` makes Roundcube encode the message as
quoted-printable. After the change Cyrillic subjects and bodies reach an
independent IMAP reader through Roundcube.

### Folder list and subscriptions

Roundcube builds its folder list from subscribed folders. The server itself
returns every folder of the account on `LIST "" "*"` and marks special folders
with `\Sent`, `\Drafts`, `\Trash`, `\Junk` and `\Archive`. On
`LIST "" "*" RETURN (SUBSCRIBED)` it returns the same full list and adds
`\Subscribed` only to subscribed folders (on the T475 stand `Sent` became
`(\Subscribed \Sent)`); `LIST (SUBSCRIBED)` and `LSUB` return only subscribed
folders. Account creation starts with an empty subscription list; on the T477
stand `LSUB` and `LIST (SUBSCRIBED)` returned no entries for alice, bob and
qa. On the T475 stand `Sent` was subscribed, so Roundcube showed `INBOX` and
`Sent`, and the remaining folders appear after subscription in Settings >
Folders. This is normal Roundcube behaviour, not a server defect.

## Starting the service

```sh
cd deploy/roundcube
cp .env.example .env
# set MAIL_HOST and ROUNDCUBEMAIL_DES_KEY, copy the CA bundle to ./ca.pem
podman-compose up -d
```

When Roundcube and the server run on the same host, include the overlay so
that the server name resolves to the host gateway:

```sh
podman-compose -f compose.yaml -f compose.same-host.yaml up -d
```

The compose files were checked with `podman-compose` 1.6.0 on podman
6.2.0-rc1: `podman-compose config` accepts the required-variable syntax
`${VAR:?}`, `restart: unless-stopped` reaches `podman inspect`, and
`extra_hosts` becomes `--add-host` with `host-gateway`. Docker Compose was not
exercised. Stop the service with `podman-compose down`.

## Live verification

`tests/blackbox/roundcube_webmail_acceptance.py` drives the web interface with HTTP
requests and checks the server independently over SMTP and IMAP:

```sh
python tests/blackbox/roundcube_webmail_acceptance.py \
  --base-url http://127.0.0.1:8080 \
  --ca /path/to/ca.pem \
  --imap-port 143 --smtp-port 25 \
  --accounts /path/to/data-dir/test-accounts.tsv
```

The live run of 2026-12-20 against the compose stand (matrix T475) finished with
`webmail: passed=47 failed=0`. The checks cover:

- login through the form: `_token`, redirect to the mail task,
  `roundcube_sessid` and `roundcube_sessauth` cookies, task and mailbox
  environment, special folder names `Drafts`, `Trash` and `Junk`;
- the AJAX message list with the `X-Roundcube-Request` token: `messagecount`
  equals IMAP `EXISTS`, the row contains the IMAP UID and the subject;
- message view and framed preview of a message delivered by an independent SMTP
  client, with subject, sender, body and Cyrillic;
- compose and send: the form POST returns `sent_successfully`, an independent
  IMAP reader of the recipient sees the decoded subject, sender and Cyrillic
  body, and the sender's `Sent` folder gets a copy;
- the ManageSieve plugin page: the filter set list and the current script are
  present and `filterconnerror` is absent;
- independent IMAP: `LIST` carries the special-use flags, and `SELECT`,
  `SEARCH`, `FETCH` and the message count agree with what the web interface
  showed.

## Thunderbird client verification

Thunderbird 162.0 (Windows release build 20261203224436) was checked over IMAP
against the Linux release server with STARTTLS, in an isolated temporary profile
started with `-no-remote -headless -profile`. A Thunderbird session open under
the normal user profile is not touched: `-no-remote` keeps the test process
separate, and `-headless` runs it without a window.
`tests/blackbox/thunderbird_acceptance.py` automates the run:

```sh
python tests/blackbox/thunderbird_acceptance.py \
  --thunderbird /path/to/thunderbird \
  --ca /path/to/ca.pem \
  --accounts /path/to/data-dir/test-accounts.tsv \
  --imap-port 143 --smtp-port 25
```

The script seeds a message with a Cyrillic subject and body over SMTP and
confirms it over IMAP with an independent reader. It starts Thunderbird once to
initialise the profile, imports the test CA into `cert9.db` through the NSS API
of the installed Thunderbird, writes SDR-encrypted logins for `imap://127.0.0.1`
and `smtp://127.0.0.1` into `logins.json`, and starts Thunderbird again with
IMAP and SMTP protocol logging. The live run of 2026-12-20 against the Linux
stand (matrix T477) finished with `thunderbird: passed=22 failed=0`: STARTTLS,
AUTHENTICATE PLAIN, `ID ("name" "Thunderbird" "version" "162.0")`,
`ENABLE UTF8=ACCEPT`, `LIST (SUBSCRIBED) "" "*" RETURN (SPECIAL-USE)`,
`SELECT "INBOX"`, `UID FETCH` of flags, headers and the full body, and
`NAMESPACE` with only OK tagged responses (BAD=0, NO=0); the local
`ImapMail/127.0.0.1/INBOX` mbox and `INBOX.msf` contain the seeded subject and
body. The fresh account had no subscriptions, and Thunderbird accepted the empty
list without errors.

Not verified in this stage: Thunderbird SMTP submission, the ManageSieve add-on,
UI actions (flags, move, delete, search) and attachments.

## Boundaries

Not verified in this stage:

- a public CA-issued certificate (the stand used the local test CA), a TLS
  reverse proxy in front of the loopback port and remote browser access;
- upload and download of attachments through Roundcube;
- backup and restore of the `roundcube-db` SQLite volume;
- saving or activating a Sieve script through the Roundcube ManageSieve plugin
  (only connection and script listing were checked);
- an actual host reboot and Roundcube autostart after it (the restart policy
  is set, but a reboot was not exercised);
- Docker Compose, only `podman-compose` 1.6.0 was exercised;
- Thunderbird SMTP submission, the ManageSieve add-on, UI actions and
  attachments, see matrix T477 (IMAP was verified);
- third-party mobile clients, see matrix T476. The earlier TECNO CH6i run used
  the project's own Android client.

---

[Documentation navigation](README.md) · [Project status](../STATUS.md) · [README](../README.md)
