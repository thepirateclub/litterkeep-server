"""Общие помощники живых проверок эксплуатационной готовности."""

from __future__ import annotations

import hashlib
import imaplib
import os
import socket
import ssl
import subprocess
import time
from pathlib import Path

BINARY = "/usr/local/bin/litterkeep-server"
DATA_DIR = Path("/var/lib/litterkeep")
CONFIG_PATH = DATA_DIR / "server.conf"
TLS_DIR = Path("/etc/litterkeep/tls")
CA_PATH = TLS_DIR / "ca.pem"
SERVER_NAME = "mail.litterkeep.test"
UNIT = "litterkeep-server"
POPPASSD_UNIT = "litterkeep-server-poppassd"


class Checks:
    """Считает и печатает проверки одной фазы приёмки."""

    def __init__(self, title: str):
        self.title = title
        self.failures: list[str] = []
        self.passed = 0

    def check(self, name: str, actual: object, expected: object) -> None:
        if actual == expected:
            self.passed += 1
            print(f"PASS {name}: {actual!r}")
            return
        message = f"{name}: получено {actual!r}, ожидалось {expected!r}"
        self.failures.append(message)
        print(f"FAIL {message}")

    def ok(self, name: str, condition: bool, detail: object = None) -> None:
        if condition:
            self.passed += 1
            suffix = "" if detail is None else f": {detail!r}"
            print(f"PASS {name}{suffix}")
            return
        suffix = "" if detail is None else f": {detail!r}"
        message = f"{name}{suffix}"
        self.failures.append(message)
        print(f"FAIL {message}")

    def finish(self) -> int:
        print(f"{self.title}: passed={self.passed} failed={len(self.failures)}")
        for failure in self.failures:
            print(f"  - {failure}")
        return 1 if self.failures else 0


def run(
    arguments: list[str],
    *,
    input_text: str | None = None,
    check: bool = True,
    timeout: float = 120,
) -> subprocess.CompletedProcess[str]:
    completed = subprocess.run(
        arguments,
        input=input_text,
        text=True,
        capture_output=True,
        timeout=timeout,
    )
    if check and completed.returncode != 0:
        raise AssertionError(
            f"command failed ({completed.returncode}): {' '.join(arguments)}\n"
            f"stdout: {completed.stdout}\nstderr: {completed.stderr}"
        )
    return completed


def runtime(*arguments: str, data_dir: Path = DATA_DIR, check: bool = True) -> str:
    completed = run(
        [BINARY, "runtime", *arguments, "--data-dir", str(data_dir)],
        check=check,
    )
    return completed.stdout


def systemctl(*arguments: str, check: bool = True) -> subprocess.CompletedProcess[str]:
    return run(["systemctl", *arguments], check=check)


def wait_until(
    predicate,
    *,
    timeout: float = 20,
    interval: float = 0.2,
    description: str = "condition",
) -> None:
    deadline = time.monotonic() + timeout
    while True:
        if predicate():
            return
        if time.monotonic() >= deadline:
            raise AssertionError(f"timeout waiting for {description}")
        time.sleep(interval)


def load_accounts(path: Path) -> dict[str, str]:
    accounts: dict[str, str] = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        name, separator, password = line.partition("\t")
        if separator and name and password:
            accounts[name] = password
    return accounts


def read_password(path: Path) -> str:
    return path.read_text(encoding="utf-8").strip()


def write_config(text: str) -> None:
    import pwd

    CONFIG_PATH.write_text(text, encoding="utf-8")
    info = pwd.getpwnam("litterkeep")
    os.chown(CONFIG_PATH, info.pw_uid, info.pw_gid)
    os.chmod(CONFIG_PATH, 0o640)


def config_text(**overrides: object) -> str:
    values: dict[str, object] = {
        "log_file": "logs/server.log",
        "log_level": "info",
        "max_sessions": 64,
        "max_sessions_per_ip": 16,
        "connection_rate_limit": 1000,
        "connection_rate_window_seconds": 60,
        "auth_failure_limit": 10,
        "auth_failure_window_seconds": 300,
        "auth_block_seconds": 10,
    }
    values.update(overrides)
    return "".join(f"{key} = {value}\n" for key, value in values.items())


def healthy() -> bool:
    completed = run(
        [BINARY, "runtime", "health", "--data-dir", str(DATA_DIR)],
        check=False,
        timeout=10,
    )
    return completed.returncode == 0 and completed.stdout.startswith("HEALTH ok")


def active_state(unit: str = UNIT) -> str:
    return systemctl("is-active", unit, check=False).stdout.strip()


def wait_active(unit: str = UNIT, timeout: float = 25) -> None:
    wait_until(
        lambda: active_state(unit) == "active",
        timeout=timeout,
        description=f"{unit} active",
    )


def start_service(config: str | None = None, unit: str = UNIT) -> None:
    if config is not None:
        write_config(config)
    systemctl("start", unit)
    if unit == UNIT:
        wait_until(healthy, timeout=25, description="health ok")
    else:
        wait_active(unit, timeout=25)


def stop_service(unit: str = UNIT, timeout: float = 25) -> None:
    systemctl("stop", unit)
    wait_until(
        lambda: active_state(unit) in ("inactive", "failed"),
        timeout=timeout,
        description=f"{unit} stopped",
    )


def restart_service(config: str | None = None) -> None:
    if config is not None:
        write_config(config)
    systemctl("restart", UNIT)
    wait_until(healthy, timeout=25, description="restarted service health ok")


def metrics(data_dir: Path = DATA_DIR) -> dict[str, float]:
    output = runtime("metrics", data_dir=data_dir)
    result: dict[str, float] = {}
    for line in output.splitlines():
        if not line or line.startswith("#"):
            continue
        name, separator, value = line.rpartition(" ")
        if separator != " " or not name:
            raise AssertionError(f"malformed metrics line: {line!r}")
        result[name] = float(value)
    return result


def prometheus_shape_errors(output: str) -> list[str]:
    kinds: dict[str, set[str]] = {}
    for line in output.splitlines():
        if line.startswith("# HELP "):
            kinds.setdefault(line.split()[2], set()).add("HELP")
        elif line.startswith("# TYPE "):
            kinds.setdefault(line.split()[2], set()).add("TYPE")
        elif line.strip():
            name = line.split("{", 1)[0].split(" ", 1)[0]
            kinds.setdefault(name, set()).add("SAMPLE")
    return sorted(
        name for name, seen in kinds.items() if seen != {"HELP", "TYPE", "SAMPLE"}
    )


def tls_context(ca: Path = CA_PATH) -> ssl.SSLContext:
    context = ssl.create_default_context(cafile=str(ca))
    if context.verify_mode != ssl.CERT_REQUIRED or not context.check_hostname:
        raise AssertionError("TLS context is not in strict verification mode")
    return context


def cert_fingerprint(path: Path) -> str:
    text = Path(path).read_text(encoding="utf-8")
    begin = text.index("-----BEGIN CERTIFICATE-----")
    end = text.index("-----END CERTIFICATE-----", begin) + len(
        "-----END CERTIFICATE-----"
    )
    der = ssl.PEM_cert_to_DER_cert(text[begin:end])
    return hashlib.sha256(der).hexdigest()


class LineSocket:
    """Строчный клиент поверх сырого или TLS-сокета."""

    def __init__(self, sock: socket.socket):
        self.sock = sock
        self.buffer = b""

    @classmethod
    def connect(
        cls,
        port: int,
        *,
        host: str = "127.0.0.1",
        source: str | None = None,
        timeout: float = 10,
    ) -> "LineSocket":
        if source is None:
            raw = socket.create_connection((host, port), timeout=timeout)
        else:
            raw = socket.create_connection(
                (host, port), timeout=timeout, source_address=(source, 0)
            )
        raw.settimeout(timeout)
        return cls(raw)

    def line(self, timeout: float = 10) -> str:
        self.sock.settimeout(timeout)
        while b"\n" not in self.buffer:
            chunk = self.sock.recv(4096)
            if not chunk:
                raise EOFError(
                    f"peer closed before a complete line: {self.buffer!r}"
                )
            self.buffer += chunk
        head, self.buffer = self.buffer.split(b"\n", 1)
        return head.decode("utf-8", errors="replace").rstrip("\r")

    def lines_until(self, prefix: str, timeout: float = 10) -> list[str]:
        collected: list[str] = []
        while True:
            current = self.line(timeout)
            collected.append(current)
            if current.startswith(prefix):
                return collected

    def send(self, text: str) -> None:
        self.sock.sendall(text.encode("utf-8") + b"\r\n")

    def upgrade(self, context: ssl.SSLContext, server_name: str) -> ssl.SSLSocket:
        wrapped = context.wrap_socket(self.sock, server_hostname=server_name)
        self.sock = wrapped
        return wrapped

    def closed_by_peer(self, timeout: float = 3) -> bool:
        self.sock.settimeout(timeout)
        try:
            data = self.sock.recv(4096)
        except ssl.SSLError:
            return True
        except ConnectionResetError:
            return True
        except (socket.timeout, TimeoutError):
            return False
        except OSError:
            return True
        if data == b"":
            return True
        self.buffer += data
        return False

    def close(self) -> None:
        try:
            self.sock.close()
        except OSError:
            pass


def probe_tls(
    protocol: str,
    port: int,
    *,
    ca: Path = CA_PATH,
    server_name: str = SERVER_NAME,
    host: str = "127.0.0.1",
) -> dict[str, object]:
    """Поднимает STARTTLS, строго проверяет цепочку и имя, возвращает leaf."""
    connection = LineSocket.connect(port, host=host)
    try:
        if protocol == "smtp":
            greeting = connection.line()
            if not greeting.startswith("220 "):
                raise AssertionError(f"unexpected SMTP greeting: {greeting!r}")
            connection.send("EHLO tls-probe")
            connection.lines_until("250 ")
            connection.send("STARTTLS")
            reply = connection.line()
            if not reply.startswith("220 "):
                raise AssertionError(f"unexpected SMTP STARTTLS reply: {reply!r}")
        elif protocol == "imap":
            greeting = connection.line()
            if not greeting.startswith("* OK "):
                raise AssertionError(f"unexpected IMAP greeting: {greeting!r}")
            connection.send("a1 STARTTLS")
            while True:
                reply = connection.line()
                if reply.startswith("a1 "):
                    if not reply.startswith("a1 OK"):
                        raise AssertionError(
                            f"unexpected IMAP STARTTLS reply: {reply!r}"
                        )
                    break
        elif protocol == "pop3":
            greeting = connection.line()
            if not greeting.startswith("+OK"):
                raise AssertionError(f"unexpected POP3 greeting: {greeting!r}")
            connection.send("STLS")
            reply = connection.line()
            if not reply.startswith("+OK"):
                raise AssertionError(f"unexpected POP3 STLS reply: {reply!r}")
        elif protocol == "managesieve":
            while not connection.line().startswith("OK "):
                pass
            connection.send("STARTTLS")
            reply = connection.line()
            if reply != 'OK "begin TLS"':
                raise AssertionError(
                    f"unexpected ManageSieve STARTTLS reply: {reply!r}"
                )
        else:
            raise AssertionError(f"unknown protocol: {protocol}")
        wrapped = connection.upgrade(tls_context(ca), server_name)
        certificate = wrapped.getpeercert()
        der = wrapped.getpeercert(binary_form=True)
        subject = {
            attribute[0]: attribute[1]
            for rdn in certificate.get("subject", ())
            for attribute in rdn
        }
        return {
            "fingerprint": hashlib.sha256(der).hexdigest(),
            "subject": subject,
            "san": certificate.get("subjectAltName", ()),
            "version": wrapped.version(),
        }
    finally:
        connection.close()


def wrong_hostname_rejected(port: int = 25, name: str = "wrong.invalid") -> bool:
    """Подтверждает, что клиент с заведомо чужим именем отвергает leaf."""
    connection = LineSocket.connect(port)
    try:
        connection.line()
        connection.send("EHLO hostname-probe")
        connection.lines_until("250 ")
        connection.send("STARTTLS")
        connection.line()
        try:
            connection.upgrade(tls_context(), name)
        except ssl.SSLCertVerificationError:
            return True
        return False
    finally:
        connection.close()


def imap_connect(
    account: str,
    password: str,
    *,
    host: str = SERVER_NAME,
    port: int = 143,
) -> imaplib.IMAP4:
    client = imaplib.IMAP4(host, port)
    try:
        client.starttls(ssl_context=tls_context())
        status, _ = client.login(account, password)
        if status != "OK":
            raise AssertionError(f"IMAP login failed: {status}")
    except Exception:
        try:
            client.shutdown()
        except OSError:
            pass
        raise
    return client
