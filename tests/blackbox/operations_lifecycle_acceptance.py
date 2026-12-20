"""Живой прогон systemd-юнитов, ротации TLS под нагрузкой и shutdown.

Проверяет enable/start/reload/kill -9/restart/stop основного юнита, закрытие
активных сессий при штатном shutdown, ротацию сертификата при непрерывных
TLS-подключениях и отдельный юнит POPPASSD.
"""

from __future__ import annotations

import argparse
import hashlib
import os
import pwd
import shutil
import signal
import threading
import time
from pathlib import Path

from operations_common import (
    CA_PATH,
    DATA_DIR,
    POPPASSD_UNIT,
    SERVER_NAME,
    TLS_DIR,
    UNIT,
    Checks,
    LineSocket,
    active_state,
    cert_fingerprint,
    config_text,
    healthy,
    imap_connect,
    probe_tls,
    read_password,
    restart_service,
    runtime,
    stop_service,
    systemctl,
    tls_context,
    wait_active,
    wait_until,
)

LOG_PATH = DATA_DIR / "logs" / "server.log"


class Material:
    """Устанавливает cert/key с правами, читаемыми процессом litterkeep."""

    def __init__(self, pki_dir: Path):
        self.pki_dir = pki_dir
        self.owner = pwd.getpwnam("litterkeep")

    def install(self, number: int) -> None:
        shutil.copyfile(self.pki_dir / f"cert-{number}.pem", TLS_DIR / "cert.pem")
        shutil.copyfile(self.pki_dir / f"key-{number}.pem", TLS_DIR / "key.pem")
        for name, mode in (("cert.pem", 0o644), ("key.pem", 0o640)):
            path = TLS_DIR / name
            os.chown(path, 0, self.owner.pw_gid)
            os.chmod(path, mode)

    def fingerprint(self, number: int) -> str:
        return cert_fingerprint(self.pki_dir / f"cert-{number}.pem")


def arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ca", default=str(CA_PATH))
    parser.add_argument("--server-name", default=SERVER_NAME)
    parser.add_argument("--pki-dir", default=str(TLS_DIR / "pki"), type=Path)
    parser.add_argument("--changer-password-file", required=True, type=Path)
    parser.add_argument("--alice-password-file", required=True, type=Path)
    return parser.parse_args()


def main_pid(unit: str = UNIT) -> int:
    output = systemctl("show", "-p", "MainPID", "--value", unit).stdout.strip()
    try:
        return int(output)
    except ValueError:
        return 0


def log_text() -> str:
    return LOG_PATH.read_text(encoding="utf-8", errors="replace") if LOG_PATH.exists() else ""


def count_log(fragment: str) -> int:
    return log_text().count(fragment)


def systemd_cycle(checks: Checks) -> None:
    checks.check("main unit enabled", systemctl("is-enabled", UNIT).stdout.strip(), "enabled")
    if active_state(UNIT) != "inactive":
        stop_service(UNIT)
    systemctl("start", UNIT)
    wait_until(healthy, timeout=25, description="started unit health")
    checks.check("systemctl start reaches active", active_state(UNIT), "active")
    first_pid = main_pid(UNIT)
    checks.ok("main pid is visible", first_pid > 0, first_pid)

    before = count_log("material reloaded for new sessions")
    completed = systemctl("reload", UNIT)
    checks.check("systemctl reload exit code", completed.returncode, 0)
    wait_until(
        lambda: count_log("material reloaded for new sessions") > before,
        timeout=10,
        description="reload log event",
    )
    checks.ok("reload logged material reloaded", count_log("material reloaded for new sessions") > before)

    os.kill(first_pid, signal.SIGKILL)
    wait_until(
        lambda: active_state(UNIT) == "active"
        and main_pid(UNIT) not in (0, first_pid)
        and healthy(),
        timeout=30,
        description="systemd restart after SIGKILL",
    )
    second_pid = main_pid(UNIT)
    checks.ok("systemd restarted after SIGKILL", second_pid != first_pid, f"{first_pid}->{second_pid}")
    checks.check("restarted unit active", active_state(UNIT), "active")


def rotation_phase(checks: Checks, options: argparse.Namespace, material: Material) -> None:
    material.install(1)
    restart_service(
        config_text(
            max_sessions=256,
            max_sessions_per_ip=128,
            connection_rate_limit=5000,
            connection_rate_window_seconds=60,
            auth_failure_limit=10,
            auth_block_seconds=10,
        )
    )
    leaf1 = material.fingerprint(1)
    leaf2 = material.fingerprint(2)
    ca = Path(options.ca)

    stop = threading.Event()
    lock = threading.Lock()
    observed: list[str] = []
    errors: list[str] = []
    threads: list[threading.Thread] = []
    persistent = LineSocket.connect(25, host=options.server_name)
    try:
        persistent.line()
        persistent.send("EHLO rotation-probe")
        persistent.lines_until("250 ")
        persistent.send("STARTTLS")
        persistent.line()
        persistent.upgrade(tls_context(ca), options.server_name)
        persistent.send("EHLO rotation-probe")
        persistent.lines_until("250 ")
        persistent_before = hashlib.sha256(
            persistent.sock.getpeercert(binary_form=True)
        ).hexdigest()
        checks.check("persistent session starts on leaf1", persistent_before, leaf1)

        def worker() -> None:
            while not stop.is_set():
                try:
                    info = probe_tls(
                        "smtp", 25, ca=ca, server_name=options.server_name
                    )
                    with lock:
                        observed.append(str(info["fingerprint"]))
                except Exception as error:
                    with lock:
                        errors.append(repr(error))
                time.sleep(0.05)

        threads = [threading.Thread(target=worker, daemon=True) for _ in range(4)]
        for thread in threads:
            thread.start()
        wait_until(
            lambda: len(observed) >= 20,
            timeout=15,
            description="initial rotation load",
        )
        checks.ok("pre-rotation load used leaf1", leaf1 in observed)

        material.install(2)
        reply = runtime("tls-reload")
        checks.check("runtime tls-reload answer", reply.strip(), "TLS reload ok")
        wait_until(
            lambda: leaf2 in observed,
            timeout=10,
            description="post-rotation load",
        )
        checks.ok("post-rotation load used leaf2", leaf2 in observed)

        persistent.send("NOOP")
        checks.check(
            "existing TLS session still answers after reload",
            persistent.line().startswith("250"),
            True,
        )
        persistent_after = hashlib.sha256(
            persistent.sock.getpeercert(binary_form=True)
        ).hexdigest()
        checks.check("existing TLS session keeps leaf1", persistent_after, leaf1)
        persistent.send("QUIT")
        persistent.line()
        time.sleep(1.0)
    finally:
        stop.set()
        for thread in threads:
            thread.join(timeout=5)
        persistent.close()

    checks.check("rotation load errors", errors, [])
    checks.ok("rotation load completed", len(observed) >= 25, len(observed))
    checks.ok(
        "reload logged for new sessions",
        "material reloaded for new sessions" in log_text(),
    )

    material.install(1)
    checks.check("restore leaf1 answer", runtime("tls-reload").strip(), "TLS reload ok")


def shutdown_phase(checks: Checks, options: argparse.Namespace) -> None:
    if active_state(UNIT) != "active":
        systemctl("start", UNIT)
        wait_until(healthy, timeout=25, description="service before shutdown")
    pid = main_pid(UNIT)
    connections: list[LineSocket] = []
    try:
        smtp = LineSocket.connect(25, host=options.server_name)
        smtp.line()
        smtp.send("EHLO shutdown-probe")
        smtp.lines_until("250 ")
        smtp.send("MAIL FROM:<sender@remote.test>")
        checks.check("open SMTP transaction MAIL", smtp.line().startswith("250"), True)
        smtp.send("RCPT TO:<alice@litterkeep.test>")
        checks.check("open SMTP transaction RCPT", smtp.line().startswith("250"), True)
        connections.append(smtp)

        tls_smtp = LineSocket.connect(25, host=options.server_name)
        tls_smtp.line()
        tls_smtp.send("EHLO shutdown-tls")
        tls_smtp.lines_until("250 ")
        tls_smtp.send("STARTTLS")
        tls_smtp.line()
        tls_smtp.upgrade(tls_context(Path(options.ca)), options.server_name)
        tls_smtp.send("EHLO shutdown-tls")
        tls_smtp.lines_until("250 ")
        connections.append(tls_smtp)

        imap = LineSocket.connect(143, host=options.server_name)
        checks.ok("open IMAP session greeting", imap.line().startswith("* OK "))
        connections.append(imap)

        sieve = LineSocket.connect(4190, host=options.server_name)
        sieve.lines_until('OK "ready"')
        connections.append(sieve)

        reply = runtime("shutdown", check=False)
        checks.check("runtime shutdown answer", reply.strip(), "SHUTDOWN accepted")
        wait_until(
            lambda: active_state(UNIT) != "active" and main_pid(UNIT) == 0,
            timeout=15,
            description="process exit after graceful shutdown",
        )
        checks.check("unit state after shutdown", active_state(UNIT), "inactive")
        checks.check(
            "unit result after shutdown",
            systemctl("show", "-p", "Result", "--value", UNIT).stdout.strip(),
            "success",
        )
        checks.ok("shutdown request logged", "shutdown requested" in log_text())
        checks.ok("shutdown completion logged", "shutdown completed" in log_text())
        for connection in connections:
            checks.ok(
                "active session closed on shutdown",
                connection.closed_by_peer(4),
                "peer closed",
            )
        checks.ok("old main pid gone", main_pid(UNIT) != pid, pid)
    finally:
        for connection in connections:
            connection.close()

    systemctl("start", UNIT)
    wait_until(healthy, timeout=25, description="service after shutdown")
    checks.check("unit starts again after graceful shutdown", active_state(UNIT), "active")


def poppassd_phase(checks: Checks, options: argparse.Namespace, material: Material) -> None:
    checks.check(
        "poppassd unit enabled",
        systemctl("is-enabled", POPPASSD_UNIT).stdout.strip(),
        "enabled",
    )
    systemctl("start", POPPASSD_UNIT)
    wait_active(POPPASSD_UNIT)
    checks.check("poppassd unit active", active_state(POPPASSD_UNIT), "active")
    first_pid = main_pid(POPPASSD_UNIT)
    checks.ok("poppassd main pid visible", first_pid > 0, first_pid)

    def dialogue() -> tuple[str, str, str, str]:
        connection = LineSocket.connect(1996)
        try:
            connection.upgrade(tls_context(Path(options.ca)), options.server_name)
            der = connection.sock.getpeercert(binary_form=True)
            greeting = connection.line()
            connection.send("USER changer@litterkeep.test")
            user = connection.line()
            connection.send(f"PASS {read_password(options.changer_password_file)}")
            password = connection.line()
            return (
                hashlib.sha256(der).hexdigest(),
                greeting,
                user,
                password,
            )
        finally:
            connection.close()

    fingerprint, greeting, user, password = dialogue()
    checks.check("poppassd TLS leaf", fingerprint, material.fingerprint(1))
    checks.check("poppassd greeting", greeting, "+OK poppassd ready")
    checks.check("poppassd USER", user, "+OK send PASS")
    checks.check("poppassd PASS", password, "+OK send NEWPASS")

    os.kill(first_pid, signal.SIGKILL)
    wait_until(
        lambda: active_state(POPPASSD_UNIT) == "active"
        and main_pid(POPPASSD_UNIT) not in (0, first_pid),
        timeout=30,
        description="poppassd restart after SIGKILL",
    )
    second_pid = main_pid(POPPASSD_UNIT)
    checks.ok(
        "poppassd restarted after SIGKILL",
        second_pid != first_pid,
        f"{first_pid}->{second_pid}",
    )
    checks.check("poppassd TLS after restart", dialogue()[0], material.fingerprint(1))
    stop_service(POPPASSD_UNIT)
    checks.check("poppassd unit stopped", active_state(POPPASSD_UNIT), "inactive")

    client = imap_connect(
        "alice@litterkeep.test",
        read_password(options.alice_password_file),
        host=options.server_name,
    )
    try:
        checks.check("IMAP still works after poppassd stop", client.noop()[0], "OK")
    finally:
        client.logout()


def main() -> int:
    options = arguments()
    material = Material(options.pki_dir)
    checks = Checks("operations lifecycle")
    for name, action in (
        ("systemd cycle", lambda: systemd_cycle(checks)),
        ("rotation phase", lambda: rotation_phase(checks, options, material)),
        ("shutdown phase", lambda: shutdown_phase(checks, options)),
        ("poppassd phase", lambda: poppassd_phase(checks, options, material)),
    ):
        try:
            action()
        except Exception as error:
            checks.ok(name, False, repr(error))
    return checks.finish()


if __name__ == "__main__":
    raise SystemExit(main())
