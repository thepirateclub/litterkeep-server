"""Живой прогон хуков: внешний фильтр LKH1 против работающего сервера.

Клиент независим от кода сервера: smtplib и imaplib. Фильтр запускается
отдельным процессом (tests/blackbox/hook_filter.py) и управляется файлом режима.
"""

import argparse
import imaplib
import smtplib
import ssl
import sys
from pathlib import Path


def arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--smtp-port", type=int, required=True)
    parser.add_argument("--imap-port", type=int, required=True)
    parser.add_argument("--ca", required=True)
    parser.add_argument("--user", default="bob@example.test")
    parser.add_argument("--password", required=True)
    parser.add_argument("--filter-log", required=True)
    parser.add_argument("--mode-file", required=True)
    return parser.parse_args()


def context(options: argparse.Namespace) -> ssl.SSLContext:
    value = ssl.create_default_context(cafile=options.ca)
    value.check_hostname = False
    return value


class Client:
    def __init__(self, options: argparse.Namespace) -> None:
        self.options = options
        self.failures: list[str] = []

    def check(self, name: str, actual: object, expected: object) -> None:
        if actual != expected:
            self.failures.append(f"{name}: получено {actual!r}, ожидалось {expected!r}")
            print(f"FAIL {name}: {actual!r}")
            return
        print(f"PASS {name}: {actual!r}")

    def send(self, sender: str, subject: str, header: str = "", helo: str = "client.example.test") -> tuple[str, int]:
        lines = [
            f"From: {sender}",
            f"To: {self.options.user}",
            f"Subject: {subject}",
        ]
        if header:
            lines.append(header)
        message = "\r\n".join(lines) + "\r\n\r\nbody of " + subject + "\r\n"
        smtp = None
        try:
            smtp = smtplib.SMTP(
                self.options.host,
                self.options.smtp_port,
                local_hostname=helo,
                timeout=20,
            )
            smtp.ehlo()
            smtp.starttls(context=context(self.options))
            smtp.ehlo()
            smtp.login(self.options.user, self.options.password)
            smtp.sendmail(sender, [self.options.user], message.encode())
            return "ok", 0
        except smtplib.SMTPRecipientsRefused as error:
            codes = sorted({code for code, _ in error.recipients.values()})
            return "error", codes[0] if codes else 0
        except smtplib.SMTPResponseException as error:
            return "error", error.smtp_code
        except smtplib.SMTPException as error:
            return "error", getattr(error, "smtp_code", 0)
        finally:
            if smtp is not None:
                try:
                    smtp.quit()
                except smtplib.SMTPException:
                    pass

    def subjects(self, mailbox: str) -> list[str]:
        client = imaplib.IMAP4(self.options.host, self.options.imap_port)
        try:
            client.starttls(ssl_context=context(self.options))
            client.login(self.options.user, self.options.password)
            status, _ = client.select(mailbox, readonly=True)
            if status != "OK":
                return []
            status, data = client.search(None, "ALL")
            if status != "OK" or not data or not data[0]:
                return []
            found: list[str] = []
            for number in data[0].split():
                status, payload = client.fetch(number, "(BODY.PEEK[HEADER.FIELDS (SUBJECT)])")
                if status != "OK":
                    continue
                for part in payload:
                    if isinstance(part, tuple):
                        text = part[1].decode(errors="replace")
                        found.append(text.split(":", 1)[-1].strip())
            return found
        finally:
            try:
                client.logout()
            except imaplib.IMAP4.error:
                pass


def main() -> int:
    options = arguments()
    client = Client(options)
    log = Path(options.filter_log)
    mode_file = Path(options.mode_file)

    mode_file.write_text("normal", encoding="utf-8")

    result, code = client.send("bob@example.test", "hook-normal")
    client.check("обычная доставка принята", (result, code), ("ok", 0))

    result, code = client.send("bob@example.test", "hook-quarantine", "X-Filter: quarantine")
    client.check("карантин на data_end принят", (result, code), ("ok", 0))

    result, code = client.send("bob@example.test", "hook-reject", "X-Filter: reject")
    client.check("reject на data_end", (result, code), ("error", 550))

    result, code = client.send("bob@example.test", "hook-tempfail", "X-Filter: tempfail")
    client.check("tempfail на data_end", (result, code), ("error", 451))

    result, code = client.send("bob@example.test", "hook-rcpt-reject", helo="reject.example.test")
    client.check("reject на rcpt_to", (result, code), ("error", 550))

    result, code = client.send("bob@example.test", "hook-rcpt-tempfail", helo="temp.example.test")
    client.check("tempfail на rcpt_to", (result, code), ("error", 451))

    result, code = client.send("bob@example.test", "hook-rcpt-quarantine", helo="quar.example.test")
    client.check("quarantine вне data_end не блокирует", (result, code), ("ok", 0))

    inbox = client.subjects("INBOX")
    junk = client.subjects("Junk")
    client.check("обычное письмо в INBOX", "hook-normal" in inbox, True)
    client.check("карантинное письмо в Junk", "hook-quarantine" in junk, True)
    client.check("карантинное письмо не в INBOX", "hook-quarantine" in inbox, False)
    client.check(
        "quarantine на rcpt_to доставлен как обычный",
        "hook-rcpt-quarantine" in inbox,
        True,
    )
    client.check("отклонённые письма не доставлены", "hook-reject" in inbox, False)

    before = log.read_text(encoding="utf-8").count("connect") if log.exists() else 0
    mode_file.write_text("broken", encoding="utf-8")
    codes = []
    for index in range(7):
        result, code = client.send("bob@example.test", f"hook-broken-{index}")
        codes.append(code)
    client.check("недоступный фильтр даёт 451", set(codes), {451})
    after = log.read_text(encoding="utf-8").count("connect") if log.exists() else 0
    client.check("размыкание цепи после 5 отказов", after - before, 5)
    mode_file.write_text("normal", encoding="utf-8")

    print(f"ошибок: {len(client.failures)}")
    return 1 if client.failures else 0


if __name__ == "__main__":
    sys.exit(main())
