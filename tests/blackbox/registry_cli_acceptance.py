"""Живой прогон реестра и офлайн-CLI: независимое наблюдение T451.

Фаза offline: домен, учётные записи, алиас, списки и проверка целостности.
Фаза online: запущенный сервер, отказ входа при must_change_password, доставка
на алиас, отказ второго писателя Store и невидимость записи CLI до перезапуска.
Фаза verify: после смены пароля и перезапуска вход работает, письмо на алиас
лежит в INBOX, новая учётная запись видна.
"""

import argparse
import imaplib
import smtplib
import ssl
import subprocess
import sys
from pathlib import Path


def arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--phase", choices=["offline", "online", "verify"], required=True)
    parser.add_argument("--bin", required=True)
    parser.add_argument("--data", required=True)
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--smtp-port", type=int)
    parser.add_argument("--imap-port", type=int)
    parser.add_argument("--ca")
    parser.add_argument("--password-file")
    parser.add_argument("--new-password-file")
    parser.add_argument("--subject", default="registry alias acceptance")
    return parser.parse_args()


def cli(options: argparse.Namespace, *arguments: str) -> subprocess.CompletedProcess:
    return subprocess.run(
        [options.bin, *arguments],
        capture_output=True,
        text=True,
        timeout=60,
    )


def offline(options: argparse.Namespace) -> int:
    failures: list[str] = []

    def check(name: str, actual: object, expected: object) -> None:
        if actual != expected:
            failures.append(name)
            print(f"FAIL {name}: получено {actual!r}, ожидалось {expected!r}")
            return
        print(f"PASS {name}: {actual!r}")

    data = options.data
    domain = cli(options, "domain", "add", "example.test", "--data-dir", data, "--primary")
    check("домен добавлен", domain.stdout.strip(),
          "DOMAIN add ok name=example.test kind=Owned primary=true catch_all=none")

    bob = cli(options, "user", "add", "bob@example.test", "--data-dir", data,
               "--password-file", options.password_file, "--quota", "1048576", "--must-change")
    check("учётная запись с must_change и квотой", bob.stdout.strip(),
          "USER add ok address=bob@example.test must_change=true quota=1048576")

    alice = cli(options, "user", "add", "alice@example.test", "--data-dir", data,
                 "--password-file", options.password_file)
    check("вторая учётная запись", alice.stdout.strip(),
          "USER add ok address=alice@example.test must_change=false quota=0")

    alias = cli(options, "alias", "add", "postmaster@example.test", "bob@example.test",
                 "--data-dir", data)
    check("алиас добавлен", alias.stdout.strip(),
          "ALIAS add ok address=postmaster@example.test target=bob@example.test")

    domains = cli(options, "domain", "list", "--data-dir", data).stdout
    check("встроенный профиль заменён", "litterkeep.test" in domains, False)
    check("домен в списке", "DOMAIN name=example.test kind=Owned primary=true" in domains, True)

    users = cli(options, "user", "list", "--data-dir", data).stdout
    check("must_change виден в списке",
          "USER address=bob@example.test key=bob@example.test enabled=true must_change=true quota=1048576" in users,
          True)

    aliases = cli(options, "alias", "list", "--data-dir", data).stdout
    check("алиас в списке", "ALIAS address=postmaster@example.test target=bob@example.test" in aliases, True)

    root = Path(data) / "registry"
    for kind in ("domains", "accounts", "aliases"):
        check(f"записи реестра {kind}", any((root / kind).iterdir()), True)

    report = cli(options, "check", "--data-dir", data)
    check("проверка целостности", report.stdout.startswith("CHECK ok"), True)

    print(f"ошибок: {len(failures)}")
    return 1 if failures else 0


def imap_login(options: argparse.Namespace, user: str, password: str) -> tuple[bool, str]:
    context = ssl.create_default_context(cafile=options.ca)
    context.check_hostname = False
    client = imaplib.IMAP4(options.host, options.imap_port)
    client.starttls(ssl_context=context)
    try:
        client.login(user, password)
    except imaplib.IMAP4.error as error:
        client.logout()
        return False, str(error)
    client.logout()
    return True, "ok"


def online(options: argparse.Namespace) -> int:
    failures: list[str] = []

    def check(name: str, actual: object, expected: object) -> None:
        if actual != expected:
            failures.append(name)
            print(f"FAIL {name}: получено {actual!r}, ожидалось {expected!r}")
            return
        print(f"PASS {name}: {actual!r}")

    password = Path(options.password_file).read_text(encoding="utf-8").strip()
    accepted, reason = imap_login(options, "bob@example.test", password)
    check("вход при must_change отвергнут", accepted, False)
    print("     ответ сервера: " + reason)

    context = ssl.create_default_context(cafile=options.ca)
    context.check_hostname = False
    smtp = smtplib.SMTP(options.host, options.smtp_port, timeout=20)
    smtp.ehlo()
    smtp.starttls(context=context)
    smtp.ehlo()
    smtp.login("alice@example.test", password)
    message = "\r\n".join(
        [
            "From: alice@example.test",
            "To: postmaster@example.test",
            f"Subject: {options.subject}",
            "Date: Sun, 20 Dec 2026 07:00:00 +0300",
            "Message-ID: <registry-alias-1@example.test>",
        ]
    ) + "\r\n\r\nbody of the registry alias acceptance\r\n"
    smtp.sendmail("alice@example.test", ["postmaster@example.test"], message.encode())
    smtp.quit()
    check("письмо на алиас принято", True, True)

    carol = cli(options, "user", "add", "carol@example.test", "--data-dir", options.data,
                 "--password-file", options.password_file)
    print("     запись CLI при запущенном сервере: exit="
          + str(carol.returncode) + " stdout=" + carol.stdout.strip()
          + " stderr=" + carol.stderr.strip())
    visible, _ = imap_login(options, "carol@example.test", password)
    check("новая запись не видна запущенному серверу", visible, False)

    drain = cli(options, "queue-drain", options.data, "127.0.0.1:1")
    check("второй писатель Store отвергнут", drain.returncode != 0, True)
    check("причина отказа", "writer" in (drain.stderr + drain.stdout), True)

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

    password = Path(options.password_file).read_text(encoding="utf-8").strip()
    new_password = Path(options.new_password_file).read_text(encoding="utf-8").strip()

    users = cli(options, "user", "list", "--data-dir", options.data).stdout
    check("must_change снят", "USER address=bob@example.test key=bob@example.test enabled=true must_change=false" in users, True)

    accepted, reason = imap_login(options, "bob@example.test", new_password)
    check("вход с новым паролем", accepted, True)
    if not accepted:
        print("     ответ сервера: " + reason)

    old, _ = imap_login(options, "bob@example.test", password)
    check("старый пароль отвергнут", old, False)

    carol, _ = imap_login(options, "carol@example.test", password)
    check("новая запись видна после перезапуска", carol, True)

    context = ssl.create_default_context(cafile=options.ca)
    context.check_hostname = False
    client = imaplib.IMAP4(options.host, options.imap_port)
    client.starttls(ssl_context=context)
    client.login("bob@example.test", new_password)
    status, _ = client.select("INBOX", readonly=True)
    check("INBOX открыт", status, "OK")
    status, data = client.search(None, "ALL")
    numbers = data[0].split() if status == "OK" and data and data[0] else []
    subjects: list[str] = []
    for number in numbers:
        status, payload = client.fetch(number, "(BODY.PEEK[HEADER.FIELDS (SUBJECT)])")
        if status != "OK":
            continue
        for part in payload:
            if isinstance(part, tuple):
                subjects.append(part[1].decode(errors="replace").split(":", 1)[-1].strip())
    client.logout()
    check("письмо на алиас доставлено", options.subject in subjects, True)

    print(f"ошибок: {len(failures)}")
    return 1 if failures else 0


def main() -> int:
    options = arguments()
    if options.phase == "offline":
        return offline(options)
    if options.phase == "online":
        return online(options)
    return verify(options)


if __name__ == "__main__":
    sys.exit(main())
