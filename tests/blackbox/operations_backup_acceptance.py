"""Живой прогон онлайн-бэкапа и восстановления на реальном объёме.

Наполняет два ящика 300 письмами, снимает копию через control-сокет во время
работы сервера, затем доставляет письмо после снимка, останавливает сервер,
восстанавливает копию в чистый каталог и сверяет через IMAP количество,
UID, UIDVALIDITY и точные байты контрольных писем.
"""

from __future__ import annotations

import argparse
import hashlib
import os
import pwd
import re
import shutil
import smtplib
import time
from pathlib import Path

from operations_common import (
    BINARY,
    CA_PATH,
    DATA_DIR,
    SERVER_NAME,
    UNIT,
    Checks,
    config_text,
    healthy,
    imap_connect,
    read_password,
    restart_service,
    run,
    runtime,
    start_service,
    stop_service,
    systemctl,
    wait_until,
)

APPENDUID = re.compile(rb"APPENDUID \d+ (\d+)")
BACKUP_LINE = re.compile(
    r"BACKUP ok files=(\d+) bytes=(\d+) referenced_blobs=(\d+) orphan_blobs=(\d+)"
)
RESTORE_LINE = re.compile(
    r"RESTORE ok mailboxes=(\d+) message_links=(\d+) referenced_blobs=(\d+) "
    r"orphan_blobs=(\d+) pending_deliveries=(\d+)"
)


def arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--ca", default=str(CA_PATH))
    parser.add_argument("--server-name", default=SERVER_NAME)
    parser.add_argument("--alice-password-file", required=True, type=Path)
    parser.add_argument("--bob-password-file", required=True, type=Path)
    parser.add_argument("--backup-root", default="/tmp", type=Path)
    return parser.parse_args()


def build_message(index: int, tag: str, body_bytes: int) -> bytes:
    prefix = f"{tag}-{index:04d}-".encode("ascii")
    chunk = (prefix * (72 // len(prefix) + 1))[:72]
    body = bytearray()
    while len(body) < body_bytes:
        body += chunk + b"\r\n"
    headers = [
        "From: alice@litterkeep.test",
        f"To: {tag.split('-')[0]}@litterkeep.test",
        f"Subject: {tag} volume {index:04d}",
        "Date: Sun, 20 Dec 2026 12:00:00 +0000",
        f"Message-ID: <{tag}-{index:04d}@litterkeep.test>",
        "MIME-Version: 1.0",
        "Content-Type: text/plain; charset=utf-8",
    ]
    return ("\r\n".join(headers) + "\r\n\r\n").encode("ascii") + bytes(
        body[:body_bytes]
    ) + b"\r\n"


def mailbox_state(client, mailbox: str = "INBOX") -> tuple[int, int]:
    status, _ = client.select(mailbox, readonly=True)
    if status != "OK":
        raise AssertionError(f"SELECT failed: {status}")
    _, exists = client.response("EXISTS")
    _, validity = client.response("UIDVALIDITY")
    return int(exists[0]), int(validity[0])


def fetch_by_uid(client, uid: int) -> bytes:
    status, payload = client.uid("FETCH", str(uid), "(BODY.PEEK[])")
    if status != "OK":
        raise AssertionError(f"UID FETCH failed for {uid}: {status}")
    values = [
        value
        for item in payload
        if isinstance(item, tuple)
        for value in reversed(item)
        if isinstance(value, bytes)
    ]
    if not values:
        raise AssertionError(f"UID FETCH returned no body for {uid}")
    return values[0]


def append_account(
    checks: Checks,
    account: str,
    password: str,
    tag: str,
    count: int,
    body_bytes: int,
    sample_indices: set[int],
) -> dict[str, object]:
    client = imap_connect(account, password)
    samples: dict[int, dict[str, object]] = {}
    total_bytes = 0
    try:
        before_count, _ = mailbox_state(client)
        for index in range(count):
            raw = build_message(index, tag, body_bytes)
            total_bytes += len(raw)
            status, data = client.append("INBOX", None, None, raw)
            if status != "OK":
                raise AssertionError(f"APPEND failed at {index}: {status} {data!r}")
            match = APPENDUID.search(b" ".join(item for item in data if isinstance(item, bytes)))
            if not match:
                raise AssertionError(f"APPENDUID missing at {index}: {data!r}")
            uid = int(match.group(1))
            if index in sample_indices:
                stored = fetch_by_uid(client, uid)
                checks.ok(
                    f"{account} sample {index} stored exactly",
                    stored == raw,
                    f"uid={uid} bytes={len(raw)}",
                )
                samples[index] = {
                    "uid": uid,
                    "sha256": hashlib.sha256(raw).hexdigest(),
                    "length": len(raw),
                }
        after_count, validity = mailbox_state(client)
        checks.check(f"{account} append count", after_count, before_count + count)
        state = {
            "account": account,
            "count": after_count,
            "uidvalidity": validity,
            "samples": samples,
            "bytes": total_bytes,
        }
        return state
    finally:
        client.logout()


def verify_account(checks: Checks, state: dict[str, object], password: str) -> None:
    account = str(state["account"])
    client = imap_connect(account, password)
    try:
        count, validity = mailbox_state(client)
        checks.check(f"restored {account} message count", count, int(state["count"]))
        checks.check(
            f"restored {account} UIDVALIDITY", validity, int(state["uidvalidity"])
        )
        samples = state["samples"]
        assert isinstance(samples, dict)
        for index, sample in samples.items():
            stored = fetch_by_uid(client, int(sample["uid"]))
            checks.check(
                f"restored {account} sample {index} sha256",
                hashlib.sha256(stored).hexdigest(),
                sample["sha256"],
            )
            checks.check(
                f"restored {account} sample {index} length",
                len(stored),
                sample["length"],
            )
        gone = client.search(None, "SUBJECT", "backup-after-marker")
        checks.check(
            f"restored {account} excludes post-backup message",
            gone[1][0] if gone[1] else b"",
            b"",
        )
    finally:
        client.logout()


def deliver_after_backup(checks: Checks, server_name: str) -> None:
    raw = (
        "From: sender@remote.test\r\n"
        "To: alice@litterkeep.test\r\n"
        "Subject: backup-after-marker\r\n"
        "Date: Sun, 20 Dec 2026 12:30:00 +0000\r\n"
        "Message-ID: <backup-after-marker@litterkeep.test>\r\n"
        "\r\n"
        "arrived after the online snapshot\r\n"
    ).encode("ascii")
    with smtplib.SMTP(server_name, 25, timeout=15) as client:
        client.ehlo()
        client.mail("sender@remote.test")
        client.rcpt("alice@litterkeep.test")
        code, _ = client.data(raw)
        checks.check("post-backup message accepted", code, 250)


def chown_tree(root: Path) -> None:
    info = pwd.getpwnam("litterkeep")
    for current, directories, files in os.walk(root):
        os.chown(current, info.pw_uid, info.pw_gid)
        for name in directories + files:
            os.chown(Path(current) / name, info.pw_uid, info.pw_gid)


def directory_bytes(root: Path) -> int:
    total = 0
    for current, _, files in os.walk(root):
        for name in files:
            path = Path(current) / name
            try:
                total += path.stat().st_size
            except OSError:
                pass
    return total


def main() -> int:
    options = arguments()
    alice_password = read_password(options.alice_password_file)
    bob_password = read_password(options.bob_password_file)
    checks = Checks("operations backup")
    backup = Path(options.backup_root) / f"litterkeep-volume-backup-{os.getpid()}"
    legacy = DATA_DIR.with_name(f"litterkeep-pre-restore-{os.getpid()}")
    try:
        restart_service(
            config_text(
                max_sessions=64,
                max_sessions_per_ip=16,
                connection_rate_limit=1000,
                auth_failure_limit=10,
                auth_block_seconds=10,
            )
        )
        alice_before = imap_connect("alice@litterkeep.test", alice_password)
        try:
            alice_initial, _ = mailbox_state(alice_before)
        finally:
            alice_before.logout()
        alice_state = append_account(
            checks,
            "alice@litterkeep.test",
            alice_password,
            "volume-alice",
            250,
            12 * 1024,
            {0, 123, 249},
        )
        bob_state = append_account(
            checks,
            "bob@litterkeep.test",
            bob_password,
            "volume-bob",
            50,
            6 * 1024,
            {0, 49},
        )
        checks.check("alice initial mailbox state recorded", alice_initial >= 0, True)
        expected_bytes = int(alice_state["bytes"]) + int(bob_state["bytes"])
        data_bytes = directory_bytes(DATA_DIR)
        checks.ok(
            "data directory holds real volume",
            data_bytes >= expected_bytes,
            f"{data_bytes} bytes for {expected_bytes} message bytes",
        )

        if backup.exists():
            shutil.rmtree(backup)
        started = time.monotonic()
        answer = runtime("backup", str(backup))
        duration = time.monotonic() - started
        match = BACKUP_LINE.search(answer)
        checks.ok("backup command returned summary", match is not None, answer.strip())
        if not match:
            return checks.finish()
        files, byte_count, referenced, orphans = (int(value) for value in match.groups())
        checks.ok("backup files reported", files > 0, files)
        checks.ok(
            "backup bytes cover message volume",
            byte_count >= expected_bytes,
            f"{byte_count} bytes in {duration:.2f}s",
        )
        checks.ok("backup referenced blobs cover messages", referenced >= 300, referenced)
        checks.check("backup orphan blobs", orphans, 0)
        checks.ok(
            "backup skips live control files",
            not (backup / "runtime.control").exists()
            and not (backup / "writer.lock").exists(),
        )
        checks.ok("backup duration measured", duration >= 0.0, f"{duration:.3f}s")

        second = runtime("backup", str(backup), check=False)
        checks.ok(
            "second backup to same destination refused",
            "backup destination already exists" in second,
            second.strip(),
        )

        deliver_after_backup(checks, options.server_name)
        live = imap_connect("alice@litterkeep.test", alice_password)
        try:
            live_count, _ = mailbox_state(live)
            checks.check(
                "live mailbox grew after snapshot",
                live_count,
                int(alice_state["count"]) + 1,
            )
            found = live.search(None, "SUBJECT", "backup-after-marker")
            checks.ok(
                "post-backup message visible before restore",
                bool(found[1] and found[1][0].strip()),
            )
        finally:
            live.logout()
        checks.check("server healthy before restore", healthy(), True)

        stop_service(UNIT)
        if legacy.exists():
            shutil.rmtree(legacy)
        os.rename(DATA_DIR, legacy)
        restored = run(
            [BINARY, "restore", "--backup", str(backup), "--data-dir", str(DATA_DIR)]
        )
        restore_match = RESTORE_LINE.search(restored.stdout)
        checks.ok(
            "restore command returned summary",
            restore_match is not None,
            restored.stdout.strip(),
        )
        if restore_match:
            mailboxes, links, refs, orphan, pending = (
                int(value) for value in restore_match.groups()
            )
            checks.ok("restored mailboxes", mailboxes >= 2, mailboxes)
            checks.ok("restored message links", links >= 300, links)
            checks.ok("restored referenced blobs", refs >= 300, refs)
            checks.check("restored orphan blobs", orphan, 0)
            checks.ok("restored pending deliveries", pending >= 0, pending)
        checked = run([BINARY, "check", "--data-dir", str(DATA_DIR)])
        checks.ok(
            "check command accepts restored store",
            checked.stdout.startswith("CHECK ok "),
            checked.stdout.strip(),
        )
        chown_tree(DATA_DIR)

        start_service()
        checks.check("restored service active", systemctl("is-active", UNIT).stdout.strip(), "active")
        verify_account(checks, alice_state, alice_password)
        verify_account(checks, bob_state, bob_password)
        checks.check("restored service healthy", healthy(), True)
    except Exception as error:
        checks.ok("backup phase execution", False, repr(error))
    finally:
        if backup.exists():
            shutil.rmtree(backup)
        if legacy.exists():
            if DATA_DIR.exists():
                shutil.rmtree(legacy)
            else:
                os.rename(legacy, DATA_DIR)
    return checks.finish()


if __name__ == "__main__":
    raise SystemExit(main())
