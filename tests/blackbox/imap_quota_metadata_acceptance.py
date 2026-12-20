"""Живой прогон IMAP QUOTA (RFC 9208) и METADATA (RFC 5464) по сети.

Фаза live: CAPABILITY, GETQUOTA, GETQUOTAROOT, отказ SETQUOTA, APPEND в
пределах квоты и сверх неё, SETMETADATA и GETMETADATA для /private/ и
/shared/, лимиты значения и числа записей, удаление записи.
Фаза verify: записи METADATA читаются после перезапуска процесса.
"""

import argparse
import base64
import socket
import ssl
import sys
from pathlib import Path


class Imap:
    """Минимальный клиент IMAP: STARTTLS, AUTHENTICATE PLAIN, tagged-команды."""

    def __init__(self, host: str, port: int) -> None:
        self.sock = socket.create_connection((host, port), timeout=20)
        self.sock.settimeout(20)
        self.buffer = b""
        self.counter = 0
        self.greeting = self.read_until_tag("")

    def read_line(self) -> str:
        while b"\r\n" not in self.buffer:
            chunk = self.sock.recv(65536)
            if not chunk:
                raise AssertionError("сервер закрыл соединение")
            self.buffer += chunk
        line, self.buffer = self.buffer.split(b"\r\n", 1)
        return line.decode(errors="replace")

    def read_until_tag(self, tag: str) -> list[str]:
        lines: list[str] = []
        while True:
            line = self.read_line()
            if line.endswith("}") and "{" in line:
                size = int(line[line.rindex("{") + 1:-1])
                while len(self.buffer) < size + 2:
                    self.buffer += self.sock.recv(65536)
                payload = self.buffer[:size]
                self.buffer = self.buffer[size + 2:]
                lines.append(line + "\n" + payload.decode(errors="replace"))
                continue
            lines.append(line)
            if tag and line.startswith(tag + " "):
                return lines
            if not tag and line.startswith("*"):
                return lines

    def command(self, text: str) -> tuple[str, list[str]]:
        self.counter += 1
        tag = f"A{self.counter}"
        self.sock.sendall(f"{tag} {text}\r\n".encode())
        lines = self.read_until_tag(tag)
        return lines[-1].split(" ", 1)[1], lines[:-1]

    def starttls(self, ca: str) -> None:
        status, _ = self.command("STARTTLS")
        if not status.startswith("OK"):
            raise AssertionError("STARTTLS отклонён: " + status)
        context = ssl.create_default_context(cafile=ca)
        context.check_hostname = False
        self.sock = context.wrap_socket(self.sock)
        self.buffer = b""

    def login(self, user: str, password: str) -> None:
        token = base64.b64encode(f"\0{user}\0{password}".encode()).decode()
        status, _ = self.command('AUTHENTICATE PLAIN "' + token + '"')
        if not status.startswith("OK"):
            raise AssertionError("вход отклонён: " + status)

    def command_literal(self, text: str, payload: bytes) -> tuple[str, list[str]]:
        """Команда с синхронным литералом: заголовок, подтверждение, данные."""
        self.counter += 1
        tag = f"A{self.counter}"
        self.sock.sendall(f"{tag} {text} {{{len(payload)}}}\r\n".encode())
        continuation = self.read_line()
        if not continuation.startswith("+"):
            return self.status_of(continuation), []
        self.sock.sendall(payload + b"\r\n")
        lines = self.read_until_tag(tag)
        return self.status_of(lines[-1]), lines[:-1]

    @staticmethod
    def status_of(line: str) -> str:
        parts = line.split(" ", 1)
        return parts[1] if len(parts) == 2 else line

    def append(self, mailbox: str, message: bytes) -> str:
        self.counter += 1
        tag = f"A{self.counter}"
        self.sock.sendall(f"{tag} APPEND {mailbox} {{{len(message)}}}\r\n".encode())
        continuation = self.read_line()
        if not continuation.startswith("+"):
            return continuation
        self.sock.sendall(message + b"\r\n")
        lines = self.read_until_tag(tag)
        return lines[-1].split(" ", 1)[1]

    def close(self) -> None:
        try:
            self.sock.close()
        except OSError:
            pass


def arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--phase", choices=["live", "verify"], required=True)
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, required=True)
    parser.add_argument("--ca", required=True)
    parser.add_argument("--user", default="bob@example.test")
    parser.add_argument("--password-file", required=True)
    return parser.parse_args()


def connect(options: argparse.Namespace) -> Imap:
    password = Path(options.password_file).read_text(encoding="utf-8").strip()
    client = Imap(options.host, options.port)
    client.starttls(options.ca)
    client.login(options.user, password)
    return client


def message(size: int, marker: str) -> bytes:
    headers = "\r\n".join(
        [
            "From: bob@example.test",
            "To: bob@example.test",
            f"Subject: {marker}",
            "Date: Sun, 20 Dec 2026 08:00:00 +0300",
        ]
    )
    body = "x" * max(size - len(headers) - 4, 1)
    return (headers + "\r\n\r\n" + body + "\r\n").encode()


def live(options: argparse.Namespace) -> int:
    failures: list[str] = []

    def check(name: str, actual: object, expected: object) -> None:
        if actual != expected:
            failures.append(name)
            print(f"FAIL {name}: получено {actual!r}, ожидалось {expected!r}")
            return
        print(f"PASS {name}: {actual!r}")

    client = connect(options)

    status, untagged = client.command("CAPABILITY")
    capabilities = " ".join(untagged)
    check("QUOTA в CAPABILITY", "QUOTA" in capabilities, True)
    check("METADATA в CAPABILITY", "METADATA" in capabilities, True)

    status, untagged = client.command('GETQUOTA ""')
    check("GETQUOTA отвечает", status, "OK GETQUOTA completed")
    check("пустой отчёт квоты", untagged, ['* QUOTA "" (STORAGE 0 8)'])

    status, untagged = client.command('GETQUOTAROOT "INBOX"')
    check("GETQUOTAROOT отвечает", status, "OK GETQUOTAROOT completed")
    check("корень квоты", untagged[0], '* QUOTAROOT "INBOX" ""')

    status, _ = client.command('SETQUOTA "" (STORAGE 100)')
    check("SETQUOTA отвергнут", status, "NO SETQUOTA is not permitted")

    small = message(2000, "quota within")
    status = client.append("INBOX", small)
    check("APPEND в пределах квоты", status.startswith("OK [APPENDUID"), True)

    status, untagged = client.command('GETQUOTA ""')
    check("использование после APPEND", untagged, ['* QUOTA "" (STORAGE 2 8)'])

    large = message(20000, "quota over")
    status = client.append("INBOX", large)
    check("APPEND сверх квоты отвергнут", status, "NO APPEND failed")

    status, untagged = client.command('GETQUOTA ""')
    check("использование не изменилось", untagged, ['* QUOTA "" (STORAGE 2 8)'])

    status, _ = client.command('SETMETADATA "INBOX" (/private/comment "hello")')
    check("SETMETADATA private", status, "OK SETMETADATA completed")

    status, _ = client.command('SETMETADATA "INBOX" (/shared/comment "shared value")')
    check("SETMETADATA shared", status, "OK SETMETADATA completed")

    status, untagged = client.command('GETMETADATA "INBOX" (/private/comment /shared/comment)')
    check("GETMETADATA отвечает", status, "OK GETMETADATA completed")
    check(
        "обе записи прочитаны",
        untagged,
        ['* METADATA "INBOX" ("/private/comment" "hello" "/shared/comment" "shared value")'],
    )

    status, untagged = client.command('GETMETADATA "INBOX" (/private/missing)')
    check("неизвестная запись", untagged, ['* METADATA "INBOX" LIST ()'])

    status, _ = client.command_literal('SETMETADATA "INBOX" (/private/big', b"y" * 5000)
    check("литерал в SETMETADATA не принимается", status, "BAD invalid command syntax")

    big = "y" * 5000
    status, _ = client.command('SETMETADATA "INBOX" (/private/big "' + big + '")')
    check("слишком большое значение", status, "NO [METADATA TOOBIG] metadata value is not accepted")

    for index in range(62):
        status, _ = client.command(f'SETMETADATA "INBOX" (/private/extra{index} "v")')
        if not status.startswith("OK"):
            failures.append("запись в пределах лимита")
            print("FAIL запись в пределах лимита: " + status)
            break
    status, _ = client.command('SETMETADATA "INBOX" (/private/overflow "v")')
    check("лимит числа записей", status, "NO [METADATA TOOMANY] entry limit reached")

    status, _ = client.command('SETMETADATA "INBOX" (/private/comment NIL)')
    check("удаление записи", status, "OK SETMETADATA completed")
    status, untagged = client.command('GETMETADATA "INBOX" (/private/comment)')
    check("удалённая запись отсутствует", untagged, ['* METADATA "INBOX" LIST ()'])

    status, _ = client.command('GETMETADATA "Missing" (/private/comment)')
    check("несуществующий ящик", status, "NO [NONEXISTENT] mailbox does not exist")

    client.close()
    print(f"ошибок: {len(failures)}")
    return 1 if failures else 0


def verify(options: argparse.Namespace) -> int:
    failures: list[str] = []

    def check(name: str, actual: object, expected: object) -> None:
        if actual != expected:
            failures.append(name)
            print(f"FAIL {name}: получено {actual!r}, ожидалось {expected!r}")
            return
        print(f"PASS {name}: {actual!r}")

    client = connect(options)
    status, untagged = client.command('GETMETADATA "INBOX" (/shared/comment /private/extra0)')
    check("записи пережили перезапуск", status, "OK GETMETADATA completed")
    check(
        "значения после перезапуска",
        untagged,
        ['* METADATA "INBOX" ("/shared/comment" "shared value" "/private/extra0" "v")'],
    )
    status, untagged = client.command('GETQUOTA ""')
    check("квота после перезапуска", untagged, ['* QUOTA "" (STORAGE 2 8)'])
    client.close()
    print(f"ошибок: {len(failures)}")
    return 1 if failures else 0


def main() -> int:
    options = arguments()
    if options.phase == "live":
        return live(options)
    return verify(options)


if __name__ == "__main__":
    sys.exit(main())
