# Task T19: Container image and compose stand

Part of the webmail implementation plan. Read [README.md](README.md) first: it holds the global constraints, the shared contract, the JSON shapes and the server facts.

**Files:**
- Create: `deploy/webmail/Dockerfile`, `deploy/webmail/compose.yaml`, `deploy/webmail/.env.example`
- Change: `.dockerignore` (exclude `webmail-ui/node_modules` and `webmail-ui/dist` from the build context)

**Interfaces:**
- Consumes: `litterkeep-webmail` from `webmail/` (T1-T18), the `WEBMAIL_*` variables (T2), `/healthz` (T1); the Vite project `webmail-ui/` with `package-lock.json` and `npm run build` (F1).
- Produces: image `litterkeep-webmail:local` with `/usr/local/bin/litterkeep-webmail` and `/srv/webmail`; compose service `webmail`; `.env.example` with `WEBMAIL_*` variables.
- Notes: the compose build context is `../..` (repository root), because the Dockerfile copies `Cargo.toml`, `Cargo.lock`, `src`, `webmail` and `webmail-ui` from the repository root; `build: .` would point at `deploy/webmail` and could not copy any source. The `ui` stage needs `webmail-ui/` from F1: run the image build after F1 or repeat it in F6.

- [ ] **Step 1: Write the Dockerfile, the compose file and the environment template**

Create `deploy/webmail/Dockerfile`:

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

Create `deploy/webmail/compose.yaml`:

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

Create `deploy/webmail/.env.example`:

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

- [ ] **Step 2: Check the compose file**

Run from `deploy/webmail`: `podman-compose -f compose.yaml config`
Expected: exit 0; the rendered config has build context `../..` with Dockerfile `deploy/webmail/Dockerfile`, `restart: unless-stopped`, port `127.0.0.1:8080:8080`, the read-only mount `./ca.pem:/run/litterkeep/ca.pem:ro`, and the twelve `WEBMAIL_*` variables in `environment`.

- [ ] **Step 3: Build the image**

Run from the repository root: `podman build -f deploy/webmail/Dockerfile -t litterkeep-webmail:local .`
Expected: PASS; the `ui` stage runs `npm ci` and `npm run build`, the `rust` stage builds `litterkeep-webmail` in release with `--locked`, the final stage starts from `debian:bookworm-slim`. Check the contents: `podman run --rm --entrypoint /bin/ls litterkeep-webmail:local -l /usr/local/bin/litterkeep-webmail /srv/webmail/index.html` lists both files.

- [ ] **Step 4: Start the stand and check health**

Run from `deploy/webmail`:

```powershell
Copy-Item .env.example .env
# place the server CA bundle at ./ca.pem and point the three addresses at the host reachable from the container
podman-compose up -d
curl.exe -fsS http://127.0.0.1:8080/healthz
podman inspect (podman ps -q --filter name=webmail) --format "{{.HostConfig.RestartPolicy.Name}}"
podman-compose down
Remove-Item .env
```

Expected: `curl` prints `ok` and exits 0; `podman inspect` prints `unless-stopped`. `.env` and `ca.pem` are ignored by Git and removed after the check.

- [ ] **Step 5: Commit**

```powershell
git add deploy/webmail
git commit -m "chore: add webmail image and compose stand"
```
