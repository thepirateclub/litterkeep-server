"""Живой прогон DKIM: подпись на исходящей доставке и независимая проверка.

Шаги: установить активный Sieve-скрипт с redirect на внешний домен через
ManageSieve, отправить письмо локальному получателю, дождаться файла от
локального приёмника (tests/blackbox/smtp_sink.py) и проверить подпись
верификатором (tests/blackbox/dkim_verify.py). Изменение тела должно ломать
подпись.
"""

import argparse
import smtplib
import ssl
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))

from dkim_verify import verify  # noqa: E402
from sieve_wire import Sieve  # noqa: E402


def arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--smtp-port", type=int, required=True)
    parser.add_argument("--sieve-port", type=int, required=True)
    parser.add_argument("--ca", required=True)
    parser.add_argument("--user", default="bob@example.test")
    parser.add_argument("--password", required=True)
    parser.add_argument("--recipient", default="someone@peer.test")
    parser.add_argument("--sink-dir", required=True)
    parser.add_argument("--record", required=True)
    return parser.parse_args()


def main() -> int:
    options = arguments()
    sink = Path(options.sink_dir)
    for stale in sink.glob("received-*.eml"):
        stale.unlink()

    script = ('redirect "' + options.recipient + '"\r\n').encode()
    sieve = Sieve(options.host, options.sieve_port)
    sieve.starttls(options.ca)
    sieve.authenticate(options.user, options.password)

    checked = sieve.literal("CHECKSCRIPT", script)
    if not checked[-1].startswith("OK"):
        print("FAIL CHECKSCRIPT отклонил скрипт: " + "; ".join(checked))
        sieve.close()
        return 1
    print("PASS CHECKSCRIPT принял скрипт с redirect")

    sieve.send('DELETESCRIPT "dkim-redirect"')
    stored = sieve.literal('PUTSCRIPT "dkim-redirect"', script)
    if not stored[-1].startswith("OK"):
        print("FAIL PUTSCRIPT отклонён: " + "; ".join(stored))
        sieve.close()
        return 1
    activated = sieve.send('SETACTIVE "dkim-redirect"')
    if not activated[-1].startswith("OK"):
        print("FAIL SETACTIVE отклонён: " + "; ".join(activated))
        sieve.close()
        return 1
    print("PASS активный Sieve-скрипт с redirect установлен")
    sieve.close()

    message = "\r\n".join(
        [
            f"From: {options.user}",
            f"To: {options.user}",
            "Subject: dkim live acceptance",
            "Date: Sun, 20 Dec 2026 05:00:00 +0300",
            "Message-ID: <dkim-live-1@example.test>",
            "MIME-Version: 1.0",
            "Content-Type: text/plain; charset=us-ascii",
        ]
    ) + "\r\n\r\nbody of the dkim live acceptance\r\n"

    context = ssl.create_default_context(cafile=options.ca)
    context.check_hostname = False
    smtp = smtplib.SMTP(options.host, options.smtp_port, timeout=20)
    smtp.ehlo()
    smtp.starttls(context=context)
    smtp.ehlo()
    smtp.login(options.user, options.password)
    smtp.sendmail(options.user, [options.user], message.encode())
    smtp.quit()

    deadline = time.time() + 60
    stored_file: Path | None = None
    while time.time() < deadline:
        found = sorted(sink.glob("received-*.eml"))
        if found:
            stored_file = found[0]
            break
        time.sleep(1)
    if stored_file is None:
        print("FAIL приёмник не получил письмо")
        return 1

    record = Path(options.record).read_text(encoding="utf-8")
    record = record.split('"', 2)[1] if '"' in record else record
    received = stored_file.read_bytes()
    ok, problems = verify(received, record)
    print(
        "PASS подпись доставленного письма проверена"
        if ok
        else "FAIL " + "; ".join(problems)
    )

    tampered = received.replace(b"body of the dkim live acceptance", b"tampered body")
    ok_tampered, tampered_problems = verify(tampered, record)
    reason_is_signature = any(
        "bh" in problem or "подпись" in problem for problem in tampered_problems
    )
    print(
        "PASS изменённое тело ломает подпись: " + "; ".join(tampered_problems)
        if not ok_tampered and reason_is_signature
        else "FAIL изменённое тело: " + "; ".join(tampered_problems)
    )

    return 0 if ok and not ok_tampered and reason_is_signature else 1


if __name__ == "__main__":
    raise SystemExit(main())
