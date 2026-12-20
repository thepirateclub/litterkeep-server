"""Живой прогон антиабуза: блокировка входов, лимиты сессий и rate limit.

Каждая фаза переписывает server.conf, перезапускает unit и сверяет ответы
протоколов и метрики через control-сокет. Пороговые значения заданы в самом
конфиге, поэтому ожидания ограничены секундами и не требуют sleep наугад.
"""

from __future__ import annotations

import argparse
import base64
import imaplib
import poplib
import smtplib
import time
from pathlib import Path

from operations_common import (
    CA_PATH,
    SERVER_NAME,
    Checks,
    LineSocket,
    config_text,
    imap_connect,
    metrics,
    read_password,
    restart_service,
    tls_context,
    wait_until,
)


def arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ca", default=str(CA_PATH))
    parser.add_argument("--server-name", default=SERVER_NAME)
    parser.add_argument("--alice-password-file", required=True, type=Path)
    return parser.parse_args()


def auth_plain(user: str, password: str) -> str:
    encoded = base64.b64encode(
        b"\x00" + user.encode("utf-8") + b"\x00" + password.encode("utf-8")
    ).decode("ascii")
    return f"PLAIN {encoded}"


def smtp_auth_code(server_name: str, ca: Path, user: str, password: str) -> tuple[int, str]:
    with smtplib.SMTP(server_name, 25, timeout=15) as client:
        client.starttls(context=tls_context(ca))
        client.ehlo()
        code, reply = client.docmd("AUTH", auth_plain(user, password))
        return code, reply.decode("utf-8", errors="replace")


def open_session(checks: Checks, port: int, source: str, label: str) -> LineSocket | None:
    connection = LineSocket.connect(port, host="127.0.0.1", source=source)
    try:
        greeting = connection.line(timeout=5)
    except Exception as error:
        checks.ok(label, False, repr(error))
        connection.close()
        return None
    if not greeting.startswith(("220 ", "+OK", "* OK")):
        checks.ok(label, False, greeting)
        connection.close()
        return None
    checks.ok(label, True, f"greeting from {source}")
    return connection


def rejected_session(checks: Checks, port: int, source: str, label: str) -> None:
    connection = LineSocket.connect(port, host="127.0.0.1", source=source)
    try:
        checks.ok(label, connection.closed_by_peer(4), "connection closed without greeting")
    finally:
        connection.close()


def auth_block_phase(checks: Checks, options: argparse.Namespace, password: str) -> None:
    restart_service(
        config_text(
            auth_failure_limit=3,
            auth_failure_window_seconds=60,
            auth_block_seconds=6,
            connection_rate_limit=1000,
        )
    )
    baseline = metrics()
    for attempt in range(1, 4):
        code, _ = smtp_auth_code(
            options.server_name, Path(options.ca), "alice@litterkeep.test", "wrong-password"
        )
        checks.check(f"wrong SMTP password attempt {attempt}", code, 535)
    wait_until(
        lambda: metrics().get("litterkeep_auth_blocks_total", 0)
        >= baseline["litterkeep_auth_blocks_total"] + 1,
        timeout=5,
        description="auth block metric",
    )
    blocked = metrics()
    checks.check(
        "three failures counted",
        int(blocked["litterkeep_auth_failures_total"] - baseline["litterkeep_auth_failures_total"]),
        3,
    )
    checks.check(
        "one auth block started",
        int(blocked["litterkeep_auth_blocks_total"] - baseline["litterkeep_auth_blocks_total"]),
        1,
    )
    checks.check("one blocked address", int(blocked["litterkeep_auth_blocked_ips"]), 1)

    code, reply = smtp_auth_code(
        options.server_name, Path(options.ca), "alice@litterkeep.test", password
    )
    checks.check("SMTP AUTH refused while blocked", code, 454)
    checks.ok("SMTP blocked reply text", "temporarily unavailable" in reply, reply)

    imap = imaplib.IMAP4(options.server_name, 143)
    try:
        imap.starttls(ssl_context=tls_context(Path(options.ca)))
        try:
            imap.login("alice@litterkeep.test", password)
        except imaplib.IMAP4.error as error:
            checks.ok(
                "IMAP LOGIN refused while blocked",
                "temporarily unavailable" in str(error),
                str(error),
            )
        else:
            checks.ok("IMAP LOGIN refused while blocked", False, "login accepted")
    finally:
        try:
            imap.shutdown()
        except OSError:
            pass

    pop = poplib.POP3(options.server_name, 110, timeout=15)
    try:
        pop.stls(context=tls_context(Path(options.ca)))
        pop.user("alice@litterkeep.test")
        try:
            pop.pass_(password)
        except poplib.error_proto as error:
            checks.ok(
                "POP3 PASS refused while blocked",
                "temporarily unavailable" in str(error),
                str(error),
            )
        else:
            checks.ok("POP3 PASS refused while blocked", False, "password accepted")
    finally:
        try:
            pop.close()
        except OSError:
            pass

    during = metrics()
    checks.check(
        "blocked attempts add no failures",
        int(during["litterkeep_auth_failures_total"]),
        int(blocked["litterkeep_auth_failures_total"]),
    )
    wait_until(
        lambda: metrics().get("litterkeep_auth_blocked_ips", 1) == 0,
        timeout=15,
        description="auth block expiry",
    )
    code, _ = smtp_auth_code(
        options.server_name, Path(options.ca), "alice@litterkeep.test", password
    )
    checks.check("SMTP AUTH works after block expiry", code, 235)
    after = metrics()
    checks.check(
        "blocked addresses cleared",
        int(after["litterkeep_auth_blocked_ips"]),
        0,
    )
    checks.check(
        "auth block total unchanged after expiry",
        int(after["litterkeep_auth_blocks_total"]),
        int(blocked["litterkeep_auth_blocks_total"]),
    )


def session_limit_phase(checks: Checks) -> None:
    restart_service(
        config_text(
            max_sessions=4,
            max_sessions_per_ip=2,
            connection_rate_limit=1000,
            auth_failure_limit=10,
        )
    )
    baseline = metrics()
    first = open_session(checks, 25, "127.0.0.1", "first session from 127.0.0.1")
    second = open_session(checks, 25, "127.0.0.1", "second session from 127.0.0.1")
    rejected_session(
        checks, 25, "127.0.0.1", "third session from 127.0.0.1 rejected by per-IP limit"
    )
    third = open_session(checks, 25, "127.0.0.2", "session from 127.0.0.2")
    fourth = open_session(checks, 25, "127.0.0.3", "session from 127.0.0.3")
    rejected_session(
        checks, 25, "127.0.0.3", "extra session rejected by global limit"
    )
    wait_until(
        lambda: metrics().get("litterkeep_sessions_active", -1) == 4,
        timeout=5,
        description="four active sessions",
    )
    active = metrics()
    checks.check("sessions active gauge", int(active["litterkeep_sessions_active"]), 4)
    checks.check("sessions limit gauge", int(active["litterkeep_sessions_limit"]), 4)
    wait_until(
        lambda: metrics().get(
            'litterkeep_connection_rejections_total{reason="max_sessions_per_ip"}', 0
        )
        >= baseline['litterkeep_connection_rejections_total{reason="max_sessions_per_ip"}'] + 1
        and metrics().get(
            'litterkeep_connection_rejections_total{reason="max_sessions"}', 0
        )
        >= baseline['litterkeep_connection_rejections_total{reason="max_sessions"}'] + 1,
        timeout=5,
        description="session limit rejection metrics",
    )
    limited = metrics()
    checks.check(
        "per-IP rejection counted",
        int(
            limited['litterkeep_connection_rejections_total{reason="max_sessions_per_ip"}']
            - baseline['litterkeep_connection_rejections_total{reason="max_sessions_per_ip"}']
        ),
        1,
    )
    checks.check(
        "global rejection counted",
        int(
            limited['litterkeep_connection_rejections_total{reason="max_sessions"}']
            - baseline['litterkeep_connection_rejections_total{reason="max_sessions"}']
        ),
        1,
    )
    if first is not None:
        first.close()
    wait_until(
        lambda: metrics().get("litterkeep_sessions_active", 9) == 3,
        timeout=5,
        description="one session released",
    )
    replacement = open_session(
        checks, 25, "127.0.0.1", "replacement session after release"
    )
    for connection in (second, third, fourth, replacement):
        if connection is not None:
            connection.close()
    wait_until(
        lambda: metrics().get("litterkeep_sessions_active", 9) == 0,
        timeout=5,
        description="all sessions closed",
    )
    final = metrics()
    checks.check(
        "accepted total counts admitted sessions",
        int(
            final["litterkeep_connections_accepted_total"]
            - baseline["litterkeep_connections_accepted_total"]
        ),
        5,
    )


def connection_rate_phase(checks: Checks) -> None:
    restart_service(
        config_text(
            max_sessions=16,
            max_sessions_per_ip=16,
            connection_rate_limit=5,
            connection_rate_window_seconds=5,
            auth_failure_limit=10,
        )
    )
    baseline = metrics()
    source = "127.0.0.5"
    for number in range(1, 6):
        connection = open_session(
            checks, 25, source, f"rate window connection {number}"
        )
        if connection is not None:
            connection.close()
    rejected_session(
        checks, 25, source, "sixth connection rejected by connection rate limit"
    )
    wait_until(
        lambda: metrics().get(
            'litterkeep_connection_rejections_total{reason="connection_rate"}', 0
        )
        >= baseline['litterkeep_connection_rejections_total{reason="connection_rate"}'] + 1,
        timeout=5,
        description="connection rate rejection metric",
    )
    during = metrics()
    checks.check(
        "rate rejection counted",
        int(
            during['litterkeep_connection_rejections_total{reason="connection_rate"}']
            - baseline['litterkeep_connection_rejections_total{reason="connection_rate"}']
        ),
        1,
    )
    checks.check(
        "accepted count inside window",
        int(
            during["litterkeep_connections_accepted_total"]
            - baseline["litterkeep_connections_accepted_total"]
        ),
        5,
    )
    time.sleep(5.5)
    after_window = open_session(
        checks, 25, source, "connection accepted after rate window"
    )
    if after_window is not None:
        after_window.close()
    wait_until(
        lambda: metrics().get(
            'litterkeep_connection_rejections_total{reason="connection_rate"}', 0
        )
        >= baseline['litterkeep_connection_rejections_total{reason="connection_rate"}'] + 1,
        timeout=5,
        description="rate rejection metric stable",
    )
    final = metrics()
    checks.check(
        "accepted count after window",
        int(
            final["litterkeep_connections_accepted_total"]
            - baseline["litterkeep_connections_accepted_total"]
        ),
        6,
    )


def main() -> int:
    options = arguments()
    password = read_password(options.alice_password_file)
    checks = Checks("operations abuse")
    try:
        auth_block_phase(checks, options, password)
    except Exception as error:
        checks.ok("auth block phase", False, repr(error))
    try:
        session_limit_phase(checks)
    except Exception as error:
        checks.ok("session limit phase", False, repr(error))
    try:
        connection_rate_phase(checks)
    except Exception as error:
        checks.ok("connection rate phase", False, repr(error))
    return checks.finish()


if __name__ == "__main__":
    raise SystemExit(main())
