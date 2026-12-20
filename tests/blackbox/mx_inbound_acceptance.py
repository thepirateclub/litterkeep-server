"""Живой прогон входящего MX-слушателя с позиции отдельного MTA.

Фаза submit: обычный SMTP без AUTH, проверка отсутствия AUTH и релея,
приём письма для локального получателя и отказ для неизвестного и внешнего.
Фаза verify: чтение доставленного письма через IMAP после перезапуска сервера.
"""

import argparse
import imaplib
import smtplib
import ssl
import sys
from pathlib import Path


def arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--phase", choices=["submit", "verify"], required=True)
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, required=True)
    parser.add_argument("--ca")
    parser.add_argument("--user", default="bob@example.test")
    parser.add_argument("--password-file")
    parser.add_argument("--sender", default="sender@remote.test")
    parser.add_argument("--subject", default="mx inbound acceptance")
    return parser.parse_args()


def submit(options: argparse.Namespace) -> int:
    failures: list[str] = []

    def check(name: str, actual: object, expected: object) -> None:
        if actual != expected:
            failures.append(f"{name}: получено {actual!r}, ожидалось {expected!r}")
            print(f"FAIL {name}: {actual!r}")
            return
        print(f"PASS {name}: {actual!r}")

    smtp = smtplib.SMTP(options.host, options.port, timeout=20)
    code, _ = smtp.ehlo()
    features = {name.lower() for name in smtp.esmtp_features}
    check("EHLO принят", code, 250)
    check("AUTH не объявляется", "auth" in features, False)
    check("STARTTLS не объявляется", "starttls" in features, False)

    code, _ = smtp.docmd("AUTH", "PLAIN")
    check("AUTH PLAIN отвергнут", code, 502)
    smtp.rset()

    smtp.mail(options.sender)
    code, _ = smtp.rcpt(options.user)
    check("локальный получатель принят", code, 250)

    smtp.rset()
    smtp.mail(options.sender)
    refused, _ = smtp.rcpt("stranger@example.test")
    check("неизвестный локальный получатель отвергнут", refused, 550)

    smtp.rset()
    smtp.mail(options.sender)
    refused, _ = smtp.rcpt("victim@remote.test")
    check("релей во внешний домен отвергнут", refused, 550)

    smtp.rset()
    smtp.mail(options.sender)
    smtp.rcpt(options.user)
    message = "\r\n".join(
        [
            f"From: {options.sender}",
            f"To: {options.user}",
            f"Subject: {options.subject}",
            "Date: Sun, 20 Dec 2026 05:30:00 +0300",
            "Message-ID: <mx-inbound-1@remote.test>",
        ]
    ) + "\r\n\r\nbody from an external mta\r\n"
    code, _ = smtp.data(message.encode())
    check("письмо принято", code, 250)
    smtp.quit()

    print(f"ошибок: {len(failures)}")
    return 1 if failures else 0


def verify(options: argparse.Namespace) -> int:
    if not options.password_file:
        print("FAIL нужен --password-file")
        return 1
    password = Path(options.password_file).read_text(encoding="utf-8").strip()
    context = ssl.create_default_context(cafile=options.ca)
    context.check_hostname = False
    client = imaplib.IMAP4(options.host, options.port)
    client.starttls(ssl_context=context)
    client.login(options.user, password)
    status, _ = client.select("INBOX", readonly=True)
    if status != "OK":
        print("FAIL INBOX не открыт")
        return 1
    status, data = client.search(None, "ALL")
    numbers = data[0].split() if status == "OK" and data and data[0] else []
    subjects: list[str] = []
    for number in numbers:
        status, payload = client.fetch(number, "(BODY.PEEK[HEADER.FIELDS (SUBJECT)])")
        if status != "OK":
            continue
        for part in payload:
            if isinstance(part, tuple):
                subjects.append(part[1].decode(errors="replace").split(":", 1)[-1].strip())
    client.logout()
    ok = options.subject in subjects
    print(
        f"PASS письмо найдено в INBOX: {subjects}"
        if ok
        else f"FAIL письма нет в INBOX: {subjects}"
    )
    return 0 if ok else 1


def main() -> int:
    options = arguments()
    if options.phase == "submit":
        return submit(options)
    return verify(options)


if __name__ == "__main__":
    sys.exit(main())
