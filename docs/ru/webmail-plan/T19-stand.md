# Задача T19: Образ контейнера и стенд compose

Часть плана реализации веб-почты. Сначала прочитайте [README.md](README.md): в нём изложены глобальные ограничения, общий контракт, формы JSON и факты о сервере.

**Файлы:**
- Создать: `deploy/webmail/Dockerfile`, `deploy/webmail/compose.yaml`, `deploy/webmail/.env.example`
- Изменить: `.dockerignore` (исключить `webmail-ui/node_modules` и `webmail-ui/dist` из контекста сборки)

**Интерфейсы:**
- Использует: `litterkeep-webmail` из `webmail/` (T1-T18), переменные `WEBMAIL_*` (T2), `/healthz` (T1); проект Vite `webmail-ui/` с `package-lock.json` и `npm run build` (F1).
- Предоставляет: образ `litterkeep-webmail:local` с `/usr/local/bin/litterkeep-webmail` и `/srv/webmail`; сервис compose `webmail`; `.env.example` с переменными `WEBMAIL_*`.
- Примечания: контекст сборки compose - `../..` (корень репозитория), потому что Dockerfile копирует из корня репозитория `Cargo.toml`, `Cargo.lock`, `src`, `webmail` и `webmail-ui`; `build: .` указывал бы на `deploy/webmail` и не мог бы скопировать исходники. Стадии `ui` нужен `webmail-ui/` из F1: запустите сборку образа после F1 или повторите её в F6.

- [ ] **Шаг 1: Написать Dockerfile, файл compose и шаблон окружения**

Создайте `deploy/webmail/Dockerfile`:

```dockerfile
FROM node:22-bookworm-slim AS ui
WORKDIR /build/webmail-ui
COPY webmail-ui/package.json webmail-ui/package-lock.json ./
RUN npm ci
COPY webmail-ui/ ./
RUN npm run build
FROM rust:1.97-bookworm AS rust
WORKDIR /build
COPY Cargo.toml Cargo.lock ./
COPY src ./src
COPY webmail ./webmail
RUN cargo build --locked --release -p litterkeep-webmail --bin litterkeep-webmail
FROM debian:bookworm-slim
RUN useradd --system --home-dir /nonexistent --shell /usr/sbin/nologin webmail
COPY --from=rust /build/target/release/litterkeep-webmail /usr/local/bin/litterkeep-webmail
COPY --from=ui /build/webmail-ui/dist /srv/webmail
USER webmail
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/litterkeep-webmail"]
```

Создайте `deploy/webmail/compose.yaml`:

```yaml
services:
  webmail:
    build:
      context: ../..
      dockerfile: deploy/webmail/Dockerfile
    image: ${WEBMAIL_IMAGE:-litterkeep-webmail:local}
    restart: unless-stopped
    environment:
      WEBMAIL_BIND: "0.0.0.0:8080"
      WEBMAIL_IMAP_ADDR: "${WEBMAIL_IMAP_ADDR:-mail.litterkeep.test:143}"
      WEBMAIL_IMAP_TLS: "${WEBMAIL_IMAP_TLS:-starttls}"
      WEBMAIL_SMTP_ADDR: "${WEBMAIL_SMTP_ADDR:-mail.litterkeep.test:25}"
      WEBMAIL_SMTP_TLS: "${WEBMAIL_SMTP_TLS:-starttls}"
      WEBMAIL_SIEVE_ADDR: "${WEBMAIL_SIEVE_ADDR:-mail.litterkeep.test:4190}"
      WEBMAIL_SIEVE_TLS: "${WEBMAIL_SIEVE_TLS:-starttls}"
      WEBMAIL_SERVER_NAME: "${WEBMAIL_SERVER_NAME:-mail.litterkeep.test}"
      WEBMAIL_CA_PATH: "/run/litterkeep/ca.pem"
      WEBMAIL_STATIC_DIR: "/srv/webmail"
      WEBMAIL_SESSION_TTL_SECS: "${WEBMAIL_SESSION_TTL_SECS:-28800}"
      WEBMAIL_MAX_BODY_BYTES: "${WEBMAIL_MAX_BODY_BYTES:-26214400}"
    volumes:
      - "${WEBMAIL_HOST_CA_PATH:-./ca.pem}:/run/litterkeep/ca.pem:ro"
    ports:
      - "${WEBMAIL_HOST_BIND:-127.0.0.1}:${WEBMAIL_HOST_PORT:-8080}:8080"
```

Создайте `deploy/webmail/.env.example`:

```dotenv
# Host address and port of the published HTTP port; the container listens on 0.0.0.0:8080.
WEBMAIL_HOST_BIND=127.0.0.1
WEBMAIL_HOST_PORT=8080
# Server CA bundle relative to this directory; mounted read-only at /run/litterkeep/ca.pem.
WEBMAIL_HOST_CA_PATH=./ca.pem
# Server endpoints as seen from the container; the certificate name is separate.
WEBMAIL_IMAP_ADDR=mail.litterkeep.test:143
WEBMAIL_IMAP_TLS=starttls
WEBMAIL_SMTP_ADDR=mail.litterkeep.test:25
WEBMAIL_SMTP_TLS=starttls
WEBMAIL_SIEVE_ADDR=mail.litterkeep.test:4190
WEBMAIL_SIEVE_TLS=starttls
# Must match a name in the SAN of the server certificate.
WEBMAIL_SERVER_NAME=mail.litterkeep.test
# Optional limits, session lifetime and image tag.
WEBMAIL_SESSION_TTL_SECS=28800
WEBMAIL_MAX_BODY_BYTES=26214400
WEBMAIL_IMAGE=litterkeep-webmail:local
```

- [ ] **Шаг 2: Проверить файл compose**

Запуск из `deploy/webmail`: `podman-compose -f compose.yaml config`
Ожидается: код выхода 0; отрендеренный конфиг содержит контекст сборки `../..` с Dockerfile `deploy/webmail/Dockerfile`, `restart: unless-stopped`, порт `127.0.0.1:8080:8080`, монтирование только для чтения `./ca.pem:/run/litterkeep/ca.pem:ro` и двенадцать переменных `WEBMAIL_*` в `environment`.

- [ ] **Шаг 3: Собрать образ**

Запуск из корня репозитория: `podman build -f deploy/webmail/Dockerfile -t litterkeep-webmail:local .`
Ожидается: PASS; стадия `ui` выполняет `npm ci` и `npm run build`, стадия `rust` собирает `litterkeep-webmail` в release с `--locked`, финальная стадия начинается с `debian:bookworm-slim`. Проверьте содержимое: `podman run --rm --entrypoint /bin/ls litterkeep-webmail:local -l /usr/local/bin/litterkeep-webmail /srv/webmail/index.html` перечисляет оба файла.

- [ ] **Шаг 4: Запустить стенд и проверить health**

Запуск из `deploy/webmail`:

```powershell
Copy-Item .env.example .env
# place the server CA bundle at ./ca.pem and point the three addresses at the host reachable from the container
podman-compose up -d
curl.exe -fsS http://127.0.0.1:8080/healthz
podman inspect (podman ps -q --filter name=webmail) --format "{{.HostConfig.RestartPolicy.Name}}"
podman-compose down
Remove-Item .env
```

Ожидается: `curl` печатает `ok` и завершается с кодом 0; `podman inspect` печатает `unless-stopped`. `.env` и `ca.pem` игнорируются Git и удаляются после проверки.

- [ ] **Шаг 5: Коммит**

```powershell
git add deploy/webmail
git commit -m "chore: add webmail image and compose stand"
```
