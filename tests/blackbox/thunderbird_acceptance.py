"""Проверяет совместимость Thunderbird с IMAP-сервером в изолированном профиле."""

from __future__ import annotations

import argparse
import base64
import ctypes
import json
import os
import re
import shutil
import ssl
import subprocess
import tempfile
import time
import uuid
from pathlib import Path

from cryptography import x509
from cryptography.hazmat.primitives import serialization

from operations_common import Checks, load_accounts, wait_until
from webmail_acceptance import imap_login, imap_search_uid, send_message


class SECItem(ctypes.Structure):
    _fields_ = [
        ("type", ctypes.c_int),
        ("data", ctypes.POINTER(ctypes.c_ubyte)),
        ("len", ctypes.c_int),
    ]


class CERTCertTrust(ctypes.Structure):
    _fields_ = [
        ("sslFlags", ctypes.c_uint),
        ("emailFlags", ctypes.c_uint),
        ("objectSigningFlags", ctypes.c_uint),
    ]


class Nss:
    """Минимальная обвязка NSS из установленного Thunderbird для профиля."""

    def __init__(self, thunderbird: Path, profile: Path):
        directory = thunderbird.parent
        library = directory / ("nss3.dll" if os.name == "nt" else "libnss3.so")
        if not library.exists():
            raise AssertionError(f"NSS library is missing next to {thunderbird}")
        if os.name == "nt":
            os.add_dll_directory(str(directory))
        nss = ctypes.CDLL(str(library))
        nss.NSS_InitReadWrite.argtypes = [ctypes.c_char_p]
        nss.NSS_InitReadWrite.restype = ctypes.c_int
        nss.NSS_Shutdown.restype = ctypes.c_int
        nss.PK11_GetInternalKeySlot.restype = ctypes.c_void_p
        nss.PK11_Authenticate.argtypes = [ctypes.c_void_p, ctypes.c_int, ctypes.c_void_p]
        nss.PK11_Authenticate.restype = ctypes.c_int
        nss.PK11_IsLoggedIn.argtypes = [ctypes.c_void_p, ctypes.c_void_p]
        nss.PK11_IsLoggedIn.restype = ctypes.c_int
        nss.PR_GetError.restype = ctypes.c_int
        nss.CERT_GetDefaultCertDB.restype = ctypes.c_void_p
        nss.CERT_DecodeCertFromPackage.argtypes = [ctypes.c_char_p, ctypes.c_int]
        nss.CERT_DecodeCertFromPackage.restype = ctypes.c_void_p
        nss.PK11_ImportCert.argtypes = [
            ctypes.c_void_p,
            ctypes.c_void_p,
            ctypes.c_ulong,
            ctypes.c_char_p,
            ctypes.c_int,
        ]
        nss.PK11_ImportCert.restype = ctypes.c_int
        nss.CERT_DecodeTrustString.argtypes = [ctypes.POINTER(CERTCertTrust), ctypes.c_char_p]
        nss.CERT_DecodeTrustString.restype = ctypes.c_int
        nss.CERT_ChangeCertTrust.argtypes = [
            ctypes.c_void_p,
            ctypes.c_void_p,
            ctypes.POINTER(CERTCertTrust),
        ]
        nss.CERT_ChangeCertTrust.restype = ctypes.c_int
        nss.CERT_FindCertByNickname.argtypes = [ctypes.c_void_p, ctypes.c_char_p]
        nss.CERT_FindCertByNickname.restype = ctypes.c_void_p
        nss.CERT_DestroyCertificate.argtypes = [ctypes.c_void_p]
        nss.PK11SDR_EncryptWithMechanism.argtypes = [
            ctypes.c_void_p,
            ctypes.POINTER(SECItem),
            ctypes.c_ulong,
            ctypes.POINTER(SECItem),
            ctypes.POINTER(SECItem),
            ctypes.c_void_p,
        ]
        nss.PK11SDR_EncryptWithMechanism.restype = ctypes.c_int
        nss.PK11SDR_Decrypt.argtypes = [
            ctypes.POINTER(SECItem),
            ctypes.POINTER(SECItem),
            ctypes.c_void_p,
        ]
        nss.PK11SDR_Decrypt.restype = ctypes.c_int
        self.nss = nss
        self.profile = profile
        self.slot = None
        self.nickname = b"litterkeep acceptance CA"

    def __enter__(self) -> "Nss":
        if self.nss.NSS_InitReadWrite(str(self.profile).encode("utf-8")) != 0:
            raise AssertionError(f"NSS_InitReadWrite failed: {self.nss.PR_GetError()}")
        self.slot = self.nss.PK11_GetInternalKeySlot()
        if not self.slot:
            raise AssertionError("NSS internal key slot is missing")
        if not self.nss.PK11_IsLoggedIn(self.slot, None):
            if self.nss.PK11_Authenticate(self.slot, 1, None) != 0:
                raise AssertionError(f"PK11_Authenticate failed: {self.nss.PR_GetError()}")
        return self

    def __exit__(self, exc_type, exc, tb) -> None:
        self.nss.NSS_Shutdown()

    @staticmethod
    def item(data: bytes):
        buffer = (ctypes.c_ubyte * len(data)).from_buffer_copy(data)
        return buffer, SECItem(0, ctypes.cast(buffer, ctypes.POINTER(ctypes.c_ubyte)), len(data))

    def import_ca(self, ca_pem: Path) -> None:
        certificate = x509.load_pem_x509_certificate(ca_pem.read_bytes())
        der = certificate.public_bytes(serialization.Encoding.DER)
        decoded = self.nss.CERT_DecodeCertFromPackage(der, len(der))
        if not decoded:
            raise AssertionError(f"CERT_DecodeCertFromPackage failed: {self.nss.PR_GetError()}")
        db = self.nss.CERT_GetDefaultCertDB()
        try:
            if self.nss.PK11_ImportCert(self.slot, decoded, 0, self.nickname, 0) != 0:
                raise AssertionError(f"PK11_ImportCert failed: {self.nss.PR_GetError()}")
            trust = CERTCertTrust()
            if self.nss.CERT_DecodeTrustString(ctypes.byref(trust), b"C,,") != 0:
                raise AssertionError("CERT_DecodeTrustString failed")
            if self.nss.CERT_ChangeCertTrust(db, decoded, ctypes.byref(trust)) != 0:
                raise AssertionError(f"CERT_ChangeCertTrust failed: {self.nss.PR_GetError()}")
            if not self.nss.CERT_FindCertByNickname(db, self.nickname):
                raise AssertionError("imported CA was not found by nickname")
        finally:
            self.nss.CERT_DestroyCertificate(decoded)

    def encrypt(self, text: str) -> str:
        data = text.encode("utf-8")
        buffer, item = self.item(data)
        key_id = SECItem(0, None, 0)
        result = SECItem()
        if self.nss.PK11SDR_EncryptWithMechanism(
            self.slot, ctypes.byref(key_id), 0x1082, ctypes.byref(item), ctypes.byref(result), None
        ) != 0:
            raise AssertionError(f"PK11SDR_EncryptWithMechanism failed: {self.nss.PR_GetError()}")
        raw = ctypes.string_at(result.data, result.len)
        raw_buffer, raw_item = self.item(raw)
        plain = SECItem()
        if self.nss.PK11SDR_Decrypt(ctypes.byref(raw_item), ctypes.byref(plain), None) != 0:
            raise AssertionError("PK11SDR_Decrypt failed")
        if ctypes.string_at(plain.data, plain.len) != data:
            raise AssertionError("SDR round trip mismatch")
        return base64.b64encode(raw).decode("ascii")


def launch_thunderbird(thunderbird: Path, profile: Path, log_base: Path | None) -> subprocess.Popen:
    environment = os.environ.copy()
    if log_base is not None:
        log_base.parent.mkdir(parents=True, exist_ok=True)
        environment.update(
            {
                "MOZ_LOG": "IMAP:5,SMTP:5,timestamp",
                "MOZ_LOG_FILE": str(log_base),
                "NSPR_LOG_MODULES": "IMAP:5,SMTP:5",
                "NSPR_LOG_FILE": str(log_base),
            }
        )
    arguments = [str(thunderbird), "-no-remote", "-headless", "-profile", str(profile)]
    return subprocess.Popen(
        arguments,
        env=environment,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )


def stop_thunderbird(process: subprocess.Popen) -> None:
    if process.poll() is not None:
        return
    if os.name == "nt":
        subprocess.run(
            ["taskkill", "/PID", str(process.pid), "/T", "/F"],
            capture_output=True,
            timeout=30,
        )
        time.sleep(1)
    else:
        process.terminate()
        try:
            process.wait(timeout=10)
        except subprocess.TimeoutExpired:
            process.kill()
    try:
        process.wait(timeout=15)
    except subprocess.TimeoutExpired:
        pass


def login_entry(login_id: int, origin: str, encrypted_username: str, encrypted_password: str, timestamp: int) -> dict:
    return {
        "id": login_id,
        "hostname": origin,
        "httpRealm": origin,
        "formSubmitURL": None,
        "usernameField": "",
        "passwordField": "",
        "encryptedUsername": encrypted_username,
        "encryptedPassword": encrypted_password,
        "guid": "{" + str(uuid.uuid4()) + "}",
        "encType": 1,
        "timeCreated": timestamp,
        "timeLastUsed": timestamp,
        "timePasswordChanged": timestamp,
        "timesUsed": 1,
    }


def write_profile(
    profile: Path,
    account: str,
    encrypted_username: str,
    encrypted_password: str,
    imap_host: str,
    imap_port: int,
    smtp_host: str,
    smtp_port: int,
) -> None:
    timestamp = int(time.time() * 1000)
    logins = {
        "logins": [
            login_entry(1, f"imap://{imap_host}", encrypted_username, encrypted_password, timestamp),
            login_entry(2, f"smtp://{smtp_host}", encrypted_username, encrypted_password, timestamp),
        ],
        "potentiallyVulnerablePasswords": [],
        "dismissedBreachAlertsByLoginGUID": {},
        "nextId": 3,
        "version": 3,
    }
    (profile / "logins.json").write_text(json.dumps(logins), encoding="utf-8")
    prefs = [
        'user_pref("mail.account.account1.identities", "id1");',
        'user_pref("mail.account.account1.server", "server1");',
        'user_pref("mail.account.lastKey", 1);',
        'user_pref("mail.accountmanager.accounts", "account1");',
        'user_pref("mail.accountmanager.defaultaccount", "account1");',
        'user_pref("mail.accountmanager.localfoldersserver", "server2");',
        'user_pref("mail.identity.id1.compose_html", false);',
        'user_pref("mail.identity.id1.fullName", "Alice");',
        'user_pref("mail.identity.id1.smtpServer", "smtp1");',
        f'user_pref("mail.identity.id1.useremail", "{account}");',
        'user_pref("mail.identity.id1.valid", true);',
        'user_pref("mail.server.server1.authMethod", 3);',
        'user_pref("mail.server.server1.check_new_mail", true);',
        'user_pref("mail.server.server1.check_time", 1);',
        f'user_pref("mail.server.server1.directory-rel", "[ProfD]ImapMail/{imap_host}");',
        f'user_pref("mail.server.server1.hostname", "{imap_host}");',
        'user_pref("mail.server.server1.login_at_startup", true);',
        f'user_pref("mail.server.server1.name", "{account}");',
        f'user_pref("mail.server.server1.port", {imap_port});',
        'user_pref("mail.server.server1.socketType", 2);',
        'user_pref("mail.server.server1.type", "imap");',
        f'user_pref("mail.server.server1.userName", "{account}");',
        'user_pref("mail.server.server1.valid", true);',
        'user_pref("mail.server.server2.directory-rel", "[ProfD]Mail/Local Folders");',
        'user_pref("mail.server.server2.hostname", "Local Folders");',
        'user_pref("mail.server.server2.name", "Local Folders");',
        'user_pref("mail.server.server2.type", "none");',
        'user_pref("mail.server.server2.userName", "nobody");',
        'user_pref("mail.server.server2.port", 0);',
        'user_pref("mail.server.server2.valid", true);',
        'user_pref("mail.smtpserver.smtp1.authMethod", 3);',
        'user_pref("mail.smtpserver.smtp1.description", "litterkeep test");',
        f'user_pref("mail.smtpserver.smtp1.hostname", "{smtp_host}");',
        f'user_pref("mail.smtpserver.smtp1.port", {smtp_port});',
        'user_pref("mail.smtpserver.smtp1.try_ssl", 2);',
        f'user_pref("mail.smtpserver.smtp1.username", "{account}");',
        'user_pref("mail.smtpservers", "smtp1");',
        'user_pref("mailnews.tcptimeout", 60);',
    ]
    (profile / "user.js").write_text("\n".join(prefs) + "\n", encoding="utf-8")


def protocol_summary(log_text: str) -> dict:
    lines = log_text.splitlines()
    statuses = {"OK": 0, "NO": 0, "BAD": 0}
    for line in lines:
        marker = "CreateNewLineFromSocket: "
        if marker not in line:
            continue
        payload = line.split(marker, 1)[1].strip()
        parts = payload.split()
        if len(parts) >= 2 and parts[0] != "*" and parts[1] in statuses:
            statuses[parts[1]] += 1
    lower = log_text.lower()
    version = None
    match = re.search(r'ID \("name" "Thunderbird" "version" "([^"]+)"\)', log_text)
    if match:
        version = match.group(1)
    sends = [line.lower() for line in lines if "SendData:" in line]
    def sent(fragment: str) -> bool:
        return any(fragment in line for line in sends)
    return {
        "statuses": statuses,
        "version": version,
        "starttls": sent("starttls"),
        "authenticate_plain": sent("authenticate plain"),
        "enable_utf8": sent("enable utf8=accept"),
        "list_subscribed": sent("list (subscribed)") and sent("return (special-use)"),
        "select_inbox": sent('select "inbox"'),
        "fetch_flags": sent("uid fetch 1:* (flags)"),
        "fetch_headers": "body.peek[header.fields" in lower and "uid fetch" in lower,
        "fetch_body": "body.peek[]" in lower,
        "namespace": sent("namespace"),
    }


def run(options: argparse.Namespace) -> int:
    checks = Checks("thunderbird")
    accounts = load_accounts(Path(options.accounts))
    user = f"{options.user}@{options.domain}"
    peer = f"{options.peer}@{options.domain}"
    for name in (options.user, options.peer):
        if name not in accounts:
            raise AssertionError(f"account is missing in {options.accounts}: {name}")
    context = ssl.create_default_context(cafile=str(options.ca))
    stamp = str(int(time.time() * 1000))
    subject = f"Thunderbird probe {stamp}"
    body_marker = f"Probe body {stamp}."
    body = f"{body_marker} Привет Thunderbird."
    work_root = Path(options.work_dir) if options.work_dir else Path(tempfile.gettempdir())
    work_root.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix="tb-accept-", dir=str(work_root)))
    profile = work / "profile"
    profile.mkdir()
    process = None
    try:
        seed_error = None
        try:
            send_message(
                options.smtp_host, options.smtp_port, context,
                peer, accounts[options.peer], user, subject, body, options.timeout,
            )
        except Exception as error:
            seed_error = error
        checks.ok("independent SMTP delivers seed", seed_error is None, seed_error)

        client = imap_login(
            options.imap_host, options.imap_port, context, user, accounts[options.user], options.timeout
        )
        try:
            imap_search_uid(client, "INBOX", subject)
            checks.ok("independent IMAP finds seed", True, subject)
        finally:
            client.logout()

        first = launch_thunderbird(Path(options.thunderbird), profile, None)
        process = first
        wait_until(
            lambda: (profile / "cert9.db").exists()
            and (profile / "key4.db").exists()
            and (profile / "prefs.js").exists(),
            timeout=60,
            interval=0.5,
            description="Thunderbird profile files",
        )
        time.sleep(3)
        stop_thunderbird(first)
        process = None
        lock = profile / "parent.lock"
        if lock.exists():
            lock.unlink()
        checks.ok("profile initialized", (profile / "cert9.db").exists() and (profile / "key4.db").exists())

        with Nss(Path(options.thunderbird), profile) as nss:
            nss.import_ca(Path(options.ca))
            checks.ok("CA imported into profile", True)
            encrypted_username = nss.encrypt(user)
            encrypted_password = nss.encrypt(accounts[options.user])
        write_profile(
            profile, user, encrypted_username, encrypted_password,
            options.imap_host, options.imap_port, options.smtp_host, options.smtp_port,
        )
        checks.ok("logins.json written", (profile / "logins.json").exists())

        log_base = work / "tblogs" / "tb"
        second = launch_thunderbird(Path(options.thunderbird), profile, log_base)
        process = second
        inbox = profile / "ImapMail" / options.imap_host / "INBOX"
        summary_file = profile / "ImapMail" / options.imap_host / "INBOX.msf"
        wait_until(
            lambda: inbox.exists() and subject.encode("utf-8") in inbox.read_bytes(),
            timeout=options.timeout * 2,
            interval=0.5,
            description="Thunderbird INBOX with seed subject",
        )

        time.sleep(2)
        stop_thunderbird(second)
        process = None
        checks.ok("INBOX local file contains subject", subject.encode("utf-8") in inbox.read_bytes())
        checks.ok("INBOX.msf contains subject", summary_file.exists() and subject.encode("utf-8") in summary_file.read_bytes())
        checks.ok("INBOX local file contains body", body_marker.encode("utf-8") in inbox.read_bytes())

        logs = sorted(log_base.parent.glob("tb*.moz_log"))
        log_text = "\n".join(item.read_bytes().decode("utf-8", "replace") for item in logs)
        checks.ok("protocol log exists", bool(log_text))
        summary = protocol_summary(log_text)
        checks.ok("Thunderbird identified itself", bool(summary["version"]), summary["version"])
        checks.ok("STARTTLS sent", summary["starttls"])
        checks.ok("AUTHENTICATE PLAIN sent", summary["authenticate_plain"])
        checks.ok("ENABLE UTF8=ACCEPT sent", summary["enable_utf8"])
        checks.ok("subscribed LIST with special-use sent", summary["list_subscribed"])
        checks.ok("SELECT INBOX sent", summary["select_inbox"])
        checks.ok("UID FETCH flags sent", summary["fetch_flags"])
        checks.ok("UID FETCH headers sent", summary["fetch_headers"])
        checks.ok("UID FETCH full body sent", summary["fetch_body"])
        checks.ok("NAMESPACE sent", summary["namespace"])
        checks.check("server OK responses present", summary["statuses"]["OK"] > 0, True)
        checks.check("server BAD responses", summary["statuses"]["BAD"], 0)
        checks.check("server NO responses", summary["statuses"]["NO"], 0)
        return checks.finish()
    finally:
        if process is not None:
            stop_thunderbird(process)
        for _ in range(20):
            shutil.rmtree(work, ignore_errors=True)
            if not work.exists():
                break
            time.sleep(0.5)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--thunderbird", required=True, help="path to thunderbird executable")
    parser.add_argument("--ca", required=True)
    parser.add_argument("--accounts", required=True)
    parser.add_argument("--imap-host", default="127.0.0.1")
    parser.add_argument("--imap-port", type=int, default=143)
    parser.add_argument("--smtp-host", default="127.0.0.1")
    parser.add_argument("--smtp-port", type=int, default=25)
    parser.add_argument("--domain", default="litterkeep.test")
    parser.add_argument("--user", default="alice")
    parser.add_argument("--peer", default="bob")
    parser.add_argument("--timeout", type=float, default=30)
    parser.add_argument("--work-dir")
    options = parser.parse_args()
    return run(options)


if __name__ == "__main__":
    raise SystemExit(main())
