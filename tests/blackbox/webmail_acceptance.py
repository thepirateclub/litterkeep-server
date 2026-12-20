"""Проверяет веб-почту Roundcube и независимые SMTP/IMAP на живом стенде."""

from __future__ import annotations

import argparse
import email
import email.message
import email.policy
import http.cookiejar
import imaplib
import json
import re
import smtplib
import ssl
import time
import urllib.parse
import urllib.request
from pathlib import Path

from operations_common import Checks, load_accounts


def hidden_token(page: str) -> str:
    match = re.search(r'name="_token" value="([^"]+)"', page)
    if not match:
        raise AssertionError("login form has no _token field")
    return match.group(1)


def hidden_inputs(page: str) -> dict[str, str]:
    return dict(re.findall(r'<input[^>]*name="(_[^"]+)"[^>]*value="([^"]*)"', page))


def page_env(page: str) -> dict:
    match = re.search(r"rcmail\.set_env\((\{.*?\})\);", page, re.S)
    if not match:
        raise AssertionError("page has no rcmail.set_env payload")
    return json.loads(match.group(1))


def decoded_body(message: email.message.EmailMessage) -> str:
    parts: list[str] = []
    if message.is_multipart():
        for part in message.walk():
            if part.get_content_type() != "text/plain":
                continue
            if part.get_content_disposition() == "attachment":
                continue
            parts.append(part.get_content())
    else:
        parts.append(message.get_content())
    return "\n".join(parts)


class Roundcube:
    def __init__(self, base_url: str, timeout: float):
        self.base = base_url.rstrip("/")
        self.timeout = timeout
        self.jar = http.cookiejar.CookieJar()
        self.opener = urllib.request.build_opener(
            urllib.request.HTTPCookieProcessor(self.jar)
        )
        self.request_token = ""

    def get(self, path: str, headers: dict[str, str] | None = None) -> tuple[int, str, str]:
        request = urllib.request.Request(
            self.base + "/" + path.lstrip("/"), headers=headers or {}
        )
        response = self.opener.open(request, timeout=self.timeout)
        return response.status, response.geturl(), response.read().decode("utf-8", "replace")

    def post(self, path: str, fields: dict[str, str], headers: dict[str, str] | None = None) -> tuple[int, str, str]:
        data = urllib.parse.urlencode(fields).encode("utf-8")
        request = urllib.request.Request(
            self.base + "/" + path.lstrip("/"), data=data, headers=headers or {}
        )
        response = self.opener.open(request, timeout=self.timeout)
        return response.status, response.geturl(), response.read().decode("utf-8", "replace")

    def ajax_list(self, mailbox: str) -> dict:
        status, _, raw = self.get(
            "/?_task=mail&_action=list&_remote=1&_mbox=" + urllib.parse.quote(mailbox),
            {"X-Roundcube-Request": self.request_token},
        )
        if status != 200:
            raise AssertionError(f"list request returned {status}")
        return json.loads(raw)

    def show(self, action: str, mailbox: str, uid: str, framed: bool = False) -> tuple[int, str]:
        query = (
            "/?_task=mail&_action=" + action
            + "&_mbox=" + urllib.parse.quote(mailbox)
            + "&_uid=" + urllib.parse.quote(uid)
            + "&_token=" + urllib.parse.quote(self.request_token)
        )
        if framed:
            query += "&_framed=1"
        status, _, page = self.get(query)
        return status, page


def imap_login(host: str, port: int, context: ssl.SSLContext, account: str, password: str, timeout: float) -> imaplib.IMAP4:
    client = imaplib.IMAP4(host, port, timeout=timeout)
    client.starttls(ssl_context=context)
    status, data = client.login(account, password)
    if status != "OK":
        raise AssertionError(f"IMAP login failed: {data!r}")
    return client


def imap_search_uid(client: imaplib.IMAP4, mailbox: str, subject: str) -> str:
    status, select = client.select(mailbox)
    if status != "OK":
        raise AssertionError(f"IMAP SELECT {mailbox} failed: {select!r}")
    status, data = client.uid("SEARCH", None, "SUBJECT", '"' + subject + '"')
    if status != "OK":
        raise AssertionError(f"IMAP SEARCH failed: {data!r}")
    uids = data[0].split()
    if not uids:
        raise AssertionError(f"subject not found in {mailbox}: {subject!r}")
    return uids[-1].decode("ascii")


def imap_fetch(client: imaplib.IMAP4, uid: str) -> email.message.EmailMessage:
    status, data = client.uid("FETCH", uid, "(BODY.PEEK[])")
    if status != "OK" or not data or not data[0] or not isinstance(data[0], tuple):
        raise AssertionError(f"IMAP FETCH failed: {status} {data!r}")
    return email.message_from_bytes(data[0][1], policy=email.policy.default)


def imap_listing(client: imaplib.IMAP4) -> list[bytes]:
    status, data = client.list()
    if status != "OK":
        raise AssertionError(f"IMAP LIST failed: {data!r}")
    return [line for line in data if isinstance(line, bytes)]


def send_message(
    host: str,
    port: int,
    context: ssl.SSLContext,
    sender: str,
    sender_password: str,
    recipient: str,
    subject: str,
    body: str,
    timeout: float,
) -> None:
    message = email.message.EmailMessage()
    message["From"] = sender
    message["To"] = recipient
    message["Subject"] = subject
    message.set_content(body, cte="quoted-printable")
    with smtplib.SMTP(host, port, timeout=timeout) as client:
        client.ehlo()
        client.starttls(context=context)
        client.ehlo()
        client.login(sender, sender_password)
        client.send_message(message, from_addr=sender, to_addrs=[recipient])


def run(options: argparse.Namespace) -> int:
    checks = Checks("webmail")
    user = f"{options.user}@{options.domain}"
    peer = f"{options.peer}@{options.domain}"
    accounts = load_accounts(Path(options.accounts))
    for name in (options.user, options.peer):
        if name not in accounts:
            raise AssertionError(f"account is missing in {options.accounts}: {name}")
    context = ssl.create_default_context(cafile=str(options.ca))
    stamp = str(int(time.time() * 1000))

    seed_subject = f"Webmail seed {stamp}"
    seed_body = f"Seed body {stamp}. Привет из SMTP."
    seed_marker = f"Seed body {stamp}."
    cur_subject = f"Webmail compose {stamp}"
    cur_body = f"Composed body {stamp}. Кириллица через Roundcube."

    try:
        seed_error = None
        try:
            send_message(
                options.smtp_host, options.smtp_port, context,
                peer, accounts[options.peer], user, seed_subject, seed_body,
                options.timeout,
            )
        except Exception as error:
            seed_error = error
        checks.ok("independent SMTP delivers seed", seed_error is None, seed_error)

        alice = imap_login(options.imap_host, options.imap_port, context, user, accounts[options.user], options.timeout)
        try:
            listing = imap_listing(alice)
            for attribute in (b"\\Sent", b"\\Drafts", b"\\Trash", b"\\Junk", b"\\Archive"):
                checks.ok(
                    f"IMAP LIST special-use {attribute.decode()}",
                    any(attribute in line for line in listing),
                )
            status, _ = alice.select("INBOX")
            checks.check("IMAP SELECT INBOX", status, "OK")
            imap_seed_uid = imap_search_uid(alice, "INBOX", seed_subject)
            checks.ok("independent IMAP finds seed UID", bool(imap_seed_uid), imap_seed_uid)
            seed_message = imap_fetch(alice, imap_seed_uid)
            checks.check("independent IMAP seed subject", str(seed_message["subject"]), seed_subject)
            checks.ok("independent IMAP seed body", seed_marker in decoded_body(seed_message))
            checks.ok("independent IMAP seed sender", peer in str(seed_message["from"]), str(seed_message["from"]))
            status, count_data = alice.select("INBOX")
            inbox_count = int(count_data[0]) if status == "OK" and count_data and count_data[0] else -1
            checks.ok("independent IMAP INBOX count", inbox_count >= 1, inbox_count)
        finally:
            alice.logout()

        client = Roundcube(options.base_url, options.timeout)
        status, _, login_page = client.get("/")
        checks.check("Roundcube login page status", status, 200)
        token = hidden_token(login_page)
        checks.ok("Roundcube login token", bool(token))
        status, final_url, mail_page = client.post(
            "/?_task=login",
            {
                "_token": token,
                "_task": "login",
                "_action": "login",
                "_timezone": "_default_",
                "_url": "",
                "_user": user,
                "_pass": accounts[options.user],
            },
        )
        checks.check("Roundcube login status", status, 200)
        checks.ok("Roundcube login redirects to mail", "_task=mail" in final_url, final_url)
        cookie_names = sorted(cookie.name for cookie in client.jar)
        checks.ok("roundcube_sessid cookie", "roundcube_sessid" in cookie_names, cookie_names)
        checks.ok("roundcube_sessauth cookie", "roundcube_sessauth" in cookie_names, cookie_names)
        mail_env = page_env(mail_page)
        checks.check("Roundcube mail task", mail_env.get("task"), "mail")
        checks.check("Roundcube mailbox", mail_env.get("mailbox"), "INBOX")
        client.request_token = mail_env.get("request_token", "")
        checks.ok("Roundcube request token", bool(client.request_token))
        mailboxes = mail_env.get("mailboxes") or {}
        checks.ok("Roundcube lists INBOX and Sent", "INBOX" in mailboxes and "Sent" in mailboxes, sorted(mailboxes))
        checks.check("Roundcube drafts mailbox", mail_env.get("drafts_mailbox"), "Drafts")
        checks.check("Roundcube trash mailbox", mail_env.get("trash_mailbox"), "Trash")
        checks.check("Roundcube junk mailbox", mail_env.get("junk_mailbox"), "Junk")

        listed = client.ajax_list("INBOX")
        checks.check("Roundcube list action", listed.get("action"), "list")
        listed_env = listed.get("env") or {}
        checks.check("Roundcube list count matches IMAP", listed_env.get("messagecount"), inbox_count)
        listed_exec = listed.get("exec") or ""
        checks.ok("Roundcube list shows seed uid", f"add_message_row({imap_seed_uid}," in listed_exec, imap_seed_uid)
        checks.ok("Roundcube list shows seed subject", seed_subject in listed_exec)

        status, show_page = client.show("show", "INBOX", imap_seed_uid)
        checks.check("Roundcube show status", status, 200)
        checks.ok("Roundcube show displays subject", seed_subject in show_page)
        checks.ok("Roundcube show decodes seed body", seed_marker in show_page and "Привет из SMTP." in show_page)
        checks.ok("Roundcube show sender", peer in show_page)
        status, preview_page = client.show("preview", "INBOX", imap_seed_uid, framed=True)
        checks.check("Roundcube preview status", status, 200)
        checks.ok("Roundcube preview displays body", seed_marker in preview_page and "Привет из SMTP." in preview_page)

        status, _, compose_page = client.get(
            "/?_task=mail&_action=compose&_token=" + urllib.parse.quote(client.request_token)
        )
        checks.check("Roundcube compose status", status, 200)
        compose_fields = hidden_inputs(compose_page)
        checks.ok("Roundcube compose id", bool(compose_fields.get("_id")), compose_fields.get("_id"))
        status, _, send_response = client.post(
            "/?_task=mail&_action=send",
            {
                "_token": client.request_token,
                "_task": "mail",
                "_action": "send",
                "_id": compose_fields.get("_id", ""),
                "_from": user,
                "_to": peer,
                "_cc": "",
                "_bcc": "",
                "_replyto": "",
                "_followupto": "",
                "_subject": cur_subject,
                "_message": cur_body,
                "_is_html": "0",
                "_charset": "UTF-8",
                "_draft_saveid": compose_fields.get("_draft_saveid", ""),
                "_keepformatting": "",
            },
            {"Referer": options.base_url.rstrip("/") + "/?_task=mail&_action=compose"},
        )
        checks.check("Roundcube send status", status, 200)
        checks.ok("Roundcube send confirmation", "sent_successfully" in send_response, send_response[:120])

        bob = imap_login(options.imap_host, options.imap_port, context, peer, accounts[options.peer], options.timeout)
        try:
            cur_uid = imap_search_uid(bob, "INBOX", cur_subject)
            cur_message = imap_fetch(bob, cur_uid)
            checks.check("peer IMAP subject from Roundcube", str(cur_message["subject"]), cur_subject)
            checks.ok("peer IMAP body from Roundcube", "Кириллица через Roundcube." in decoded_body(cur_message), decoded_body(cur_message)[:120])
            checks.ok("peer IMAP sender from Roundcube", user in str(cur_message["from"]), str(cur_message["from"]))
        finally:
            bob.logout()

        alice = imap_login(options.imap_host, options.imap_port, context, user, accounts[options.user], options.timeout)
        try:
            imap_search_uid(alice, "Sent", cur_subject)
            checks.ok("Roundcube stores copy in Sent", True, cur_subject)
        finally:
            alice.logout()

        status, _, sieve_page = client.get(
            "/?_task=settings&_action=plugin.managesieve&_token=" + urllib.parse.quote(client.request_token)
        )
        checks.check("Roundcube filters status", status, 200)
        sieve_env = page_env(sieve_page)
        checks.ok("Roundcube filters connected", not sieve_env.get("filterconnerror"), sieve_env.get("filterconnerror"))
        filtersets = sieve_env.get("filtersets") or {}
        checks.ok("Roundcube filters list scripts", bool(filtersets), filtersets)
        checks.ok("Roundcube filters current script", bool(sieve_env.get("currentset")), sieve_env.get("currentset"))
    except Exception as error:
        checks.ok("unexpected error", False, f"{type(error).__name__}: {error}")
    return checks.finish()


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--base-url", default="http://127.0.0.1:8080")
    parser.add_argument("--ca", required=True)
    parser.add_argument("--imap-host", default="127.0.0.1")
    parser.add_argument("--imap-port", type=int, default=143)
    parser.add_argument("--smtp-host", default="127.0.0.1")
    parser.add_argument("--smtp-port", type=int, default=25)
    parser.add_argument("--accounts", required=True)
    parser.add_argument("--domain", default="litterkeep.test")
    parser.add_argument("--user", default="alice")
    parser.add_argument("--peer", default="bob")
    parser.add_argument("--timeout", type=float, default=30)
    options = parser.parse_args()
    return run(options)


if __name__ == "__main__":
    raise SystemExit(main())
