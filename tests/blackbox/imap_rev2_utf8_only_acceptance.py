"""Проверяет IMAP4rev2 (RFC 9051) и UTF8=ONLY (RFC 9755) сырым IMAP wire-клиентом."""

import argparse
import base64
import re
import socket
import ssl
from pathlib import Path

STANDARD = "standard"
UTF8_ONLY = "utf8-only"


class Client:
    def __init__(self, options: argparse.Namespace):
        self.options = options
        self.context = ssl.create_default_context(cafile=str(options.ca))
        self.sock = socket.create_connection((options.host, options.port), timeout=15)
        self.reader = self.sock.makefile("rb")
        self.counter = 0
        greeting = self.read_response()
        if not greeting.startswith(b"* OK"):
            raise AssertionError(f"bad IMAP greeting: {greeting!r}")

    def read_response(self) -> bytes:
        line = self.reader.readline()
        if not line:
            raise AssertionError("IMAP connection closed")
        if not line.endswith(b"\r\n"):
            raise AssertionError(f"unterminated IMAP response: {line!r}")
        line = line[:-2]
        match = re.search(rb"\{(\d+)\}$", line)
        if not match:
            return line
        size = int(match.group(1))
        payload = self.reader.read(size)
        if len(payload) != size or self.reader.read(2) != b"\r\n":
            raise AssertionError(f"truncated response literal: {line!r}")
        return line + b"\r\n" + payload

    def next_tag(self) -> bytes:
        self.counter += 1
        return f"A{self.counter:03d}".encode("ascii")

    def await_tag(self, tag: bytes, prefix=None):
        lines = [] if prefix is None else list(prefix)
        while True:
            line = self.read_response()
            if line.startswith(tag + b" "):
                return lines, line
            if line.startswith(b"+ "):
                raise AssertionError(f"unexpected continuation: {line!r}")
            lines.append(line)

    def command(self, text: bytes):
        tag = self.next_tag()
        self.sock.sendall(tag + b" " + text + b"\r\n")
        return self.await_tag(tag)

    def literal_append(self, tag: bytes, prefix: bytes, payload: bytes):
        header = prefix + b" {" + str(len(payload)).encode("ascii") + b"}\r\n"
        self.sock.sendall(tag + b" " + header)
        first = self.read_response()
        if first.startswith(tag + b" "):
            return [], first
        if not first.startswith(b"+ "):
            return self.await_tag(tag, [first])
        self.sock.sendall(payload + b"\r\n")
        return self.await_tag(tag)

    def starttls(self) -> None:
        _, tagged = self.command(b"STARTTLS")
        require(tagged, b"OK", "STARTTLS")
        self.sock = self.context.wrap_socket(self.sock, server_hostname=self.options.host)
        self.reader = self.sock.makefile("rb")

    def login(self, account: str, password: str) -> None:
        _, tagged = self.command(f'LOGIN {account} "{password}"'.encode("ascii"))
        require(tagged, b"OK", "LOGIN")

    def logout(self) -> None:
        lines, tagged = self.command(b"LOGOUT")
        require(tagged, b"OK", "LOGOUT")
        if not any(line.startswith(b"* BYE") for line in lines):
            raise AssertionError(f"LOGOUT omitted BYE: {lines!r}")


def require(tagged: bytes, expected: bytes, operation: str) -> bytes:
    parts = tagged.split(b" ", 2)
    if len(parts) < 2 or parts[1] != expected:
        raise AssertionError(f"{operation}: expected {expected!r}, got {tagged!r}")
    return parts[2] if len(parts) > 2 else b""


def require_contains(tagged: bytes, needle: bytes, operation: str) -> None:
    if needle not in tagged:
        raise AssertionError(f"{operation}: {needle!r} missing in {tagged!r}")


def joined(lines: list[bytes]) -> bytes:
    return b"\n".join(lines)


def row_index(lines: list[bytes], expected: bytes, operation: str) -> int:
    matches = [index for index, line in enumerate(lines) if line == expected]
    if len(matches) != 1:
        raise AssertionError(f"{operation}: expected one {expected!r}: {lines!r}")
    return matches[0]


def load_password(path: Path, account: str) -> str:
    for line in path.read_text(encoding="utf-8").splitlines():
        identity, separator, password = line.partition("\t")
        if separator and identity == account and password:
            return password
    raise AssertionError(f"acceptance credential for {account} is missing")


def capability(client: Client, operation: str) -> list[bytes]:
    lines, tagged = client.command(b"CAPABILITY")
    require(tagged, b"OK", f"{operation} CAPABILITY")
    rows = [line for line in lines if line.startswith(b"* CAPABILITY ")]
    if len(rows) != 1:
        raise AssertionError(f"{operation}: CAPABILITY rows are invalid: {lines!r}")
    return rows[0][len(b"* CAPABILITY ") :].split()


def require_once(tokens: list[bytes], token: bytes, operation: str) -> None:
    if tokens.count(token) != 1:
        raise AssertionError(f"{operation}: {token!r} count is not 1: {tokens!r}")


def require_standard_capability(tokens: list[bytes], operation: str) -> None:
    for token in (b"IMAP4rev1", b"IMAP4rev2", b"UTF8=ACCEPT"):
        require_once(tokens, token, operation)
    if b"UTF8=ONLY" in tokens:
        raise AssertionError(f"{operation}: UTF8=ONLY is forbidden here: {tokens!r}")


def require_utf8_only_capability(tokens: list[bytes], operation: str) -> None:
    for token in (b"IMAP4rev1", b"UTF8=ONLY"):
        require_once(tokens, token, operation)
    for token in (b"IMAP4rev2", b"UTF8=ACCEPT"):
        if token in tokens:
            raise AssertionError(f"{operation}: {token!r} is forbidden: {tokens!r}")


def append_message(client: Client, mailbox_wire: bytes, message: bytes):
    tag = client.next_tag()
    return client.literal_append(tag, b"APPEND " + mailbox_wire, message)


def esearch_row(lines: list[bytes], operation: str) -> bytes:
    rows = [line for line in lines if line.startswith(b"* ESEARCH ")]
    if len(rows) != 1:
        raise AssertionError(f"{operation}: ESEARCH rows are invalid: {lines!r}")
    return rows[0]


def verify_standard(options: argparse.Namespace, password: str) -> None:
    client = Client(options)
    tokens = capability(client, "standard cleartext")
    require_standard_capability(tokens, "standard cleartext")
    if b"STARTTLS" not in tokens or b"LOGINDISABLED" not in tokens:
        raise AssertionError(f"pre-TLS capability mismatch: {tokens!r}")
    client.starttls()
    tokens = capability(client, "standard TLS")
    require_standard_capability(tokens, "standard TLS")
    if b"AUTH=PLAIN" not in tokens or b"LOGINDISABLED" in tokens:
        raise AssertionError(f"post-TLS capability mismatch: {tokens!r}")
    client.login("bob", password)

    _, tagged = client.command(b'SELECT "INBOX"')
    require(tagged, b"OK", "pre-rev2 SELECT")
    _, tagged = client.command(b"CHECK")
    require(tagged, b"OK", "pre-rev2 CHECK")
    _, tagged = client.command(b"UNSELECT")
    require(tagged, b"OK", "UNSELECT")

    lines, tagged = client.command(b"ENABLE IMAP4rev2")
    require(tagged, b"OK", "ENABLE IMAP4rev2")
    if lines != [b"* ENABLED IMAP4rev2"]:
        raise AssertionError(f"ENABLE IMAP4rev2 reported {lines!r}")
    tokens = capability(client, "standard rev2")
    require_standard_capability(tokens, "standard rev2")

    _, tagged = client.command(b"CHECK")
    require(tagged, b"BAD", "rev2 CHECK")
    require_contains(tagged, b"IMAP4rev2", "rev2 CHECK")

    decomposed = "cafe\u0301"
    composed = "café"
    travel = "旅行"
    for name in (decomposed, travel, "dest-copy", "dest-move", "global"):
        _, tagged = client.command(f'CREATE "{name}"'.encode("utf-8"))
        require(tagged, b"OK", f"CREATE {name}")

    lines, tagged = client.command(b'LIST "" "*"')
    require(tagged, b"OK", "LIST all")
    listing = joined(lines)
    for name in (composed, travel):
        if f'"{name}"'.encode("utf-8") not in listing:
            raise AssertionError(f"LIST missed {name!r}: {listing!r}")
    patterns = f'LIST "" ("{composed}" "{travel}" "missing") RETURN (CHILDREN)'.encode("utf-8")
    lines, tagged = client.command(patterns)
    require(tagged, b"OK", "LIST multi-pattern")
    rows = [line for line in lines if line.startswith(b"* LIST ")]
    wanted = [f'"{composed}"'.encode("utf-8"), f'"{travel}"'.encode("utf-8")]
    if len(rows) != 2 or any(
        sum(row.count(item) for row in rows) != 1 for item in wanted
    ):
        raise AssertionError(f"LIST multi-pattern rows are invalid: {lines!r}")
    lines, tagged = client.command(f'LIST "" ("" "{composed}")'.encode("utf-8"))
    require(tagged, b"OK", "LIST empty pattern")
    if len([line for line in lines if line.startswith(b"* LIST ")]) != 1:
        raise AssertionError(f"empty pattern was not ignored: {lines!r}")

    oldname = f'* LIST () "/" "{composed}" ("OLDNAME" ("{decomposed}"))'.encode("utf-8")
    lines, tagged = client.command(f'SELECT "{decomposed}"'.encode("utf-8"))
    require(tagged, b"OK", "SELECT decomposed")
    require_contains(tagged, b"[READ-WRITE] SELECT completed", "SELECT decomposed")
    if oldname not in lines:
        raise AssertionError(f"SELECT OLDNAME missing: {lines!r}")

    lines, tagged = client.command(f'EXAMINE "{decomposed}"'.encode("utf-8"))
    require(tagged, b"OK", "EXAMINE decomposed")
    require_contains(tagged, b"[READ-ONLY] EXAMINE completed", "EXAMINE decomposed")
    if not any(line.startswith(b"* OK [CLOSED]") for line in lines):
        raise AssertionError(f"EXAMINE omitted CLOSED: {lines!r}")
    if oldname not in lines:
        raise AssertionError(f"EXAMINE OLDNAME missing: {lines!r}")

    lines, tagged = client.command(f'SELECT "{composed}"'.encode("utf-8"))
    require(tagged, b"OK", "SELECT composed")
    plain_list = f'* LIST () "/" "{composed}"'.encode("utf-8")
    if plain_list not in lines or any(b"OLDNAME" in line for line in lines):
        raise AssertionError(f"SELECT composed LIST mismatch: {lines!r}")

    messages = [
        f"From: bob@litterkeep.test\r\nSubject: café\r\n\r\nbody one\r\n".encode("utf-8"),
        b"From: bob@litterkeep.test\r\nSubject: second\r\n\r\nbody two\r\n",
    ]
    for index, message in enumerate(messages, start=1):
        _, tagged = append_message(client, f'"{composed}"'.encode("utf-8"), message)
        require(tagged, b"OK", f"APPEND {index}")
        require_contains(tagged, f"APPENDUID 1 {index}".encode("ascii"), f"APPEND {index}")

    lines, tagged = client.command(f'SELECT "{composed}"'.encode("utf-8"))
    require(tagged, b"OK", "SELECT for SEARCH")
    if b"* 2 EXISTS" not in lines:
        raise AssertionError(f"SELECT EXISTS mismatch: {lines!r}")

    lines, tagged = client.command(b"SEARCH ALL")
    require(tagged, b"OK", "SEARCH ALL")
    text = esearch_row(lines, "SEARCH ALL")
    if b"ALL 1:2" not in text or b"COUNT 2" not in text or b" UID " in text:
        raise AssertionError(f"rev2 SEARCH ALL mismatch: {text!r}")
    if any(line.startswith(b"* SEARCH") for line in lines):
        raise AssertionError(f"rev2 SEARCH ALL leaked legacy row: {lines!r}")

    lines, tagged = client.command(b"UID SEARCH ALL")
    require(tagged, b"OK", "UID SEARCH ALL")
    text = esearch_row(lines, "UID SEARCH ALL")
    if b" UID " not in text or b"ALL 1:2" not in text or b"COUNT 2" not in text:
        raise AssertionError(f"rev2 UID SEARCH mismatch: {text!r}")

    lines, tagged = client.command(b'SEARCH RETURN () SUBJECT "missing"')
    require(tagged, b"OK", "SEARCH empty result")
    text = esearch_row(lines, "SEARCH empty result")
    if b"COUNT 0" not in text or any(token in text for token in (b"ALL", b"MIN", b"MAX")):
        raise AssertionError(f"rev2 empty ESEARCH mismatch: {text!r}")

    lines, tagged = client.command(b"SEARCH RETURN (MIN) ALL")
    require(tagged, b"OK", "SEARCH RETURN MIN")
    text = esearch_row(lines, "SEARCH RETURN MIN")
    if b"MIN 1" not in text or b"COUNT 2" not in text:
        raise AssertionError(f"rev2 MIN ESEARCH mismatch: {text!r}")

    lines, tagged = client.command(b"SEARCH CHARSET UTF-8 ALL")
    require(tagged, b"OK", "rev2 SEARCH CHARSET UTF-8")
    if b"COUNT 2" not in esearch_row(lines, "rev2 SEARCH CHARSET UTF-8"):
        raise AssertionError(f"rev2 CHARSET mismatch: {lines!r}")

    _, tagged = client.command(b"SEARCH CHARSET KOI8-R ALL")
    require(tagged, b"NO", "rev2 SEARCH unsupported charset")
    require_contains(tagged, b"BADCHARSET", "rev2 unsupported charset")

    lines, tagged = client.command(b"SEARCH RETURN (SAVE) ALL")
    require(tagged, b"OK", "rev2 SEARCH SAVE")
    if any(line.startswith(b"* ESEARCH ") for line in lines):
        raise AssertionError(f"SAVE-only returned ESEARCH: {lines!r}")
    lines, tagged = client.command(b"FETCH $ (UID)")
    require(tagged, b"OK", "FETCH saved")
    if b"UID 1" not in joined(lines) or b"UID 2" not in joined(lines):
        raise AssertionError(f"FETCH saved UIDs mismatch: {lines!r}")

    status_command = f'STATUS "{composed}" (MESSAGES UIDNEXT UIDVALIDITY UNSEEN DELETED SIZE)'
    lines, tagged = client.command(status_command.encode("utf-8"))
    require(tagged, b"OK", "STATUS rev2")
    rows = [line for line in lines if line.startswith(b"* STATUS ")]
    if len(rows) != 1:
        raise AssertionError(f"STATUS rows are invalid: {lines!r}")
    status = rows[0]
    for token in (b"MESSAGES 2", b"UIDNEXT 3", b"UIDVALIDITY ", b"UNSEEN 2", b"DELETED 0"):
        if token not in status:
            raise AssertionError(f"STATUS missed {token!r}: {status!r}")
    if not re.search(rb"SIZE [1-9]\d*", status):
        raise AssertionError(f"STATUS SIZE missing: {status!r}")
    lines, tagged = client.command(f'STATUS "{composed}" (RECENT)'.encode("utf-8"))
    require(tagged, b"OK", "STATUS deprecated RECENT")
    if not any(b"RECENT " in line for line in lines if line.startswith(b"* STATUS ")):
        raise AssertionError(f"STATUS RECENT compatibility missing: {lines!r}")

    _, tagged = client.command(b'COPY 1 "dest-copy"')
    require(tagged, b"OK", "COPY")
    require_contains(tagged, b"[COPYUID 1 1 1]", "COPY")

    lines, tagged = client.command(b'MOVE 2 "dest-move"')
    require(tagged, b"OK", "MOVE")
    if b"COPYUID" in tagged or b"MOVE completed" not in tagged:
        raise AssertionError(f"MOVE tagged mismatch: {tagged!r}")
    if row_index(lines, b"* OK [COPYUID 1 2 1]", "MOVE") >= row_index(
        lines, b"* 2 EXPUNGE", "MOVE"
    ):
        raise AssertionError(f"COPYUID is not before EXPUNGE: {lines!r}")

    lines, tagged = client.command(b'UID MOVE 1 "dest-move"')
    require(tagged, b"OK", "UID MOVE")
    if b"COPYUID" in tagged:
        raise AssertionError(f"UID MOVE tagged leaked COPYUID: {tagged!r}")
    if row_index(lines, b"* OK [COPYUID 1 1 2]", "UID MOVE") >= row_index(
        lines, b"* 1 EXPUNGE", "UID MOVE"
    ):
        raise AssertionError(f"UID MOVE COPYUID is not before EXPUNGE: {lines!r}")

    for verb, mailbox in (("COPY", "missing-copy"), ("MOVE", "missing-move")):
        _, tagged = client.command(f'{verb} 1 "{mailbox}"'.encode("ascii"))
        require(tagged, b"NO", f"{verb} missing destination")
        require_contains(tagged, b"[TRYCREATE]", f"{verb} TRYCREATE")
        require_contains(tagged, verb.encode("ascii"), f"{verb} verb")

    tag = client.next_tag()
    _, tagged = client.literal_append(
        tag, b'APPEND "missing-append"', b"Subject: x\r\n\r\nbody\r\n"
    )
    require(tagged, b"NO", "APPEND missing")
    require_contains(tagged, b"[TRYCREATE]", "APPEND TRYCREATE")

    inner = (
        "Subject: Привет\r\nContent-Type: text/plain; charset=utf-8\r\n"
        "Content-Transfer-Encoding: 8bit\r\n\r\nТело вложенного письма\r\n"
    ).encode("utf-8")
    raw = (
        b"From: alice@litterkeep.test\r\nTo: bob@litterkeep.test\r\n"
        b"Content-Type: message/global\r\nContent-Transfer-Encoding: base64\r\n\r\n"
        + base64.b64encode(inner)
    )
    _, tagged = append_message(client, b'"global"', raw)
    require(tagged, b"OK", "APPEND message/global")
    _, tagged = client.command(b'SELECT "global"')
    require(tagged, b"OK", "SELECT global")
    lines, tagged = client.command(b"FETCH 1 (BODYSTRUCTURE)")
    require(tagged, b"OK", "FETCH BODYSTRUCTURE")
    if b'"MESSAGE" "GLOBAL"' not in joined(lines):
        raise AssertionError(f"rev2 message/global missing: {lines!r}")
    client.logout()


def verify_utf8_only(options: argparse.Namespace, password: str) -> None:
    client = Client(options)
    tokens = capability(client, "utf8-only cleartext")
    require_utf8_only_capability(tokens, "utf8-only cleartext")
    client.starttls()
    tokens = capability(client, "utf8-only TLS")
    require_utf8_only_capability(tokens, "utf8-only TLS")
    client.login("bob", password)
    tokens = capability(client, "utf8-only authenticated")
    require_utf8_only_capability(tokens, "utf8-only authenticated")

    gated = (
        b'SELECT "INBOX"', b'EXAMINE "INBOX"', b'LIST "" "*"',
        b'STATUS "INBOX" (MESSAGES)', b"SEARCH ALL", b'CREATE "x"',
        b"FETCH 1 (UID)", b"CHECK",
    )
    for command in gated:
        _, tagged = client.command(command)
        require(tagged, b"NO", f"pre-ENABLE {command!r}")
        require_contains(tagged, b"[CANNOT] ENABLE UTF8=ACCEPT required", f"pre-ENABLE {command!r}")

    tag = client.next_tag()
    client.sock.sendall(tag + b' APPEND "INBOX" {8}\r\n')
    rejected = client.read_response()
    if not rejected.startswith(tag + b" NO [CANNOT]"):
        raise AssertionError(f"pre-ENABLE literal was not rejected: {rejected!r}")
    _, tagged = client.command(b"NOOP")
    require(tagged, b"OK", "NOOP after rejected literal")

    for attempted in (b"ENABLE UTF8=ONLY", b"ENABLE IMAP4rev2"):
        lines, tagged = client.command(attempted)
        require(tagged, b"OK", attempted.decode("ascii"))
        if lines != [b"* ENABLED"]:
            raise AssertionError(f"{attempted!r} reported {lines!r}")
        _, tagged = client.command(b'SELECT "INBOX"')
        require(tagged, b"NO", "gate after ignored ENABLE")
        require_contains(tagged, b"[CANNOT]", "gate after ignored ENABLE")

    lines, tagged = client.command(b"ENABLE UTF8=ACCEPT")
    require(tagged, b"OK", "ENABLE UTF8=ACCEPT")
    if lines != [b"* ENABLED UTF8=ACCEPT"]:
        raise AssertionError(f"ENABLE UTF8=ACCEPT reported {lines!r}")
    tokens = capability(client, "utf8-only enabled")
    require_utf8_only_capability(tokens, "utf8-only enabled")

    lines, tagged = client.command(b'SELECT "INBOX"')
    require(tagged, b"OK", "post-ENABLE SELECT INBOX")
    if b'* LIST () "/" "INBOX"' not in lines or any(b"OLDNAME" in line for line in lines):
        raise AssertionError(f"post-ENABLE INBOX LIST mismatch: {lines!r}")
    _, tagged = client.command(b"CHECK")
    require(tagged, b"OK", "post-ENABLE CHECK")

    decomposed = "cafe\u0301"
    _, tagged = client.command(f'CREATE "{decomposed}"'.encode("utf-8"))
    require(tagged, b"OK", "CREATE decomposed")
    lines, tagged = client.command(f'SELECT "{decomposed}"'.encode("utf-8"))
    require(tagged, b"OK", "SELECT decomposed without rev2")
    if f'* LIST () "/" "café"'.encode("utf-8") not in lines or any(
        b"OLDNAME" in line for line in lines
    ):
        raise AssertionError(f"SELECT decomposed leaked OLDNAME: {lines!r}")

    travel = "旅行"
    literal_utf7 = "&ZcWITA-"
    for name in (travel, literal_utf7):
        _, tagged = client.command(f'CREATE "{name}"'.encode("utf-8"))
        require(tagged, b"OK", f"CREATE {name}")
    lines, tagged = client.command(b'LIST "" "*"')
    require(tagged, b"OK", "post-ENABLE LIST")
    listing = joined(lines)
    for name in (travel, literal_utf7):
        if f'"{name}"'.encode("utf-8") not in listing:
            raise AssertionError(f"LIST missed {name!r}: {listing!r}")
    lines, tagged = client.command(f'LIST "" "{literal_utf7}"'.encode("utf-8"))
    require(tagged, b"OK", "LIST literal UTF-7 name")
    if any(travel.encode("utf-8") in line for line in lines):
        raise AssertionError(f"modified UTF-7 was decoded: {lines!r}")
    lines, tagged = client.command(f'SELECT "{literal_utf7}"'.encode("utf-8"))
    require(tagged, b"OK", "SELECT literal UTF-7 name")
    if f'* LIST () "/" "{literal_utf7}"'.encode("utf-8") not in lines:
        raise AssertionError(f"literal UTF-7 select LIST mismatch: {lines!r}")

    lines, tagged = client.command(f'SELECT "{travel}"'.encode("utf-8"))
    require(tagged, b"OK", "SELECT UTF-8 mailbox")
    if f'* LIST () "/" "{travel}"'.encode("utf-8") not in lines:
        raise AssertionError(f"UTF-8 select LIST mismatch: {lines!r}")
    message = f"From: bob@litterkeep.test\r\nSubject: café\r\n\r\nbody\r\n".encode("utf-8")
    _, tagged = append_message(client, f'"{travel}"'.encode("utf-8"), message)
    require(tagged, b"OK", "post-ENABLE APPEND UTF-8")
    require_contains(tagged, b"APPENDUID 1 1", "post-ENABLE APPEND")
    lines, tagged = client.command(f'SELECT "{travel}"'.encode("utf-8"))
    require(tagged, b"OK", "SELECT travel after APPEND")
    if b"* 1 EXISTS" not in lines:
        raise AssertionError(f"travel EXISTS mismatch: {lines!r}")
    lines, tagged = client.command(b"SEARCH ALL")
    require(tagged, b"OK", "utf8-only SEARCH ALL")
    if b"* SEARCH 1" not in lines or any(line.startswith(b"* ESEARCH ") for line in lines):
        raise AssertionError(f"utf8-only SEARCH mismatch: {lines!r}")
    _, tagged = client.command(b"SEARCH CHARSET UTF-8 ALL")
    require(tagged, b"BAD", "utf8-only CHARSET")
    require_contains(tagged, b"UTF8=ACCEPT", "utf8-only CHARSET")
    client.logout()


def arguments() -> argparse.Namespace:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, required=True)
    parser.add_argument("--ca", type=Path, required=True)
    parser.add_argument("--credentials", type=Path, required=True)
    parser.add_argument("--profile", choices=(STANDARD, UTF8_ONLY), required=True)
    return parser.parse_args()


def main() -> None:
    options = arguments()
    password = load_password(options.credentials, "bob")
    if options.profile == STANDARD:
        verify_standard(options, password)
        print("IMAP4rev2 standard profile acceptance passed")
        return
    verify_utf8_only(options, password)
    print("IMAP UTF8=ONLY profile acceptance passed")


if __name__ == "__main__":
    main()
