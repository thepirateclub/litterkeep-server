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
def imap_select(client, mailbox):
    status, data = client.select(mailbox)
    if status != "OK": raise AssertionError(f"IMAP SELECT {mailbox} failed: {data!r}")
def imap_search_uids(client, mailbox, subject):
    imap_select(client, mailbox)
    status, data = client.uid("SEARCH", None, "SUBJECT", '"' + subject + '"')
    if status != "OK": raise AssertionError(f"IMAP SEARCH failed: {data!r}")
    return [uid.decode("ascii") for uid in data[0].split()]
def imap_search_uid(client, mailbox, subject):
    uids = imap_search_uids(client, mailbox, subject)
    if not uids: raise AssertionError(f"subject not found in {mailbox}: {subject!r}")
    return uids[-1]
def imap_flags(client, mailbox, uid):
    imap_select(client, mailbox)
    status, data = client.uid("FETCH", str(uid), "(FLAGS)")
    if status != "OK": raise AssertionError(f"IMAP FETCH FLAGS failed: {data!r}")
    return b" ".join(part for part in data if isinstance(part, bytes))
def imap_store(client, mailbox, uid, verb, flags):
    imap_select(client, mailbox)
    status, data = client.uid("STORE", str(uid), verb, flags)
    if status != "OK": raise AssertionError(f"IMAP STORE failed: {data!r}")
def imap_fetch_raw(client, mailbox, uid):
    imap_select(client, mailbox)
    status, data = client.uid("FETCH", str(uid), "(BODY.PEEK[])")
    if status != "OK" or not data or not isinstance(data[0], tuple): raise AssertionError(f"IMAP FETCH failed: {status} {data!r}")
    return data[0][1]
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
    def raw(self, method: str, path: str, payload: object | None = None, headers: dict[str, str] | None = None):
        data = json.dumps(payload).encode("utf-8") if payload is not None else None
        merged = {"Content-Type": "application/json"} if payload is not None else {}
        merged.update(headers or {})
        request = urllib.request.Request(self.base + path, data=data, headers=merged, method=method)
        try:
            with self.opener.open(request, timeout=self.timeout) as response:
                status, raw_headers, content = response.status, response.headers, response.read()
        except urllib.error.HTTPError as error:
            status, raw_headers, content = error.code, error.headers, error.read()
        return status, {key.lower(): value for key, value in raw_headers.items()}, content
    def json(self, method: str, path: str, payload: object | None = None, headers: dict[str, str] | None = None):
        status, _, content = self.raw(method, path, payload, headers)
        text = content.decode("utf-8", "replace")
        return status, (json.loads(text) if text else None)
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
    move_subject = f"Webmail move {stamp}"
    delete_subject = f"Webmail delete {stamp}"
    trash_target_subject = f"Webmail trash target {stamp}"
    trash_bystander_subject = f"Webmail trash bystander {stamp}"
    draft_subject = f"Webmail draft {stamp}"
    draft_updated = f"{draft_subject} updated"
    cur_subject = f"Webmail api {stamp}"
    cur_body = f"Api body {stamp}. Кириллица через новый сервис."
    attachment_text = f"Attachment {stamp}. Вложение."
    attachment_bytes = (attachment_text + "\n").encode("utf-8")
    long_subject = f"Webmail long {stamp} " + " ".join(f"word{index:03d}" for index in range(150))
    def seed(subject, body):
        send_message(options.smtp_host, options.smtp_port, context, peer, accounts[options.peer], user, subject, body, options.timeout)
    try:
        seed_error = None
        try:
            seed(seed_subject, seed_body)
        except Exception as error:
            seed_error = error
        checks.ok("independent SMTP delivers seed", seed_error is None, seed_error)
        for subject in (move_subject, delete_subject, trash_target_subject, trash_bystander_subject):
            seed(subject, f"{subject} body.")
        alice = imap_login(options.imap_host, options.imap_port, context, user, accounts[options.user], options.timeout)
        try:
            status, data = alice.list()
            listing = [line for line in data if isinstance(line, bytes)] if status == "OK" else []
            special = (b"\\Sent", b"\\Drafts", b"\\Trash", b"\\Junk", b"\\Archive")
            checks.ok("IMAP LIST special-use flags", all(any(attribute in line for line in listing) for attribute in special))
            imap_seed_uid = imap_search_uid(alice, "INBOX", seed_subject)
            checks.ok("independent IMAP finds seed UID", bool(imap_seed_uid), imap_seed_uid)
            move_uid = imap_search_uid(alice, "INBOX", move_subject)
            delete_uid = imap_search_uid(alice, "INBOX", delete_subject)
            trash_target_uid = imap_search_uid(alice, "INBOX", trash_target_subject)
            trash_bystander_uid = imap_search_uid(alice, "INBOX", trash_bystander_subject)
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
        alice = imap_login(options.imap_host, options.imap_port, context, user, accounts[options.user], options.timeout)
        try:
            status, body = webmail.json("POST", f"/api/mailboxes/INBOX/messages/{uid}/flags", {"add": ["\\Seen"], "remove": []}, {"Origin": "http://evil.invalid"})
            checks.check("origin rejects foreign origin", status, 403)
            checks.check("origin rejection code", ((body or {}).get("error") or {}).get("code"), "forbidden")
            flags = imap_flags(alice, "INBOX", uid)
            checks.ok("origin rejection changed no flags", b"\\Seen" not in flags, flags)
            status, _ = webmail.json("POST", f"/api/mailboxes/INBOX/messages/{uid}/flags", {"add": ["\\Seen", "\\Flagged"], "remove": []})
            checks.check("flags add without origin", status, 204)
            flags = imap_flags(alice, "INBOX", uid)
            checks.ok("flags add confirmed by IMAP", b"\\Seen" in flags and b"\\Flagged" in flags, flags)
            status, _ = webmail.json("POST", f"/api/mailboxes/INBOX/messages/{uid}/flags", {"add": [], "remove": ["\\Flagged"]})
            checks.check("flags remove status", status, 204)
            flags = imap_flags(alice, "INBOX", uid)
            checks.ok("flags remove confirmed by IMAP", b"\\Seen" in flags and b"\\Flagged" not in flags, flags)
            status, _ = webmail.json("POST", f"/api/mailboxes/INBOX/messages/{move_uid}/move", {"destination": "Archive"})
            checks.check("move status", status, 204)
            checks.ok("move removes message from INBOX", imap_search_uids(alice, "INBOX", move_subject) == [], move_subject)
            archived = imap_search_uids(alice, "Archive", move_subject)
            checks.ok("move delivers message to Archive", len(archived) == 1, archived)
            status, _ = webmail.json("DELETE", f"/api/mailboxes/INBOX/messages/{delete_uid}")
            checks.check("delete status", status, 204)
            checks.ok("delete removes message from INBOX", imap_search_uids(alice, "INBOX", delete_subject) == [], delete_subject)
            trashed = imap_search_uids(alice, "Trash", delete_subject)
            checks.ok("delete moves message to Trash", len(trashed) == 1, trashed)
            for label, inbox_uid in (("target", trash_target_uid), ("bystander", trash_bystander_uid)):
                status, _ = webmail.json("POST", f"/api/mailboxes/INBOX/messages/{inbox_uid}/move", {"destination": "Trash"})
                checks.check(f"move to Trash status ({label})", status, 204)
            trash_target_uid = imap_search_uid(alice, "Trash", trash_target_subject)
            trash_bystander_uid = imap_search_uid(alice, "Trash", trash_bystander_subject)
            imap_store(alice, "Trash", trash_bystander_uid, "+FLAGS", "(\\Deleted)")
            flags = imap_flags(alice, "Trash", trash_bystander_uid)
            checks.ok("bystander carries Deleted flag", b"\\Deleted" in flags, flags)
            status, _ = webmail.json("DELETE", f"/api/mailboxes/Trash/messages/{trash_target_uid}")
            checks.check("trash delete status", status, 204)
            checks.ok("trash delete expunges target", imap_search_uids(alice, "Trash", trash_target_subject) == [], trash_target_subject)
            remaining = imap_search_uids(alice, "Trash", trash_bystander_subject)
            checks.ok("trash delete keeps marked bystander", remaining == [trash_bystander_uid], remaining)
            flags = imap_flags(alice, "Trash", trash_bystander_uid)
            checks.ok("bystander keeps Deleted flag", b"\\Deleted" in flags, flags)
            imap_store(alice, "Trash", trash_bystander_uid, "-FLAGS", "(\\Deleted)")
            flags = imap_flags(alice, "Trash", trash_bystander_uid)
            checks.ok("bystander Deleted flag cleared", b"\\Deleted" not in flags, flags)
        finally:
            alice.logout()
        draft_payload = {"to": [], "cc": [], "bcc": [], "subject": draft_subject, "text": f"Draft body {stamp}", "inReplyTo": None, "references": [], "attachments": []}
        status, body = webmail.json("POST", "/api/drafts", draft_payload)
        checks.check("draft create status", status, 201)
        created = body or {}
        checks.check("draft create mailbox", created.get("mailbox"), "Drafts")
        old_draft_uid = created.get("uid")
        checks.ok("draft create uid", isinstance(old_draft_uid, int) and old_draft_uid > 0, created)
        status, body = webmail.json("PUT", f"/api/drafts/Drafts/{old_draft_uid}", {**draft_payload, "subject": draft_updated})
        checks.check("draft update status", status, 200)
        updated = body or {}
        checks.check("draft update mailbox", updated.get("mailbox"), "Drafts")
        new_draft_uid = updated.get("uid")
        checks.ok("draft update returns new uid", isinstance(new_draft_uid, int) and new_draft_uid != old_draft_uid, updated)
        status, _ = webmail.json("GET", f"/api/mailboxes/Drafts/messages/{old_draft_uid}")
        checks.check("draft update drops old uid", status, 404)
        status, body = webmail.json("GET", f"/api/mailboxes/Drafts/messages/{new_draft_uid}")
        checks.check("draft update new uid readable", status, 200)
        checks.check("draft update subject", (body or {}).get("subject"), draft_updated)
        status, _ = webmail.json("DELETE", f"/api/drafts/Drafts/{new_draft_uid}")
        checks.check("draft delete status", status, 204)
        status, _ = webmail.json("GET", f"/api/mailboxes/Drafts/messages/{new_draft_uid}")
        checks.check("draft delete drops uid", status, 404)
        attachment = base64.b64encode(attachment_bytes).decode("ascii")
        payload = {"to": [peer], "cc": [], "bcc": [], "subject": cur_subject, "text": cur_body, "inReplyTo": None, "references": [],
            "attachments": [{"filename": "note.txt", "mediaType": "text/plain", "content": attachment}]}
        status, body = webmail.json("POST", "/api/messages", payload)
        checks.check("send status", status, 201)
        checks.ok("send returns sentUid", isinstance((body or {}).get("sentUid"), int) and body.get("sentUid") > 0, body)
        long_payload = {"to": [peer], "cc": [], "bcc": [], "subject": long_subject, "text": f"Long body {stamp}", "inReplyTo": None, "references": [], "attachments": []}
        status, body = webmail.json("POST", "/api/messages", long_payload)
        checks.check("long header send status", status, 201)
        sent_long_uid = (body or {}).get("sentUid")
        checks.ok("long header send uid", isinstance(sent_long_uid, int) and sent_long_uid > 0, body)
        status, body = webmail.json("GET", f"/api/mailboxes/Sent/messages/{sent_long_uid}")
        checks.check("long header read status", status, 200)
        checks.check("long header read subject", (body or {}).get("subject"), long_subject)
        unfoldable = {"to": [peer], "cc": [], "bcc": [], "subject": "a" * 1200, "text": "x", "inReplyTo": None, "references": [], "attachments": []}
        status, body = webmail.json("POST", "/api/messages", unfoldable)
        checks.check("unfoldable header rejected", status, 400)
        checks.check("unfoldable header code", ((body or {}).get("error") or {}).get("code"), "bad_request")
        bob = imap_login(options.imap_host, options.imap_port, context, peer, accounts[options.peer], options.timeout)
        try:
            cur_message = imap_fetch(bob, imap_search_uid(bob, "INBOX", cur_subject))
            checks.check("peer IMAP subject", str(cur_message["subject"]), cur_subject)
            checks.ok("peer IMAP body", "Кириллица через новый сервис." in decoded_body(cur_message), decoded_body(cur_message)[:120])
            checks.ok("peer IMAP sender", user in str(cur_message["from"]), str(cur_message["from"]))
            parts = [part for part in cur_message.walk() if part.get_content_disposition() == "attachment"]
            checks.ok("peer IMAP attachment decoded", any(part.get_filename() == "note.txt" and part.get_payload(decode=True) == attachment_bytes for part in parts), [part.get_filename() for part in parts])
            long_uid = imap_search_uid(bob, "INBOX", f"Webmail long {stamp}")
            raw = imap_fetch_raw(bob, "INBOX", long_uid)
            lines = raw.split(b"\r\n\r\n", 1)[0].split(b"\r\n")
            checks.ok("long header lines fit 998 octets", all(len(line) <= 998 for line in lines), max(len(line) for line in lines))
            checks.ok("long header is folded", any(line.startswith(b" ") for line in lines), len(lines))
            checks.check("long header subject round trip", str(email.message_from_bytes(raw, policy=email.policy.default)["subject"]), long_subject)
        finally:
            bob.logout()
        viewer = Webmail(options.base_url, options.timeout)
        status, body = viewer.json("POST", "/api/session", {"account": peer, "password": accounts[options.peer]})
        checks.check("peer session login status", status, 200)
        status, body = viewer.json("GET", "/api/mailboxes/INBOX/messages")
        checks.check("peer message list status", status, 200)
        received = [item for item in ((body or {}).get("messages") or []) if item.get("subject") == cur_subject]
        checks.ok("peer message list contains sent message", len(received) == 1, len(received))
        checks.ok("peer message list marks attachment", bool(received) and received[0].get("hasAttachment") is True, received[:1])
        received_uid = received[0].get("uid") if received else 0
        status, body = viewer.json("GET", f"/api/mailboxes/INBOX/messages/{received_uid}")
        checks.check("peer message read status", status, 200)
        note = next((item for item in ((body or {}).get("attachments") or []) if item.get("filename") == "note.txt"), None)
        checks.ok("peer message lists attachment", note is not None and note.get("mediaType") == "text/plain" and isinstance(note.get("section"), str), note)
        section = (note or {}).get("section", "1")
        status, headers, downloaded = viewer.raw("GET", f"/api/mailboxes/INBOX/messages/{received_uid}/parts/{section}")
        checks.check("attachment download status", status, 200)
        checks.ok("attachment download returns decoded bytes", downloaded == attachment_bytes, (len(downloaded), len(attachment_bytes)))
        checks.ok("attachment download content type", headers.get("content-type", "").startswith("text/plain"), headers.get("content-type"))
        checks.ok("attachment download disposition", 'filename="note.txt"' in headers.get("content-disposition", ""), headers.get("content-disposition"))
        checks.check("attachment download nosniff", headers.get("x-content-type-options"), "nosniff")
        status, _ = viewer.json("DELETE", "/api/session")
        checks.check("peer logout status", status, 204)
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
