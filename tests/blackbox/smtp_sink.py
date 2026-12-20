"""Локальный приёмник SMTP для живых прогонов исходящей доставки.

Принимает одно или несколько писем по plaintext SMTP и сохраняет каждое
в отдельный файл. STARTTLS не объявляется: проверяется обычный маршрут.
"""

import argparse
import socketserver
from pathlib import Path


class Handler(socketserver.BaseRequestHandler):
    def handle(self) -> None:
        options = self.server.options
        self.request.sendall(b"220 sink.example.test ESMTP ready\r\n")
        buffer = b""
        while True:
            while b"\r\n" not in buffer:
                chunk = self.request.recv(4096)
                if not chunk:
                    return
                buffer += chunk
            line, buffer = buffer.split(b"\r\n", 1)
            command = line.decode(errors="replace").strip()
            upper = command.upper()
            if upper.startswith("EHLO") or upper.startswith("HELO"):
                self.request.sendall(b"250 sink.example.test\r\n")
                continue
            if upper.startswith("MAIL FROM") or upper.startswith("RCPT TO"):
                self.request.sendall(b"250 2.1.0 ok\r\n")
                continue
            if upper == "DATA":
                self.request.sendall(b"354 end with <CRLF>.<CRLF>\r\n")
                message = self.read_message(buffer)
                buffer = b""
                index = options.out.glob("received-*.eml")
                target = options.out / f"received-{len(list(index)):03d}.eml"
                target.write_bytes(message)
                with options.log.open("a", encoding="utf-8") as journal:
                    journal.write(f"stored {target.name} octets={len(message)}\n")
                self.request.sendall(b"250 2.0.0 queued\r\n")
                continue
            if upper == "QUIT":
                self.request.sendall(b"221 2.0.0 bye\r\n")
                return
            if upper == "RSET":
                self.request.sendall(b"250 2.0.0 ok\r\n")
                continue
            self.request.sendall(b"250 2.0.0 ok\r\n")

    def read_message(self, buffer: bytes) -> bytes:
        data = buffer
        while b"\r\n.\r\n" not in data:
            chunk = self.request.recv(65536)
            if not chunk:
                break
            data += chunk
        head, _, _ = data.partition(b"\r\n.\r\n")
        return head + b"\r\n"


class Server(socketserver.ThreadingTCPServer):
    allow_reuse_address = True
    daemon_threads = True

    def __init__(self, address: tuple[str, int], options: argparse.Namespace) -> None:
        self.options = options
        super().__init__(address, Handler)


def main() -> int:
    parser = argparse.ArgumentParser()
    parser.add_argument("--host", default="127.0.0.1")
    parser.add_argument("--port", type=int, required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--log", required=True)
    options = parser.parse_args()
    options.out = Path(options.out)
    options.out.mkdir(parents=True, exist_ok=True)
    options.log = Path(options.log)
    server = Server((options.host, options.port), options)
    print("sink ready", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
