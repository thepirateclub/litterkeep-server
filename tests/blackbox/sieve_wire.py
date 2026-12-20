"""Минимальный клиент ManageSieve для живых прогонов: STARTTLS, PLAIN, литералы."""

import base64
import socket
import ssl


class Sieve:
    """Соединение, чтение ответов до статуса и команды с литералами."""

    def __init__(self, host: str, port: int) -> None:
        self.sock = socket.create_connection((host, port), timeout=20)
        self.sock.settimeout(20)
        self.buffer = b""
        self.read_response()

    def read_line(self) -> str:
        while b"\r\n" not in self.buffer:
            chunk = self.sock.recv(4096)
            if not chunk:
                raise AssertionError("ManageSieve закрыл соединение")
            self.buffer += chunk
        line, self.buffer = self.buffer.split(b"\r\n", 1)
        return line.decode(errors="replace")

    def read_response(self) -> list[str]:
        lines: list[str] = []
        while True:
            line = self.read_line()
            lines.append(line)
            if line.startswith(("OK", "NO", "BYE")):
                return lines

    def send(self, command: str) -> list[str]:
        self.sock.sendall(command.encode() + b"\r\n")
        return self.read_response()

    def literal(self, command: str, source: bytes) -> list[str]:
        """Команда с литералом: заголовок, подтверждение сервера, затем данные."""
        self.sock.sendall(f"{command} {{{len(source)}}}\r\n".encode())
        ack = self.read_response()
        if not ack[-1].startswith("OK"):
            return ack
        self.sock.sendall(source + b"\r\n")
        return self.read_response()

    def starttls(self, ca: str) -> None:
        response = self.send("STARTTLS")
        if not response[-1].startswith("OK"):
            raise AssertionError("STARTTLS отклонён: " + "; ".join(response))
        context = ssl.create_default_context(cafile=ca)
        context.check_hostname = False
        self.sock = context.wrap_socket(self.sock)
        self.buffer = b""
        self.read_response()

    def authenticate(self, user: str, password: str) -> None:
        token = base64.b64encode(f"\0{user}\0{password}".encode()).decode()
        response = self.send('AUTHENTICATE "PLAIN" "' + token + '"')
        if not response[-1].startswith("OK"):
            raise AssertionError("AUTHENTICATE отклонён: " + "; ".join(response))

    def close(self) -> None:
        try:
            self.sock.close()
        except OSError:
            pass
