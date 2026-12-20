"""Живой прогон публичного TLS-фронтенда и общего SMTP listener-а.

Проверяет строгую цепочку и имя сертификата стандартным ssl-клиентом на всех
четырёх портах, приём входящей почты без AUTH поверх TLS и без TLS, submission
после AUTH, отказ в подмене отправителя и согласованность метрик.
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import imaplib
import poplib
import smtplib
import socket
from pathlib import Path

from operations_common import (
    BINARY,
    CA_PATH,
    DATA_DIR,
    SERVER_NAME,
    TLS_DIR,
    Checks,
    LineSocket,
    active_state,
    cert_fingerprint,
    config_text,
    healthy,
    imap_connect,
    metrics,
    probe_tls,
    prometheus_shape_errors,
    read_password,
    run,
    runtime,
    tls_context,
    wait_until,
    wrong_hostname_rejected,
)


def arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ca", default=str(CA_PATH))
    parser.add_argument("--server-name", default=SERVER_NAME)
    parser.add_argument("--alice-password-file", required=True, type=Path)
    return parser.parse_args()


def message(sender: str, recipient: str, subject: str, body: str) -> bytes:
    lines = [
        f"From: {sender}",
        f"To: {recipient}",
        f"Subject: {subject}",
        "Date: Sun, 20 Dec 2026 10:00:00 +0000",
        f"Message-ID: <{subject.replace(' ', '-')}@litterkeep.test>",
        "MIME-Version: 1.0",
        "Content-Type: text/plain; charset=utf-8",
        "",
        body,
    ]
    return ("\r\n".join(lines) + "\r\n").encode("utf-8")


def smtp_starttls(checks: Checks, server_name: str, ca: Path, leaf: str, password: str) -> None:
    with smtplib.SMTP(server_name, 25, timeout=15) as client:
        code, _ = client.ehlo()
        checks.check("SMTP EHLO plaintext", code, 250)
        features = {key.lower() for key in client.esmtp_features}
        checks.check("SMTP plaintext advertises STARTTLS", "starttls" in features, True)
        checks.check("SMTP plaintext hides AUTH", "auth" in features, False)
        client.starttls(context=tls_context(ca))
        der = client.sock.getpeercert(binary_form=True)
        checks.check(
            "SMTP STARTTLS serves expected leaf",
            hashlib.sha256(der).hexdigest(),
            leaf,
        )
        code, _ = client.ehlo()
        checks.check("SMTP EHLO after STARTTLS", code, 250)
        mechanisms = client.esmtp_features.get("auth", "").strip().upper()
        checks.check("SMTP TLS advertises AUTH PLAIN", mechanisms, "PLAIN")

        code, _ = client.mail("sender@remote.test")
        checks.check("combined SMTP inbound MAIL over TLS", code, 250)
        code, _ = client.rcpt("alice@litterkeep.test")
        checks.check("combined SMTP inbound RCPT over TLS", code, 250)
        code, _ = client.data(
            message(
                "sender@remote.test",
                "alice@litterkeep.test",
                "tls inbound combined",
                "tls inbound combined body",
            )
        )
        checks.check("combined SMTP inbound DATA over TLS", code, 250)

        code, _ = client.login("alice@litterkeep.test", password)
        checks.check("SMTP AUTH PLAIN over TLS", code, 235)
        code, _ = client.mail("alice@litterkeep.test")
        checks.check("authenticated submission MAIL", code, 250)
        code, _ = client.rcpt("alice@litterkeep.test")
        checks.check("authenticated submission RCPT", code, 250)
        code, _ = client.data(
            message(
                "alice@litterkeep.test",
                "alice@litterkeep.test",
                "tls authenticated submission",
                "tls authenticated submission body",
            )
        )
        checks.check("authenticated submission DATA", code, 250)
        client.rset()
        code, _ = client.mail("bob@litterkeep.test")
        checks.check("authenticated sender spoof refused", code, 550)


def smtp_plaintext(checks: Checks, server_name: str) -> None:
    with smtplib.SMTP(server_name, 25, timeout=15) as client:
        client.ehlo()
        code, _ = client.mail("sender@remote.test")
        checks.check("combined SMTP inbound MAIL plaintext", code, 250)
        code, _ = client.rcpt("alice@litterkeep.test")
        checks.check("combined SMTP inbound RCPT plaintext", code, 250)
        code, _ = client.data(
            message(
                "sender@remote.test",
                "alice@litterkeep.test",
                "tls inbound plaintext",
                "tls inbound plaintext body",
            )
        )
        checks.check("combined SMTP inbound DATA plaintext", code, 250)


def smtp_wrong_password_then_success(
    checks: Checks, server_name: str, ca: Path, password: str
) -> None:
    with smtplib.SMTP(server_name, 25, timeout=15) as client:
        client.starttls(context=tls_context(ca))
        client.ehlo()
        wrong = base64.b64encode(
            b"\x00alice@litterkeep.test\x00definitely-wrong"
        ).decode("ascii")
        code, _ = client.docmd("AUTH", f"PLAIN {wrong}")
        checks.check("SMTP wrong password refused", code, 535)
        code, _ = client.login("alice@litterkeep.test", password)
        checks.check("SMTP correct password after one refusal", code, 235)


def imap_checks(checks: Checks, server_name: str, password: str) -> None:
    client = imap_connect("alice@litterkeep.test", password, host=server_name)
    try:
        status, data = client.select("INBOX", readonly=True)
        checks.check("IMAP SELECT INBOX", status, "OK")
        status, search = client.search(None, "ALL")
        checks.check("IMAP SEARCH ALL", status, "OK")
        numbers = search[0].split() if search and search[0] else []
        bodies: list[bytes] = []
        for number in numbers:
            status, payload = client.fetch(number, "(BODY.PEEK[])")
            if status != "OK":
                continue
            for item in payload:
                if isinstance(item, tuple):
                    bodies.append(item[1])
        joined = b"\n".join(bodies)
        for marker in (
            b"tls inbound combined body",
            b"tls inbound plaintext body",
            b"tls authenticated submission body",
        ):
            checks.ok(f"IMAP message contains {marker.decode()}", marker in joined)
    finally:
        client.logout()


def pop3_checks(checks: Checks, server_name: str, ca: Path, leaf: str, password: str) -> None:
    client = poplib.POP3(server_name, 110, timeout=15)
    try:
        client.stls(context=tls_context(ca))
        der = client.sock.getpeercert(binary_form=True)
        checks.check(
            "POP3 STLS serves expected leaf",
            hashlib.sha256(der).hexdigest(),
            leaf,
        )
        checks.ok("POP3 USER accepted", client.user("alice@litterkeep.test").startswith(b"+OK"))
        checks.ok("POP3 PASS accepted", client.pass_(password).startswith(b"+OK"))
        count, _ = client.stat()
        checks.ok("POP3 STAT sees delivered messages", count >= 3, count)
    finally:
        try:
            client.quit()
        except (poplib.error_proto, OSError):
            client.close()


def managesieve_checks(checks: Checks, server_name: str, ca: Path, password: str) -> None:
    connection = LineSocket.connect(4190, host=server_name)
    try:
        connection.lines_until('OK "ready"')
        connection.send("STARTTLS")
        checks.check("ManageSieve STARTTLS accepted", connection.line(), 'OK "begin TLS"')
        connection.upgrade(tls_context(ca), server_name)
        greeting = "\n".join(connection.lines_until('OK "ready"'))
        checks.ok(
            "ManageSieve TLS advertises PLAIN SASL",
            '"SASL" "PLAIN SCRAM-SHA-1 SCRAM-SHA-256 SCRAM-SHA-256-PLUS"' in greeting,
        )
        checks.ok("ManageSieve TLS hides STARTTLS", '"STARTTLS"' not in greeting)
        encoded = base64.b64encode(
            b"\x00alice@litterkeep.test\x00" + password.encode("utf-8")
        ).decode("ascii")
        connection.send(f'AUTHENTICATE "PLAIN" "{encoded}"')
        reply = "\n".join(connection.lines_until('OK "authenticated"'))
        checks.ok(
            "ManageSieve AUTH PLAIN over TLS",
            'OK "authenticated"' in reply,
            reply.splitlines()[-1],
        )
    finally:
        connection.close()


def main() -> int:
    options = arguments()
    ca = Path(options.ca)
    alice_password = read_password(options.alice_password_file)
    checks = Checks("operations tls")

    checks.check("systemd unit active", active_state(), "active")
    health = run(
        [BINARY, "runtime", "health", "--data-dir", str(DATA_DIR)]
    ).stdout.strip()
    checks.ok(
        "health reports starttls listener",
        health.startswith("HEALTH ok") and "tls=starttls" in health,
        health,
    )

    leaf = cert_fingerprint(TLS_DIR / "cert.pem")
    for protocol, port in (("smtp", 25), ("imap", 143), ("pop3", 110), ("managesieve", 4190)):
        try:
            info = probe_tls(protocol, port, ca=ca, server_name=options.server_name)
            checks.check(
                f"{protocol} strict TLS fingerprint",
                info["fingerprint"],
                leaf,
            )
            san = set(info["san"])
            checks.ok(
                f"{protocol} certificate SAN covers host and loopback",
                ("DNS", options.server_name) in san and ("IP Address", "127.0.0.1") in san,
                sorted(str(item) for item in san),
            )
        except Exception as error:
            checks.ok(f"{protocol} strict TLS probe", False, repr(error))

    try:
        checks.check(
            "TLS hostname mismatch rejected",
            wrong_hostname_rejected(25, "wrong.invalid"),
            True,
        )
    except Exception as error:
        checks.ok("TLS hostname mismatch rejected", False, repr(error))

    for name, action in (
        (
            "combined SMTP and submission",
            lambda: smtp_starttls(
                checks, options.server_name, ca, leaf, alice_password
            ),
        ),
        ("plaintext inbound", lambda: smtp_plaintext(checks, options.server_name)),
        (
            "wrong password path",
            lambda: smtp_wrong_password_then_success(
                checks, options.server_name, ca, alice_password
            ),
        ),
        ("IMAP delivery", lambda: imap_checks(checks, options.server_name, alice_password)),
        (
            "POP3 delivery",
            lambda: pop3_checks(
                checks, options.server_name, ca, leaf, alice_password
            ),
        ),
        (
            "ManageSieve authentication",
            lambda: managesieve_checks(
                checks, options.server_name, ca, alice_password
            ),
        ),
    ):
        try:
            action()
        except Exception as error:
            checks.ok(name, False, repr(error))

    try:
        wait_until(
            lambda: metrics().get("litterkeep_sessions_active", -1) == 0,
            timeout=8,
            description="sessions closed",
        )
    except Exception as error:
        checks.ok("sessions released", False, repr(error))

    output = runtime("metrics")
    shape_errors = prometheus_shape_errors(output)
    checks.check("metrics exposition shape", shape_errors, [])
    values = metrics()
    expected_names = [
        "litterkeep_uptime_seconds",
        "litterkeep_sessions_active",
        "litterkeep_sessions_limit",
        "litterkeep_connections_accepted_total",
        "litterkeep_auth_failures_total",
        "litterkeep_auth_blocks_total",
        "litterkeep_auth_blocked_ips",
    ]
    for reason in ("max_sessions", "max_sessions_per_ip", "connection_rate", "tracking_limit"):
        expected_names.append(
            f'litterkeep_connection_rejections_total{{reason="{reason}"}}'
        )
    for name in expected_names:
        checks.ok(f"metric present: {name}", name in values)
    checks.check("configured sessions limit metric", int(values.get("litterkeep_sessions_limit", -1)), 64)
    checks.ok(
        "accepted connections counted",
        values.get("litterkeep_connections_accepted_total", 0) >= 10,
        values.get("litterkeep_connections_accepted_total"),
    )
    checks.ok(
        "wrong password counted as auth failure",
        values.get("litterkeep_auth_failures_total", 0) >= 1,
        values.get("litterkeep_auth_failures_total"),
    )
    checks.check(
        "success resets failure window without block",
        int(values.get("litterkeep_auth_blocks_total", -1)),
        0,
    )
    checks.check(
        "no blocked addresses after success",
        int(values.get("litterkeep_auth_blocked_ips", -1)),
        0,
    )
    checks.check("healthy after all sessions closed", healthy(), True)
    return checks.finish()


if __name__ == "__main__":
    raise SystemExit(main())
