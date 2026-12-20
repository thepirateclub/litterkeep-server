"""Живой прогон исходящей MX-маршрутизации на локальный подставной MX.

Фаза seed: активный Sieve redirect на peer-домен и отправка письма через
submission, что ставит durable job в исходящую очередь.
Фаза verify: после queue-drain --mx проверяет доставленное письмо у приёмника,
состав и порядок DNS-запросов и отчёт дренажа.
"""

import argparse
import smtplib
import ssl
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))

from sieve_wire import Sieve  # noqa: E402


def arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--phase", choices=["seed", "verify"], required=True)
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int)
    parser.add_argument("--sieve-port", type=int)
    parser.add_argument("--ca")
    parser.add_argument("--user", default="bob@example.test")
    parser.add_argument("--password-file")
    parser.add_argument("--recipient", default="someone@peer.test")
    parser.add_argument("--subject", default="mx outbound acceptance")
    parser.add_argument("--sink-dir")
    parser.add_argument("--dns-log")
    parser.add_argument("--report")
    return parser.parse_args()


def seed(options: argparse.Namespace) -> int:
    password = Path(options.password_file).read_text(encoding="utf-8").strip()
    script = ("redirect \"" + options.recipient + "\";\r\n").encode()
    sieve = Sieve(options.host, options.sieve_port)
    sieve.starttls(options.ca)
    sieve.authenticate(options.user, password)
    checked = sieve.literal("CHECKSCRIPT", script)
    if not checked[-1].startswith("OK"):
        print("FAIL CHECKSCRIPT отклонил скрипт: " + "; ".join(checked))
        sieve.close()
        return 1
    sieve.send('DELETESCRIPT "mx-redirect"')
    stored = sieve.literal('PUTSCRIPT "mx-redirect"', script)
    if not stored[-1].startswith("OK"):
        print("FAIL PUTSCRIPT отклонён: " + "; ".join(stored))
        sieve.close()
        return 1
    activated = sieve.send('SETACTIVE "mx-redirect"')
    if not activated[-1].startswith("OK"):
        print("FAIL SETACTIVE отклонён: " + "; ".join(activated))
        sieve.close()
        return 1
    sieve.close()
    print("PASS активный Sieve-скрипт с redirect установлен")

    message = "\r\n".join(
        [
            f"From: {options.user}",
            f"To: {options.user}",
            f"Subject: {options.subject}",
            "Date: Sun, 20 Dec 2026 06:00:00 +0300",
            "Message-ID: <mx-outbound-1@example.test>",
        ]
    ) + "\r\n\r\nbody of the mx outbound acceptance\r\n"

    context = ssl.create_default_context(cafile=options.ca)
    context.check_hostname = False
    smtp = smtplib.SMTP(options.host, options.port, timeout=20)
    smtp.ehlo()
    smtp.starttls(context=context)
    smtp.ehlo()
    smtp.login(options.user, password)
    smtp.sendmail(options.user, [options.user], message.encode())
    smtp.quit()
    print("PASS письмо отправлено через submission")
    return 0


def verify(options: argparse.Namespace) -> int:
    failures: list[str] = []

    def check(name: str, actual: object, expected: object) -> None:
        if actual != expected:
            failures.append(name)
            print(f"FAIL {name}: получено {actual!r}, ожидалось {expected!r}")
            return
        print(f"PASS {name}: {actual!r}")

    received = sorted(Path(options.sink_dir).glob("received-*.eml"))
    check("приёмник получил одно письмо", len(received), 1)
    subjects = [
        file.read_bytes().decode(errors="replace")
        for file in received
    ]
    check(
        "тема доставленного письма",
        any(f"Subject: {options.subject}" in body for body in subjects),
        True,
    )

    queries = Path(options.dns_log).read_text(encoding="utf-8").split()
    pairs = [
        (queries[index], queries[index + 1])
        for index in range(0, len(queries) - 1, 2)
    ]
    check("первый запрос это MX домена получателя", pairs[0] if pairs else None, ("peer.test", "15"))
    hosts = [name for name, qtype in pairs if qtype == "1"]
    check("адреса MX запрошены по порядку приоритета", hosts, ["mx-down.peer.test", "mx-up.peer.test"])

    report = Path(options.report).read_text(encoding="utf-8").strip()
    check("отчёт дренажа", report, "delivered=1 deferred=0 permanent_failures=0")

    print(f"ошибок: {len(failures)}")
    return 1 if failures else 0


def main() -> int:
    options = arguments()
    if options.phase == "seed":
        return seed(options)
    return verify(options)


if __name__ == "__main__":
    sys.exit(main())
