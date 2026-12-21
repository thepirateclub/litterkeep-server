# Task T21: Documentation

Part of the webmail implementation plan. Read [README.md](README.md) first: it holds the global constraints, the shared contract, the JSON shapes and the server facts.

**Files:**
- Modify: `docs/webmail.md`, `docs/ru/webmail.md`, `docs/dependencies.md`, `docs/ru/dependencies.md`, `docs/README.md`, `docs/ru/README.md`

**Interfaces:**
- Consumes: rows T478 and T479, the stand files from T19, the scripts from T20.
- Produces: paired sections about the own service and its dependencies, updated navigation rows; `README.md` and `README.ru.md` are not touched.

- [ ] **Step 1: Extend the webmail document in both languages**

In `docs/webmail.md` and `docs/ru/webmail.md` replace the two mentions of `tests/blackbox/webmail_acceptance.py` in the Roundcube verification section with `tests/blackbox/roundcube_webmail_acceptance.py`. Insert before `## Configuration` in `docs/webmail.md`:

````markdown
## Own webmail service

The own webmail `litterkeep-webmail` is a workspace package `webmail/`: a JSON
API and the SPA from `webmail-ui/`, talking to IMAP 143, SMTP submission 25 and
ManageSieve 4190 over STARTTLS and never opening the Store. The image from
`deploy/webmail/Dockerfile` builds `webmail-ui` with `npm ci && npm run build`
(`node` stage), builds `litterkeep-webmail` in release (`rust:1.97-bookworm`)
and keeps `/usr/local/bin/litterkeep-webmail` and `/srv/webmail` in
`debian:bookworm-slim`. `deploy/webmail/compose.yaml` builds the `webmail`
service from the repository root, publishes
`${WEBMAIL_HOST_BIND:-127.0.0.1}:${WEBMAIL_HOST_PORT:-8080}:8080`, uses
`restart: unless-stopped` and mounts the CA read-only at
`/run/litterkeep/ca.pem`; `.env.example` lists the `WEBMAIL_*` variables.
The file also carries the three host-side variables `WEBMAIL_HOST_BIND`,
`WEBMAIL_HOST_PORT` and `WEBMAIL_HOST_CA_PATH`.

From `deploy/webmail` copy `.env.example` to `.env`, put the CA bundle at
`./ca.pem` (set `WEBMAIL_IMAP_ADDR`, `WEBMAIL_SMTP_ADDR`, `WEBMAIL_SIEVE_ADDR`
to the host reachable from the container and keep `WEBMAIL_SERVER_NAME` as the
certificate SAN), run `podman-compose up -d` and check
`curl http://127.0.0.1:8080/healthz` for `ok`. The container listens on
`0.0.0.0:8080`; `WEBMAIL_HOST_BIND` and `WEBMAIL_HOST_PORT` select the host side.
`tests/blackbox/webmail_acceptance.py` checks this API (matrix T479), the image
and stand are T478; the Roundcube script stays as
`tests/blackbox/roundcube_webmail_acceptance.py` (T475).
````

Insert before `## Конфигурация` in `docs/ru/webmail.md`:

````markdown
## Собственная веб-почта

Собственная веб-почта `litterkeep-webmail` - пакет workspace `webmail/`: JSON
API и SPA из `webmail-ui/`, работающие с IMAP 143, SMTP submission 25 и
ManageSieve 4190 по STARTTLS и не открывающие Store. Образ из
`deploy/webmail/Dockerfile` собирает `webmail-ui` командой
`npm ci && npm run build` (стадия `node`), собирает `litterkeep-webmail` в
release (`rust:1.97-bookworm`) и хранит `/usr/local/bin/litterkeep-webmail` и
`/srv/webmail` в `debian:bookworm-slim`. `deploy/webmail/compose.yaml` собирает
сервис `webmail` из корня репозитория, публикует
`${WEBMAIL_HOST_BIND:-127.0.0.1}:${WEBMAIL_HOST_PORT:-8080}:8080`, ставит
`restart: unless-stopped` и монтирует CA только на чтение в
`/run/litterkeep/ca.pem`; `.env.example` перечисляет переменные `WEBMAIL_*`.
Файл также содержит три переменные стороны хоста: `WEBMAIL_HOST_BIND`,
`WEBMAIL_HOST_PORT` и `WEBMAIL_HOST_CA_PATH`.

В `deploy/webmail` скопировать `.env.example` в `.env`, положить CA-набор в
`./ca.pem` (адреса `WEBMAIL_IMAP_ADDR`, `WEBMAIL_SMTP_ADDR`, `WEBMAIL_SIEVE_ADDR`
указывают на доступный из контейнера хост, `WEBMAIL_SERVER_NAME` остаётся
именем из SAN сертификата), выполнить `podman-compose up -d` и проверить
`curl http://127.0.0.1:8080/healthz` на `ok`. Контейнер слушает `0.0.0.0:8080`;
`WEBMAIL_HOST_BIND` и `WEBMAIL_HOST_PORT` задают сторону хоста.
`tests/blackbox/webmail_acceptance.py` проверяет этот API (матрица T479), образ
и стенд описаны в T478, скрипт Roundcube остаётся как
`tests/blackbox/roundcube_webmail_acceptance.py` (T475).
````

- [ ] **Step 2: Note the webmail package dependencies in both languages**

Insert into `docs/dependencies.md` before `## The project's own primitives`:

```markdown
## Webmail package

The webmail service is a workspace package `webmail/` (`litterkeep-webmail`).
Its direct production dependencies live only in `webmail/Cargo.toml`: `axum`,
`tokio`, `serde`, `serde_json`, `rustls` 0.23.45 (same version as the server)
and `ring` 0.17.14; `tower` is a dev-dependency. The root binary and its allowlist
(`argon2`, `rustls`, `ring`) stay unchanged; the service reuses `mime`, `sasl`
and the TLS client of the root package by a path dependency. The frontend
`webmail-ui/` adds npm build dependencies (React, TypeScript, Vite, Bootstrap
5.3.3, Bootstrap Icons 1.11.3) outside the Rust dependency graph.
```

Insert into `docs/ru/dependencies.md` before `## Собственные примитивы`:

```markdown
## Пакет веб-почты

Веб-почта - пакет workspace `webmail/` (`litterkeep-webmail`). Его прямые
production-зависимости живут только в `webmail/Cargo.toml`: `axum`, `tokio`,
`serde`, `serde_json`, `rustls` 0.23.45 (та же версия, что у сервера) и
`ring` 0.17.14; `tower` - dev-зависимость. Корневой бинарник и его allowlist (`argon2`,
`rustls`, `ring`) не изменены; сервис переиспользует `mime`, `sasl` и
TLS-клиент корневого пакета через path-зависимость. Фронтенд `webmail-ui/`
добавляет npm build-зависимости (React, TypeScript, Vite, Bootstrap 5.3.3,
Bootstrap Icons 1.11.3), в граф Rust-зависимостей они не входят.
```

- [ ] **Step 3: Update the navigation in both languages**

In `docs/README.md` replace the `webmail.md` row with:

```markdown
| [webmail.md](webmail.md) | Roundcube and the own webmail service: compose deployment, TLS and ManageSieve settings, folder subscriptions, live verification and boundaries |
```

The row `webmail-plan/README.md` already exists in `### Acceptance and operation`: do not add a second row, only replace its description with:

```markdown
| [webmail-plan/README.md](webmail-plan/README.md) | Implementation plan of the own webmail: task files, task map, shared contract and verification |
```

In `docs/ru/README.md` replace the `webmail.md` row with:

```markdown
| [webmail.md](webmail.md) | Roundcube и собственная веб-почта: развёртывание в compose, настройки TLS и ManageSieve, подписки на папки, живая проверка и границы |
```

The row `webmail-plan/README.md` already exists in `### Приёмка и эксплуатация`: do not add a second row, only replace its description with:

```markdown
| [webmail-plan/README.md](webmail-plan/README.md) | План реализации собственной веб-почты: файлы задач, карта задач, общий контракт и проверки |
```

- [ ] **Step 4: Check pairing, em dash, length and untouched READMEs**

Run:

```powershell
$pairs = @(("docs/webmail.md","docs/ru/webmail.md"),("docs/dependencies.md","docs/ru/dependencies.md"),("docs/README.md","docs/ru/README.md"))
foreach ($p in $pairs) { $en = @(Select-String -Path $p[0] -Pattern "^## ").Count; $ru = @(Select-String -Path $p[1] -Pattern "^## ").Count; "$($p[0])=$((Get-Content $p[0]).Count) $($p[1])=$((Get-Content $p[1]).Count) sections en=$en ru=$ru" }
$files = $pairs | ForEach-Object { $_[0], $_[1] }
Select-String -Path $files -Pattern ([char]0x2014)
git diff --name-only -- README.md README.ru.md
```

Expected: in every line `sections en` equals `sections ru`, every file is at most 500 lines, the em dash search prints nothing, the last command prints nothing, and `(Get-Content README.md).Count` and `(Get-Content README.ru.md).Count` both print `500`.

- [ ] **Step 5: Run the root gate**

Run: `cargo fmt --all -- --check`, `cargo clippy --locked --all-targets -- -D warnings`, `cargo test --locked --lib`.
Expected: PASS, root library suite 1389 passed, 4 ignored.

- [ ] **Step 6: Commit**

```powershell
git add docs/webmail.md docs/ru/webmail.md docs/dependencies.md docs/ru/dependencies.md docs/README.md docs/ru/README.md
git commit -m "docs: describe webmail service"
```
