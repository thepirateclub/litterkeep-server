"""Живой прогон импорта раскладки mailcow в litterkeep.

Фаза plan: dry-run импорта, проверка раскладки и отсутствия записи.
Фаза import: настоящий импорт с --passwords-out, счётчики и файл паролей.
Фаза verify: запущенный сервер, чтение импортированных писем через IMAP и
список Sieve-скриптов через ManageSieve.
"""

import argparse
import imaplib
import ssl
import subprocess
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).parent))

from sieve_wire import Sieve  # noqa: E402


def arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser()
    parser.add_argument("--phase", choices=["plan", "import", "verify"], required=True)
    parser.add_argument("--bin")
    parser.add_argument("--data")
    parser.add_argument("--vmail")
    parser.add_argument("--aliases")
    parser.add_argument("--passwords-out")
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--imap-port", type=int)
    parser.add_argument("--sieve-port", type=int)
    parser.add_argument("--ca")
    parser.add_argument("--user", default="bob@example.test")
    parser.add_argument("--password-file")
    parser.add_argument("--expect-accounts", type=int, default=0)
    parser.add_argument("--expect-inbox", type=int, default=0)
    parser.add_argument("--expect-junk", type=int, default=0)
    parser.add_argument("--expect-skipped-aliases", type=int, default=0)
    parser.add_argument("--expect-messages", type=int, default=0)
    parser.add_argument("--expect-aliases", type=int, default=0)
    parser.add_argument("--expect-aliases-added", type=int)
    parser.add_argument("--expect-sieve", type=int, default=0)
    parser.add_argument("--expect-encrypted", type=int, default=0)
    parser.add_argument("--expect-compressed", type=int, default=0)
    parser.add_argument("--expect-subject", default="mailcow imported message")
    parser.add_argument("--expect-junk-subject", default="mailcow junk message")
    parser.add_argument("--expect-script", default="mailcow")
    return parser.parse_args()


def require(options: argparse.Namespace, *names: str) -> None:
    for name in names:
        if getattr(options, name) is None:
            flag = name.replace("_", "-")
            raise SystemExit(f"--{flag} is required for phase {options.phase}")


def run_import(options: argparse.Namespace, *extra: str) -> subprocess.CompletedProcess:
    command = [
        options.bin,
        "import-mailcow",
        "--data-dir",
        options.data,
        "--vmail",
        options.vmail,
    ]
    if options.aliases:
        command += ["--aliases", options.aliases]
    command += list(extra)
    return subprocess.run(command, capture_output=True, text=True, timeout=300)


def plan(options: argparse.Namespace) -> int:
    require(options, "bin", "data", "vmail")
    failures: list[str] = []

    def check(name: str, actual: object, expected: object) -> None:
        if actual != expected:
            failures.append(name)
            print(f"FAIL {name}: получено {actual!r}, ожидалось {expected!r}")
            return
        print(f"PASS {name}: {actual!r}")

    result = run_import(options, "--dry-run")
    check("dry-run завершился", result.returncode, 0)
    check(
        "раскладка найдена",
        f"IMPORT layout domains=1 accounts={options.expect_accounts} dry_run=true" in result.stdout,
        True,
    )
    total = next(
        (line for line in result.stdout.splitlines() if line.startswith("IMPORT dry-run total")),
        "",
    )
    check("письма посчитаны", f"messages={options.expect_messages} " in total, True)
    check("шифрованные mail_crypt учтены", f"encrypted={options.expect_encrypted} " in total, True)
    check("сжатые Dovecot-LZ4 учтены", f"compressed={options.expect_compressed} " in total, True)
    check(
        "Sieve посчитан",
        f"sieve={options.expect_sieve} sieve_rejected=0" in total,
        True,
    )
    check("каталог данных не создан", Path(options.data).exists(), False)
    print(f"ошибок: {len(failures)}")
    return 1 if failures else 0


def real_import(options: argparse.Namespace) -> int:
    require(options, "bin", "data", "vmail")
    failures: list[str] = []

    def check(name: str, actual: object, expected: object) -> None:
        if actual != expected:
            failures.append(name)
            print(f"FAIL {name}: получено {actual!r}, ожидалось {expected!r}")
            return
        print(f"PASS {name}: {actual!r}")

    without_file = run_import(options)
    check("без --passwords-out импорт отвергнут", without_file.returncode != 0, True)
    check(
        "причина отказа",
        "--passwords-out is required" in without_file.stderr,
        True,
    )

    added = options.expect_aliases_added
    if added is None:
        added = options.expect_aliases
    result = run_import(options, "--passwords-out", options.passwords_out)
    check("импорт завершился", result.returncode, 0)
    check(
        "учётные записи созданы",
        f"IMPORT accounts_created={options.expect_accounts} aliases_added={added}" in result.stdout,
        True,
    )
    total = next(
        (line for line in result.stdout.splitlines() if line.startswith("IMPORT total")),
        "",
    )
    check("письма импортированы", f"messages={options.expect_messages} " in total, True)
    check("шифрованные mail_crypt учтены", f"encrypted={options.expect_encrypted} " in total, True)
    check("сжатые Dovecot-LZ4 учтены", f"compressed={options.expect_compressed} " in total, True)
    check(
        "Sieve-скрипт импортирован ровно один",
        f"sieve={options.expect_sieve} sieve_rejected=0" in total,
        True,
    )
    check(
        "алиасы пропущены по недопустимой цели",
        f"aliases_skipped={options.expect_skipped_aliases}" in result.stdout,
        True,
    )

    credentials = Path(options.passwords_out).read_text(encoding="utf-8").splitlines()
    check("файл паролей содержит записи", len(credentials), options.expect_accounts)

    listing = subprocess.run(
        [options.bin, "user", "list", "--data-dir", options.data],
        capture_output=True,
        text=True,
        timeout=60,
    ).stdout
    check("временные пароли требуют смены", listing.count("must_change=true"), options.expect_accounts)

    aliases = subprocess.run(
        [options.bin, "alias", "list", "--data-dir", options.data],
        capture_output=True,
        text=True,
        timeout=60,
    ).stdout
    check("алиасы перенесены", aliases.count("ALIAS address="), options.expect_aliases)

    print(f"ошибок: {len(failures)}")
    return 1 if failures else 0


def password_for(path: str, user: str) -> str:
    text = Path(path).read_text(encoding="utf-8")
    for line in text.splitlines():
        if "\t" not in line:
            continue
        address, value = line.split("\t", 1)
        if address.strip() == user:
            return value.strip()
    return text.strip()


def subjects(client: imaplib.IMAP4, numbers: list[bytes]) -> list[str]:
    found: list[str] = []
    for number in numbers:
        status, payload = client.fetch(number, "(BODY.PEEK[HEADER.FIELDS (SUBJECT)])")
        if status != "OK":
            continue
        for part in payload:
            if isinstance(part, tuple):
                found.append(part[1].decode(errors="replace").split(":", 1)[-1].strip())
    return found


def verify(options: argparse.Namespace) -> int:
    require(options, "imap_port", "sieve_port", "ca", "password_file")
    failures: list[str] = []

    def check(name: str, actual: object, expected: object) -> None:
        if actual != expected:
            failures.append(name)
            print(f"FAIL {name}: получено {actual!r}, ожидалось {expected!r}")
            return
        print(f"PASS {name}: {actual!r}")

    password = password_for(options.password_file, options.user)
    context = ssl.create_default_context(cafile=options.ca)
    context.check_hostname = False
    client = imaplib.IMAP4(options.host, options.imap_port)
    client.starttls(ssl_context=context)
    client.login(options.user, password)
    status, _ = client.select("INBOX", readonly=True)
    check("INBOX открыт", status, "OK")
    status, data = client.search(None, "ALL")
    numbers = data[0].split() if status == "OK" and data and data[0] else []
    check("число писем в INBOX", len(numbers), options.expect_inbox)
    check("тема импортированного письма", options.expect_subject in subjects(client, numbers), True)
    status, _ = client.select("Junk", readonly=True)
    check("Junk открыт", status, "OK")
    status, data = client.search(None, "ALL")
    junk_numbers = data[0].split() if status == "OK" and data and data[0] else []
    check("число писем в Junk", len(junk_numbers), options.expect_junk)
    check("тема письма в Junk", options.expect_junk_subject in subjects(client, junk_numbers), True)
    client.logout()

    sieve = Sieve(options.host, options.sieve_port)
    sieve.starttls(options.ca)
    sieve.authenticate(options.user, password)
    listing = sieve.send("LISTSCRIPTS")
    sieve.close()
    listed = [line for line in listing if f'"{options.expect_script}"' in line]
    check("Sieve-скрипт виден", bool(listed), True)
    check("Sieve-скрипт активен", any("ACTIVE" in line for line in listed), True)

    print(f"ошибок: {len(failures)}")
    return 1 if failures else 0


def main() -> int:
    options = arguments()
    if options.phase == "plan":
        return plan(options)
    if options.phase == "import":
        return real_import(options)
    return verify(options)


if __name__ == "__main__":
    sys.exit(main())
