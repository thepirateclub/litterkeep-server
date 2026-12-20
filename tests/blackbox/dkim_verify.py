"""Независимый верификатор DKIM-подписи (relaxed/relaxed, rsa-sha256).

Реализация опирается только на RFC 6376 и публичный ключ из DNS-записи,
поэтому не использует код сервера.
"""

import argparse
import base64
import hashlib
from pathlib import Path

from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import padding, rsa


def split_message(raw: bytes) -> tuple[list[tuple[str, bytes]], bytes]:
    index = raw.find(b"\r\n\r\n")
    head = raw[:index] if index >= 0 else raw
    body = raw[index + 4:] if index >= 0 else b""
    headers: list[tuple[str, bytes]] = []
    for line in head.split(b"\r\n"):
        if line[:1] in (b" ", b"\t") and headers:
            name, value = headers[-1]
            headers[-1] = (name, value + b" " + line.strip())
            continue
        if b":" not in line:
            continue
        name, _, value = line.partition(b":")
        headers.append((name.strip().decode().lower(), value.strip()))
    return headers, body


def collapse(value: bytes) -> bytes:
    out = bytearray()
    space = False
    for byte in value:
        if byte in (0x20, 0x09):
            space = bool(out)
            continue
        if space:
            out.append(0x20)
            space = False
        out.append(byte)
    return bytes(out)


def canonical_header(name: str, value: bytes) -> bytes:
    return name.lower().encode() + b":" + collapse(value)


def canonical_body(body: bytes) -> bytes:
    lines = [collapse(line) for line in body.split(b"\r\n")]
    while lines and lines[-1] == b"":
        lines.pop()
    return b"".join(line + b"\r\n" for line in lines)


def tags(value: bytes) -> dict[str, str]:
    result: dict[str, str] = {}
    for part in value.decode().split(";"):
        part = part.strip()
        if not part:
            continue
        key, _, item = part.partition("=")
        result[key.strip()] = item.strip()
    return result


def read_tlv(data: bytes, index: int) -> tuple[int, bytes, int]:
    tag = data[index]
    index += 1
    length = data[index]
    index += 1
    if length & 0x80:
        count = length & 0x7F
        length = int.from_bytes(data[index:index + count], "big")
        index += count
    return tag, data[index:index + length], index + length


def parse_pkcs1(der: bytes) -> rsa.RSAPublicKey:
    tag, content, _ = read_tlv(der, 0)
    if tag != 0x30:
        raise ValueError("ключ не является DER SEQUENCE")
    first, modulus, next_index = read_tlv(content, 0)
    second, exponent, _ = read_tlv(content, next_index)
    if first != 0x02 or second != 0x02:
        raise ValueError("в ключе нет двух INTEGER")
    numbers = rsa.RSAPublicNumbers(
        int.from_bytes(exponent, "big"),
        int.from_bytes(modulus, "big"),
    )
    return numbers.public_key()


def public_key(record: str) -> rsa.RSAPublicKey:
    values = tags(record.encode())
    der = base64.b64decode(values["p"])
    try:
        key = serialization.load_der_public_key(der)
    except Exception:  # noqa: BLE001
        return parse_pkcs1(der)
    if not isinstance(key, rsa.RSAPublicKey):
        raise ValueError("ключ записи не RSA")
    return key


def verify(message: bytes, record: str) -> tuple[bool, list[str]]:
    headers, body = split_message(message)
    signature = next((value for name, value in headers if name == "dkim-signature"), None)
    if signature is None:
        return False, ["в сообщении нет заголовка DKIM-Signature"]
    try:
        key = public_key(record)
    except Exception as error:  # noqa: BLE001
        return False, [f"не удалось разобрать публичный ключ: {error}"]
    values = tags(signature)
    problems: list[str] = []
    if values.get("v") != "1":
        problems.append("версия подписи не 1")
    if values.get("a") != "rsa-sha256":
        problems.append("алгоритм не rsa-sha256")
    if values.get("c") != "relaxed/relaxed":
        problems.append("канонизация не relaxed/relaxed")
    body_hash = base64.b64encode(hashlib.sha256(canonical_body(body)).digest()).decode()
    if body_hash != values.get("bh"):
        problems.append("bh не совпадает с телом")
    signed = bytearray()
    used: set[int] = set()
    for name in values.get("h", "").split(":"):
        name = name.strip().lower()
        for index, (header_name, header_value) in enumerate(headers):
            if index in used or header_name != name:
                continue
            used.add(index)
            signed += canonical_header(name, header_value) + b"\r\n"
            break
        else:
            problems.append(f"нет заголовка {name} из h=")
    signature_value = signature
    marker = values.get("b", "")
    if marker:
        signature_value = signature.replace(marker.encode(), b"", 1)
    signed += canonical_header("dkim-signature", signature_value)
    try:
        key.verify(
            base64.b64decode(values.get("b", "")),
            bytes(signed),
            padding.PKCS1v15(),
            hashes.SHA256(),
        )
    except Exception as error:  # noqa: BLE001
        problems.append(f"подпись не прошла проверку: {error}")
    return not problems, problems


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--message", required=True)
    parser.add_argument("--record", required=True, help="файл с TXT-записью dkim-record")
    options = parser.parse_args()
    message = Path(options.message).read_bytes()
    record = Path(options.record).read_text(encoding="utf-8")
    record = record.split('"', 2)[1] if '"' in record else record
    ok, problems = verify(message, record)
    print("PASS подпись проверена" if ok else "FAIL " + "; ".join(problems))
    return 0 if ok else 1


if __name__ == "__main__":
    raise SystemExit(main())
