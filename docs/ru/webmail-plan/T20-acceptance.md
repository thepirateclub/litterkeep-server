# Задача T20: Приёмка чёрным ящиком

Часть плана реализации веб-почты. Сначала прочитайте [README.md](README.md): в нём изложены глобальные ограничения, общий контракт, формы JSON и факты о сервере.

**Файлы:**
- Переименовать: `tests/blackbox/webmail_acceptance.py` в `tests/blackbox/roundcube_webmail_acceptance.py` (скрипт Roundcube, запись T475)
- Создать: `tests/blackbox/webmail_acceptance.py` (новый скрипт API)
- Изменить: `docs/acceptance.tsv`, `STATUS.md`, `docs/ru/STATUS.md`, `docs/acceptance.md`, `docs/ru/acceptance.md`

**Интерфейсы:**
- Использует: `operations_common.Checks` и `load_accounts`, JSON API из T15-T18, стенд из T19 и каталог данных с `test-accounts.tsv`.
- Предоставляет: строки матрицы T478 и T479 (обе PASS); счётчики в четырёх документах: строк данных 469 -> 471, `PASS` 356 -> 358. Переименованный скрипт Roundcube упоминается по новому пути.

- [ ] **Шаг 1: Перенести скрипт Roundcube и написать новый скрипт приёмки**

Запуск: `git mv tests/blackbox/webmail_acceptance.py tests/blackbox/roundcube_webmail_acceptance.py`

Создайте `tests/blackbox/webmail_acceptance.py`:

```python
"""Проверяет API собственной веб-почты на живом стенде."""
from __future__ import annotations
import argparse, base64, email, email.message, email.policy
import http.cookiejar, imaplib, json, smtplib, ssl, time, urllib.error, urllib.request
from pathlib import Path
from operations_common import Checks, load_accounts
def decoded_body(message: email.message.EmailMessage) -> str:
    parts: list[str] = []
    if not message.is_multipart():
        return message.get_content()
    for part in message.walk():
        if part.get_content_type() == "text/plain" and part.get_content_disposition() != "attachment":
            parts.append(part.get_content())
    return "\n".join(parts)
def imap_login(host, port, context, account, password, timeout):
    client = imaplib.IMAP4(host, port, timeout=timeout)
    client.starttls(ssl_context=context)
    status, data = client.login(account, password)
    if status != "OK": raise AssertionError(f"IMAP login failed: {data!r}")
    return client
def imap_search_uid(client, mailbox, subject):
    status, select = client.select(mailbox)
    if status != "OK": raise AssertionError(f"IMAP SELECT {mailbox} failed: {select!r}")
    status, data = client.uid("SEARCH", None, "SUBJECT", '"' + subject + '"')
    if status != "OK": raise AssertionError(f"IMAP SEARCH failed: {data!r}")
    uids = data[0].split()
    if not uids: raise AssertionError(f"subject not found in {mailbox}: {subject!r}")
    return uids[-1].decode("ascii")
def imap_fetch(client, uid):
    status, data = client.uid("FETCH", uid, "(BODY.PEEK[])")
    if status != "OK" or not data or not data[0] or not isinstance(data[0], tuple): raise AssertionError(f"IMAP FETCH failed: {status} {data!r}")
    return email.message_from_bytes(data[0][1], policy=email.policy.default)
def send_message(host, port, context, sender, sender_password, recipient, subject, body, timeout):
    message = email.message.EmailMessage()
    message["From"], message["To"], message["Subject"] = sender, recipient, subject
    message.set_content(body, cte="quoted-printable")
    with smtplib.SMTP(host, port, timeout=timeout) as client:
        client.ehlo(); client.starttls(context=context); client.ehlo()
        client.login(sender, sender_password)
        client.send_message(message, from_addr=sender, to_addrs=[recipient])
class Webmail:
    def __init__(self, base_url: str, timeout: float):
        self.base, self.timeout = base_url.rstrip("/"), timeout
        self.jar = http.cookiejar.CookieJar()
        self.opener = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(self.jar))
    def json(self, method: str, path: str, payload: object | None = None):
        data = json.dumps(payload).encode("utf-8") if payload is not None else None
        headers = {"Content-Type": "application/json"} if payload is not None else {}
        request = urllib.request.Request(self.base + path, data=data, headers=headers, method=method)
        try:
            with self.opener.open(request, timeout=self.timeout) as response:
                status, body = response.status, response.read().decode("utf-8", "replace")
        except urllib.error.HTTPError as error:
            status, body = error.code, error.read().decode("utf-8", "replace")
        return status, (json.loads(body) if body else None)
def run(options: argparse.Namespace) -> int:
    checks = Checks("webmail")
    user = f"{options.user}@{options.domain}"
    peer = f"{options.peer}@{options.domain}"
    accounts = load_accounts(Path(options.accounts))
    for name in (options.user, options.peer):
        if name not in accounts: raise AssertionError(f"account is missing in {options.accounts}: {name}")
    context = ssl.create_default_context(cafile=str(options.ca))
    stamp = str(int(time.time() * 1000))
    seed_subject = f"Webmail seed {stamp}"
    seed_body = f"Seed body {stamp}. Привет из SMTP."
    seed_marker = f"Seed body {stamp}."
    cur_subject = f"Webmail api {stamp}"
    cur_body = f"Api body {stamp}. Кириллица через новый сервис."
    attachment_text = f"Attachment {stamp}"
    try:
        seed_error = None
        try:
            send_message(options.smtp_host, options.smtp_port, context, peer, accounts[options.peer], user, seed_subject, seed_body, options.timeout)
        except Exception as error:
            seed_error = error
        checks.ok("independent SMTP delivers seed", seed_error is None, seed_error)
        alice = imap_login(options.imap_host, options.imap_port, context, user, accounts[options.user], options.timeout)
        try:
            status, data = alice.list()
            listing = [line for line in data if isinstance(line, bytes)] if status == "OK" else []
            special = (b"\\Sent", b"\\Drafts", b"\\Trash", b"\\Junk", b"\\Archive")
            checks.ok("IMAP LIST special-use flags", all(any(attribute in line for line in listing) for attribute in special))
            imap_seed_uid = imap_search_uid(alice, "INBOX", seed_subject)
            checks.ok("independent IMAP finds seed UID", bool(imap_seed_uid), imap_seed_uid)
        finally:
            alice.logout()
        webmail = Webmail(options.base_url, options.timeout)
        status, body = webmail.json("POST", "/api/session", {"account": user, "password": accounts[options.user]})
        checks.check("session login status", status, 200)
        checks.check("session login account", (body or {}).get("account"), user)
        cookie_names = sorted(cookie.name for cookie in webmail.jar)
        checks.ok("session cookie", options.cookie in cookie_names, cookie_names)
        status, body = webmail.json("GET", "/api/mailboxes")
        checks.check("mailboxes status", status, 200)
        names = sorted(item.get("name") for item in ((body or {}).get("mailboxes") or []))
        for expected in ("Drafts", "INBOX", "Sent", "Trash"):
            checks.ok(f"mailboxes list {expected}", expected in names, names)
        status, body = webmail.json("GET", "/api/mailboxes/INBOX/messages")
        checks.check("message list status", status, 200)
        payload = body or {}
        checks.check("message list mailbox", payload.get("mailbox"), "INBOX")
        checks.check("message list page size", payload.get("pageSize"), 50)
        matched = [item for item in (payload.get("messages") or []) if item.get("subject") == seed_subject]
        checks.ok("message list contains seed", len(matched) == 1, [item.get("uid") for item in matched])
        checks.ok("message list uid matches IMAP", bool(matched) and str(matched[0].get("uid")) == imap_seed_uid, matched[:1])
        uid = matched[0].get("uid") if matched else 0
        status, body = webmail.json("GET", f"/api/mailboxes/INBOX/messages/{uid}")
        checks.check("message read status", status, 200)
        message = body or {}
        checks.check("message read subject", message.get("subject"), seed_subject)
        checks.ok("message read body", seed_marker in (message.get("text") or "") and "Привет из SMTP." in (message.get("text") or ""), (message.get("text") or "")[:120])
        checks.ok("message read sender", peer in str(message.get("from")), message.get("from"))
        checks.check("message read attachments", message.get("attachments"), [])
        attachment = base64.b64encode(attachment_text.encode("utf-8")).decode("ascii")
        payload = {"to": [peer], "cc": [], "bcc": [], "subject": cur_subject, "text": cur_body, "inReplyTo": None, "references": [],
            "attachments": [{"filename": "note.txt", "mediaType": "text/plain", "content": attachment}]}
        status, body = webmail.json("POST", "/api/messages", payload)
        checks.check("send status", status, 201)
        checks.ok("send returns sentUid", isinstance((body or {}).get("sentUid"), int) and body.get("sentUid") > 0, body)
        bob = imap_login(options.imap_host, options.imap_port, context, peer, accounts[options.peer], options.timeout)
        try:
            cur_message = imap_fetch(bob, imap_search_uid(bob, "INBOX", cur_subject))
            checks.check("peer IMAP subject", str(cur_message["subject"]), cur_subject)
            checks.ok("peer IMAP body", "Кириллица через новый сервис." in decoded_body(cur_message), decoded_body(cur_message)[:120])
            checks.ok("peer IMAP sender", user in str(cur_message["from"]), str(cur_message["from"]))
            parts = [part for part in cur_message.walk() if part.get_content_disposition() == "attachment"]
            checks.ok("peer IMAP attachment", any(part.get_filename() == "note.txt" and part.get_content().strip() == attachment_text for part in parts), [part.get_filename() for part in parts])
        finally:
            bob.logout()
        alice = imap_login(options.imap_host, options.imap_port, context, user, accounts[options.user], options.timeout)
        try:
            sent_uid = imap_search_uid(alice, "Sent", cur_subject)
            checks.ok("sender Sent copy", bool(sent_uid), sent_uid)
            status, data = alice.uid("FETCH", sent_uid, "(FLAGS)")
            flags = b" ".join(part for part in data if isinstance(part, bytes)) if status == "OK" else b""
            checks.ok("sender Sent copy is seen", b"\\Seen" in flags, flags)
        finally:
            alice.logout()
        status, body = webmail.json("GET", "/api/filters")
        checks.check("filters status", status, 200)
        payload = body or {}
        scripts = payload.get("scripts")
        checks.ok("filters scripts list", isinstance(scripts, list), scripts)
        shaped = isinstance(scripts, list) and all(isinstance(item.get("name"), str) and isinstance(item.get("active"), bool) for item in scripts)
        checks.ok("filters script entries", shaped, scripts)
        active = payload.get("active")
        active_ok = active is None or (isinstance(active, dict) and isinstance(active.get("name"), str) and isinstance(active.get("source"), str))
        checks.ok("filters active shape", active_ok, active)
        status, _ = webmail.json("DELETE", "/api/session")
        checks.check("logout status", status, 204)
        status, _ = webmail.json("GET", "/api/session")
        checks.check("session after logout", status, 401)
    except Exception as error:
        checks.ok("unexpected error", False, f"{type(error).__name__}: {error}")
    return checks.finish()
def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base-url", default="http://127.0.0.1:8080")
    parser.add_argument("--ca", required=True)
    parser.add_argument("--accounts", required=True)
    parser.add_argument("--domain", default="litterkeep.test")
    parser.add_argument("--user", default="alice")
    parser.add_argument("--peer", default="bob")
    parser.add_argument("--cookie", default="lk_session")
    parser.add_argument("--timeout", type=float, default=30)
    for name, default, kind in (("imap-host", "127.0.0.1", str), ("imap-port", "143", int), ("smtp-host", "127.0.0.1", str), ("smtp-port", "25", int)):
        parser.add_argument(f"--{name}", type=kind, default=default)
    return run(parser.parse_args())
if __name__ == "__main__":
    raise SystemExit(main())
```

- [ ] **Шаг 2: Проверить синтаксис**

Запуск: `python -m py_compile tests/blackbox/webmail_acceptance.py tests/blackbox/roundcube_webmail_acceptance.py`
Ожидается: код выхода 0, без вывода. Удалите сгенерированные каталоги `__pycache__` после этого (они игнорируются Git).

- [ ] **Шаг 3: Запустить скрипт на стенде**

Поднимите стенд из T19 с Linux-сервером в release и запустите:

```powershell
python tests/blackbox/webmail_acceptance.py --base-url http://127.0.0.1:8080 --ca <path-to-ca.pem> --imap-port 143 --smtp-port 25 --accounts <data-dir>/test-accounts.tsv
```

Ожидается: `webmail: passed=35 failed=0`, код выхода 0. После запуска остановите стенд командой `podman-compose down` в `deploy/webmail`.

- [ ] **Шаг 4: Добавить строки матрицы и синхронизировать счётчики**

Допишите в `docs/acceptance.tsv` (между столбцами табуляция):

```text
T478	PASS	webmail-service-image	The own webmail service ships as a multi-stage image from deploy/webmail/Dockerfile with deploy/webmail/compose.yaml and deploy/webmail/.env.example: the node stage builds webmail-ui with npm ci and npm run build, the rust stage (rust:1.97-bookworm) builds litterkeep-webmail in release with --locked, the debian:bookworm-slim runtime holds /usr/local/bin/litterkeep-webmail and /srv/webmail and runs as the unprivileged webmail user. The compose service webmail builds from the repository root, publishes ${WEBMAIL_HOST_BIND:-127.0.0.1}:${WEBMAIL_HOST_PORT:-8080}:8080, uses restart unless-stopped, passes the WEBMAIL_* variables and mounts the CA bundle read-only at /run/litterkeep/ca.pem. Checked with podman-compose config, podman build -t litterkeep-webmail:local, podman-compose up -d and curl http://127.0.0.1:8080/healthz returning ok. Not verified: Docker Compose (only podman-compose was exercised), a public CA certificate, a TLS reverse proxy and remote browser access.
T479	PASS	webmail-api-acceptance	tests/blackbox/webmail_acceptance.py drives the JSON API of litterkeep-webmail against the compose stand with a native Linux release server and checks the server independently over SMTP and IMAP: the script seeds a message over SMTP, confirms the special-use LIST flags and the seed UID over IMAP, logs in through POST /api/session with a cookie jar (cookie lk_session), checks GET /api/mailboxes, the INBOX list page 1 with pageSize 50 and the seed subject, reads the message with Cyrillic text and no attachments, sends through POST /api/messages with a Base64 attachment and Cyrillic body and gets 201 with sentUid, confirms delivery and the attachment by an independent IMAP reader of the recipient, confirms the copy in Sent with the \Seen flag, checks the GET /api/filters shape, logs out with DELETE /api/session 204 and checks that GET /api/session then returns 401. The script passed python -m py_compile. Live run finished with webmail: passed=35 failed=0. Not verified in the live run: drafts, flags, move and delete endpoints are covered by unit tests only; the Roundcube script moved to tests/blackbox/roundcube_webmail_acceptance.py and was not re-run. Gate: Windows cargo fmt --check, strict cargo clippy --locked --all-targets -- -D warnings, root library suite 1389 passed 4 ignored.
```

В строках T475 и T476 замените строку `tests/blackbox/webmail_acceptance.py` (и короткое `webmail_acceptance.py` в T476) на `tests/blackbox/roundcube_webmail_acceptance.py` (и `roundcube_webmail_acceptance.py`). В `STATUS.md` (строки 59 и 296), `docs/ru/STATUS.md` (строки 59 и 291), `docs/acceptance.md` (строка 442) и `docs/ru/acceptance.md` (строка 432) замените то же имя файла на `roundcube_webmail_acceptance.py`.

Обновите счётчики в той же правке: `STATUS.md` `contains 469 checks` -> `contains 471 checks`; `docs/ru/STATUS.md` `содержит 469 проверок` -> `содержит 471 проверку`; `docs/acceptance.md` `469 data rows` -> `471 data rows`; `docs/ru/acceptance.md` `469 строк данных` -> `471 строка данных`; во всех четырёх документах `| `PASS` | 356 |` -> `| `PASS` | 358 |`.

Проверка: `(Get-Content docs/acceptance.tsv | Select-Object -Skip 1 | Where-Object { $_.Trim() -ne "" }).Count` печатает `471`; `git diff --stat docs/acceptance.tsv` показывает две добавленные строки и две правки путей.

- [ ] **Шаг 5: Запустить проверки корня**

Запуск: `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked --lib`.
Ожидается: PASS, набор библиотечных тестов корня 1389 прошло, 4 игнорировано; пакет веб-почты не изменён.

- [ ] **Шаг 6: Коммит**

```powershell
git add tests/blackbox docs/acceptance.tsv docs/acceptance.md docs/ru/acceptance.md STATUS.md docs/ru/STATUS.md
git commit -m "test: add webmail acceptance script"
```
