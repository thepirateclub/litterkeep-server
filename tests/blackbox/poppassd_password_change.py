"""Живой прогон POPPASSD: смена пароля по implicit TLS и границы диалога.

Сценарий независим от кода сервера: обычный TLS-клиент поверх сокета.
Запуск: python poppassd_password_change.py --port 1996 --ca server.der \
    --user bob@example.test --old-password old-password-1 --new-password brand-new-password
"""

import argparse
import socket
import ssl
import sys
from pathlib import Path

from cryptography import x509
from cryptography.hazmat.primitives import serialization


def arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, required=True)
    parser.add_argument("--ca", required=True, help="PEM или DER сертификат сервера")
    parser.add_argument("--server-name", default="localhost")
    parser.add_argument("--user", default="bob@example.test")
    parser.add_argument("--old-password", required=True)
    parser.add_argument("--new-password", required=True)
    parser.add_argument("--second-password", default="another-password")
    parser.add_argument("--disabled-user", default="carol@example.test")
    parser.add_argument("--disabled-password", default="carol-password-1")
    parser.add_argument("--unknown-user", default="nobody@example.test")
    return parser.parse_args()


def context(ca_path: Path) -> ssl.SSLContext:
    value = ssl.SSLContext(ssl.PROTOCOL_TLS_CLIENT)
    value.check_hostname = True
    value.verify_mode = ssl.CERT_REQUIRED
    raw = ca_path.read_bytes()
    if raw.startswith(b"-----BEGIN"):
        value.load_verify_locations(cadata=raw.decode())
        return value
    certificate = x509.load_der_x509_certificate(raw)
    pem = certificate.public_bytes(serialization.Encoding.PEM).decode()
    value.load_verify_locations(cadata=pem)
    return value


class Dialogue:
    """Одно TLS-соединение с построчным чтением ответов."""

    def __init__(self, options: argparse.Namespace) -> None:
        raw = socket.create_connection((options.host, options.port), timeout=10)
        self.sock = context(Path(options.ca)).wrap_socket(raw, server_hostname=options.server_name)
        self.sock.settimeout(10)
        self.buffer = b""

    def line(self) -> str:
        while b"\n" not in self.buffer:
            chunk = self.sock.recv(4096)
            if not chunk:
                raise AssertionError(f"соединение закрыто до полной строки: {self.buffer!r}")
            self.buffer += chunk
        head, self.buffer = self.buffer.split(b"\n", 1)
        return head.decode().rstrip("\r")

    def send(self, text: str) -> str:
        self.sock.sendall(text.encode() + b"\r\n")
        return self.line()

    def closed(self) -> bool:
        try:
            return self.sock.recv(4096) == b""
        except (ssl.SSLError, OSError):
            return True

    def close(self) -> None:
        try:
            self.sock.close()
        except OSError:
            pass


def main() -> int:
    options = arguments()
    failures: list[str] = []

    def check(name: str, actual: object, expected: object) -> None:
        if actual != expected:
            failures.append(f"{name}: получено {actual!r}, ожидалось {expected!r}")
            print(f"FAIL {name}: {actual!r}")
            return
        print(f"PASS {name}: {actual!r}")

    # Plaintext-клиент не должен получать приветствие: до TLS ответа нет.
    raw = socket.create_connection((options.host, options.port), timeout=10)
    raw.settimeout(5)
    raw.sendall(b"USER " + options.user.encode() + b"\r\n")
    try:
        plaintext = raw.recv(4096)
    except (socket.timeout, OSError):
        plaintext = b""
    check("plaintext без приветствия", plaintext, b"")
    raw.close()

    dialogue = Dialogue(options)
    check("приветствие", dialogue.line(), "+OK poppassd ready")
    check("USER", dialogue.send(f"USER {options.user}"), "+OK send PASS")
    check("PASS", dialogue.send(f"PASS {options.old_password}"), "+OK send NEWPASS")
    check("NEWPASS", dialogue.send(f"NEWPASS {options.new_password}"), "+OK password changed")
    check("закрытие после смены", dialogue.closed(), True)
    dialogue.close()

    dialogue = Dialogue(options)
    dialogue.line()
    dialogue.send(f"USER {options.user}")
    check("старый пароль отвергнут", dialogue.send(f"PASS {options.old_password}"), "-ERR authentication failed")
    dialogue.send(f"USER {options.user}")
    check("новый пароль принят", dialogue.send(f"PASS {options.new_password}"), "+OK send NEWPASS")
    check(
        "второй PASS как новый пароль",
        dialogue.send(f"PASS {options.second_password}"),
        "+OK password changed",
    )
    dialogue.close()

    dialogue = Dialogue(options)
    dialogue.line()
    dialogue.send(f"USER {options.disabled_user}")
    check(
        "выключенная запись отвергнута",
        dialogue.send(f"PASS {options.disabled_password}"),
        "-ERR authentication failed",
    )
    dialogue.send(f"USER {options.unknown_user}")
    check(
        "несуществующая запись отвергнута так же",
        dialogue.send("PASS whatever-password"),
        "-ERR authentication failed",
    )
    dialogue.send(f"USER {options.user}")
    check(
        "третий отказ закрывает сессию",
        dialogue.send("PASS wrong-password"),
        "-ERR too many failed attempts",
    )
    check("сессия закрыта по лимиту", dialogue.closed(), True)
    dialogue.close()

    dialogue = Dialogue(options)
    dialogue.line()
    check("PASS до USER", dialogue.send("PASS something"), "-ERR USER required")
    check("NEWPASS до входа", dialogue.send("NEWPASS something"), "-ERR authenticate first")
    check("неизвестная команда", dialogue.send("NOOP"), "-ERR unknown command")
    dialogue.send(f"USER {options.user}")
    dialogue.send(f"PASS {options.second_password}")
    check(
        "короткий новый пароль",
        dialogue.send("NEWPASS short"),
        "-ERR password length is out of range",
    )
    check("QUIT", dialogue.send("QUIT"), "+OK bye")
    dialogue.close()

    dialogue = Dialogue(options)
    dialogue.line()
    check(
        "слишком длинная строка",
        dialogue.send("USER " + "a" * 600),
        "-ERR command line too long",
    )
    dialogue.close()

    print(f"проверок: {19}, ошибок: {len(failures)}")
    return 1 if failures else 0


if __name__ == "__main__":
    sys.exit(main())
