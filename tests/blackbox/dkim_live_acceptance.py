"""Живой прогон DKIM: подпись на исходящей доставке и независимая проверка.

Шаги: установить активный Sieve-скрипт с redirect на внешний домен через
ManageSieve, отправить письмо локальному получателю, дождаться файла от
локального приёмника (tests/blackbox/smtp_sink.py) и проверить подпись
верификатором (tests/blackbox/dkim_verify.py). Изменение тела должно ломать
подпись.
"""

import argparse
import base64
import smtplib
import socket
import ssl
import sys
import time
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))

from dkim_verify import verify  # noqa: E402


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


class Sieve:
    """Минимальный клиент ManageSieve: STARTTLS, PLAIN, литералы, SETACTIVE."""

    def __init__(self, options: argparse.Namespace) -> None:
        self.sock = socket.create_connection((options.host, options.sieve_port), timeout=20)
        self.sock.settimeout(20)
        self.buffer = b""
        self.read_response()

    def read_line(self) -> str:
        while b"\r\n" not in self.buffer:
            chunk = self.sock.recv(4096)
            if not chunk:
                raise AssertionError("ManageSieve закрыл соединение")
            self.buffer += chunk
        line, self.buffer = self.buffer.split(b"\r\n", 1)
        return line.decode(errors="replace")

    def read_response(self) -> list[str]:
        lines: list[str] = []
        while True:
            line = self.read_line()
            lines.append(line)
            if line.startswith(("OK", "NO", "BYE")):
                return lines

    def send(self, command: str) -> list[str]:
        self.sock.sendall(command.encode() + b"\r\n")
        return self.read_response()

    def literal(self, command: str, source: bytes) -> list[str]:
        """Команда с литералом: заголовок, подтверждение сервера, затем данные."""
        self.sock.sendall(f"{command} {{{len(source)}}}\r\n".encode())
        ack = self.read_response()
        if not ack[-1].startswith("OK"):
            return ack
        self.sock.sendall(source + b"\r\n")
        return self.read_response()

    def starttls(self, ca: str) -> None:
        response = self.send("STARTTLS")
        if not response[-1].startswith("OK"):
            raise AssertionError(f"STARTTLS отклонён: {response}")
        context = ssl.create_default_context(cafile=ca)
        context.check_hostname = False
        self.sock = context.wrap_socket(self.sock)
        self.buffer = b""
        self.read_response()

    def authenticate(self, user: str, password: str) -> None:
        token = base64.b64encode(f"\0{user}\0{password}".encode()).decode()
        response = self.send('AUTHENTICATE "PLAIN" "' + token + '"')
        if not response[-1].startswith("OK"):
            raise AssertionError(f"AUTHENTICATE отклонён: {response}")

    def close(self) -> None:
        try:
            self.sock.close()
        except OSError:
            pass


def main() -> int:
    options = arguments()
    sink = Path(options.sink_dir)
    for stale in sink.glob("received-*.eml"):
        stale.unlink()

    script = ('redirect "' + options.recipient + '";\r\n').encode()
    sieve = Sieve(options)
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
