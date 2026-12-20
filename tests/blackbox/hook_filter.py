"""Внешний фильтр протокола хуков v1 (LKH1) для живого прогона.

Фильтр независим от кода сервера: обычный Unix-сокет и собственный разбор
кадров. Решение принимается по точке и содержимому конверта или тела.
"""

import argparse
import socketserver
import struct
import sys
from pathlib import Path

MAGIC = b"LKH1"
KIND_REQUEST = 1
KIND_RESPONSE = 2
KIND_GREETING = 3
HEADER_LEN = 20


def fnv1a(data: bytes) -> int:
    value = 0xCBF29CE484222325
    for byte in data:
        value ^= byte
        value = (value * 0x100000001B3) & 0xFFFFFFFFFFFFFFFF
    return value


def encode(kind: int, payload: bytes) -> bytes:
    header = MAGIC + bytes([kind, 0, 0, 0])
    header += struct.pack(">I", len(payload))
    header += struct.pack(">Q", fnv1a(payload))
    return header + payload


def read_exact(connection, count: int) -> bytes:
    buffer = b""
    while len(buffer) < count:
        chunk = connection.recv(count - len(buffer))
        if not chunk:
            raise ConnectionError("соединение закрыто до полного кадра")
        buffer += chunk
    return buffer


def read_frame(connection) -> tuple[int, bytes]:
    header = read_exact(connection, HEADER_LEN)
    if header[:4] != MAGIC:
        raise ValueError("неизвестная магия кадра")
    kind = header[4]
    length = struct.unpack(">I", header[8:12])[0]
    checksum = struct.unpack(">Q", header[12:20])[0]
    payload = read_exact(connection, length) if length else b""
    if fnv1a(payload) != checksum:
        raise ValueError("контрольная сумма кадра не совпала")
    return kind, payload


def parse_fields(payload: bytes) -> tuple[dict[str, str], bytes]:
    index = payload.find(b"\r\n\r\n")
    if index < 0:
        raise ValueError("в payload нет разделителя полей")
    fields: dict[str, str] = {}
    for line in payload[:index].decode().split("\r\n"):
        if not line:
            continue
        key, _, value = line.partition(":")
        fields[key.strip().lower()] = value.strip()
    return fields, payload[index + 4:]


def decide(point: str, fields: dict[str, str], body: bytes) -> tuple[str, int, str]:
    helo = fields.get("helo", "")
    if point == "rcpt_to":
        if helo.startswith("reject"):
            return "reject", 550, "recipient is not allowed"
        if helo.startswith("temp"):
            return "tempfail", 451, "try again later"
        if helo.startswith("quar"):
            return "quarantine", 0, "quarantine outside data_end"
    if point == "data_end":
        if b"X-Filter: quarantine" in body:
            return "quarantine", 0, "content policy"
        if b"X-Filter: reject" in body:
            return "reject", 550, "content is refused"
        if b"X-Filter: tempfail" in body:
            return "tempfail", 451, "content check is deferred"
    return "accept", 0, ""


class Handler(socketserver.BaseRequestHandler):
    def handle(self) -> None:
        options = self.server.options
        with options.log.open("a", encoding="utf-8") as journal:
            journal.write("connect\n")
        mode = options.mode_file.read_text(encoding="utf-8").strip() if options.mode_file.exists() else "normal"
        if mode == "broken":
            return
        self.request.sendall(encode(KIND_GREETING, b"version: 1\r\n\r\n"))
        kind, payload = read_frame(self.request)
        if kind != KIND_REQUEST:
            raise ValueError("ожидался кадр запроса")
        fields, body = parse_fields(payload)
        point = fields.get("point", "")
        verdict, code, reason = decide(point, fields, body)
        lines = [f"verdict: {verdict}"]
        if code:
            lines.append(f"code: {code}")
        if reason:
            lines.append(f"reason: {reason}")
        answer = ("\r\n".join(lines) + "\r\n\r\n").encode()
        self.request.sendall(encode(KIND_RESPONSE, answer))
        with options.log.open("a", encoding="utf-8") as journal:
            journal.write(
                f"point={point} mail_from={fields.get('mail_from', '')} "
                f"rcpt_to={fields.get('rcpt_to', '')} size={fields.get('size', '')} "
                f"verdict={verdict} mode={mode}\n"
            )


class Server(socketserver.ThreadingUnixStreamServer):
    daemon_threads = True

    def __init__(self, path: str, options: argparse.Namespace) -> None:
        self.options = options
        super().__init__(path, Handler)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--socket", required=True)
    parser.add_argument("--log", required=True)
    parser.add_argument("--mode-file", required=True)
    options = parser.parse_args()
    options.log = Path(options.log)
    options.mode_file = Path(options.mode_file)
    if Path(options.socket).exists():
        Path(options.socket).unlink()
    server = Server(options.socket, options)
    print("filter ready", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    return 0


if __name__ == "__main__":
    sys.exit(main())
