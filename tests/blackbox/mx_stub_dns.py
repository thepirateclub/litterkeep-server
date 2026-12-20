"""Подставной DNS-сервер для живой проверки MX-маршрутизации.

Отвечает на UDP-запросы по зоне из текстового файла и пишет журнал запросов,
чтобы приёмка видела порядок и состав обращений резолвера.
"""

import argparse
import socket
from pathlib import Path

TYPE_A = 1
TYPE_MX = 15
TYPE_AAAA = 28


def encode_name(name: str) -> bytes:
    result = b""
    for label in name.strip(".").split("."):
        result += bytes([len(label)]) + label.encode()
    return result + b"\x00"


def read_name(packet: bytes, offset: int) -> tuple[str, int]:
    labels: list[str] = []
    while True:
        length = packet[offset]
        offset += 1
        if length == 0:
            break
        labels.append(packet[offset:offset + length].decode())
        offset += length
    return ".".join(labels).lower(), offset


def load_zone(path: Path) -> dict[tuple[str, int], list[tuple[int, str]]]:
    zone: dict[tuple[str, int], list[tuple[int, str]]] = {}
    for line in path.read_text(encoding="utf-8").splitlines():
        line = line.strip()
        if not line or line.startswith("#"):
            continue
        kind, name, *rest = line.split()
        if kind == "MX":
            preference, exchange = rest
            zone.setdefault((name.lower(), TYPE_MX), []).append((int(preference), exchange))
            continue
        if kind == "A":
            zone.setdefault((name.lower(), TYPE_A), []).append((0, rest[0]))
            continue
        raise ValueError("неизвестная запись зоны: " + line)
    return zone


def answer(packet: bytes, zone: dict[tuple[str, int], list[tuple[int, str]]]) -> bytes:
    identifier = packet[0:2]
    name, offset = read_name(packet, 12)
    qtype = int.from_bytes(packet[offset:offset + 2], "big")
    question = packet[12:offset + 4]
    records = zone.get((name, qtype), [])
    known = any(key[0] == name for key in zone)
    flags = 0x8180 if known else 0x8183
    body = b""
    for preference, value in records:
        if qtype == TYPE_MX:
            rdata = preference.to_bytes(2, "big") + encode_name(value)
            rtype = TYPE_MX
        else:
            rdata = bytes(int(octet) for octet in value.split("."))
            rtype = TYPE_A
        body += encode_name(name) + rtype.to_bytes(2, "big") + b"\x00\x01"
        body += (60).to_bytes(4, "big") + len(rdata).to_bytes(2, "big") + rdata
    header = identifier + flags.to_bytes(2, "big") + b"\x00\x01"
    header += len(records).to_bytes(2, "big") + b"\x00\x00\x00\x00"
    return header + question + body


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, required=True)
    parser.add_argument("--zone", required=True)
    parser.add_argument("--log", required=True)
    options = parser.parse_args()
    zone = load_zone(Path(options.zone))
    journal = Path(options.log)
    sock = socket.socket(socket.AF_INET, socket.SOCK_DGRAM)
    sock.bind((options.host, options.port))
    print("stub dns ready", flush=True)
    while True:
        packet, peer = sock.recvfrom(4096)
        name, offset = read_name(packet, 12)
        qtype = int.from_bytes(packet[offset:offset + 2], "big")
        with journal.open("a", encoding="utf-8") as handle:
            handle.write(f"{name} {qtype}\n")
        sock.sendto(answer(packet, zone), peer)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
