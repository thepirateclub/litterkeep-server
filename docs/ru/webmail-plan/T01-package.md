# Задача T1: Рабочее пространство и каркас пакета

Часть плана реализации веб-почты. Сначала прочитайте [README.md](README.md): в нём изложены глобальные ограничения, общий контракт, формы JSON и факты о сервере.

**Файлы:**
- Изменить: `Cargo.toml` (добавить таблицу `[workspace]`)
- Изменить: `src/outbound_tls.rs` (`pub(crate) fn client_config` становится `pub fn client_config`; добавить `pub fn client_config_with_roots`)
- Изменить: `src/tls.rs` (добавить `pub fn ca_certificates`)
- Создать: `webmail/Cargo.toml`, `webmail/src/lib.rs`, `webmail/src/main.rs`, `webmail/src/api/mod.rs`, `webmail/src/api/health_tests.rs`

**Интерфейсы:**
- Использует: ничего.
- Предоставляет: `litterkeep_webmail::api::router() -> axum::Router`; `litterkeep_server::outbound_tls::client_config(&[u8]) -> io::Result<Arc<ClientConfig>>`, `litterkeep_server::outbound_tls::client_config_with_roots(&[Vec<u8>]) -> io::Result<Arc<ClientConfig>>` и `litterkeep_server::tls::ca_certificates(&[u8]) -> io::Result<Vec<Vec<u8>>>` как публичные функции.

- [ ] **Шаг 1: Добавить член рабочего пространства и зависимости**

Добавьте в корневой `Cargo.toml` после `[package]`:

```toml
[workspace]
members = ["webmail"]
```

Создайте `webmail/Cargo.toml`:

```toml
[package]
name = "litterkeep-webmail"
version = "0.1.0"
edition = "2024"
rust-version = "1.97"
description = "Webmail service for litterkeep-server: JSON API over IMAP, SMTP and ManageSieve."
license = "MIT"
publish = false

[[bin]]
name = "litterkeep-webmail"
path = "src/main.rs"

[dependencies]
litterkeep-server = { path = ".." }

[dev-dependencies]

[lints.rust]
unsafe_code = "deny"

[lints.clippy]
all = "warn"
```

Из каталога `webmail/` добавьте зависимости и позвольте cargo записать версии в манифест и lock-файл:

```powershell
cargo add axum
cargo add tokio --no-default-features --features rt-multi-thread,macros,net,time,signal,io-util,sync
cargo add serde --features derive
cargo add serde_json
cargo add rustls@0.23.45 --no-default-features --features std,ring,tls12
cargo add ring@0.17.14
cargo add --dev tower --features util
```

- [ ] **Шаг 2: Написать падающий тест**

Создайте `webmail/src/api/health_tests.rs`:

```rust
use super::router;
use axum::body::Body;
use axum::http::{Request, StatusCode};
use tower::ServiceExt;

#[tokio::test]
async fn health_returns_ok() {
    let request = Request::builder()
        .uri("/healthz")
        .body(Body::empty())
        .expect("request");
    let response = router().oneshot(request).await.expect("response");
    assert_eq!(response.status(), StatusCode::OK);
}
```

Создайте `webmail/src/lib.rs`:

```rust
//! Веб-почта: JSON API поверх IMAP, SMTP и ManageSieve.

#![deny(unsafe_code)]

pub mod api;
```

Создайте `webmail/src/api/mod.rs` с подключённым тестом и пока без обработчика:

```rust
//! Маршрутизатор HTTP: сборка приложения и служебный эндпоинт.

#[cfg(test)]
#[path = "health_tests.rs"]
mod health_tests;
```

- [ ] **Шаг 3: Запустить тест и убедиться, что он падает**

Запуск: `cargo test --locked -p litterkeep-webmail --lib`
Ожидается: FAIL, `cannot find function router in module api` (манифест новый, поэтому первый запуск без `--locked` обновляет `Cargo.lock`; выполните один раз `cargo build -p litterkeep-webmail` перед командой с `--locked`).

- [ ] **Шаг 4: Написать минимальную реализацию**

Замените `webmail/src/api/mod.rs`:

```rust
//! Маршрутизатор HTTP: сборка приложения и служебный эндпоинт.
use axum::{Router, routing::get};

/// Собирает приложение без состояния: эндпоинт живости.
pub fn router() -> Router {
    Router::new().route("/healthz", get(health))
}

async fn health() -> &'static str {
    "ok"
}

#[cfg(test)]
#[path = "health_tests.rs"]
mod health_tests;
```

Создайте `webmail/src/main.rs`:

```rust
use std::net::SocketAddr;
use std::process::ExitCode;

#[tokio::main]
async fn main() -> ExitCode {
    let bind = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "127.0.0.1:8080".to_owned());
    let address: SocketAddr = match bind.parse() {
        Ok(address) => address,
        Err(error) => {
            eprintln!("litterkeep-webmail: invalid bind address {bind}: {error}");
            return ExitCode::FAILURE;
        }
    };
    let listener = match tokio::net::TcpListener::bind(address).await {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("litterkeep-webmail: cannot bind {address}: {error}");
            return ExitCode::FAILURE;
        }
    };
    if let Err(error) = axum::serve(listener, litterkeep_webmail::api::router()).await {
        eprintln!("litterkeep-webmail: server stopped: {error}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
```

Расширьте TLS-помощники: в `src/outbound_tls.rs` замените `pub(crate) fn client_config(ca_der: &[u8])` на `pub fn client_config(ca_der: &[u8])` и добавьте `pub fn client_config_with_roots(certificates: &[Vec<u8>]) -> io::Result<Arc<ClientConfig>>`; `client_config` собирает конфигурацию с одним корнем через `client_config_with_roots(&[ca_der.to_vec()])`. В `src/tls.rs` добавьте `pub fn ca_certificates(bytes: &[u8]) -> io::Result<Vec<Vec<u8>>>`, который принимает PEM-набор с блоками `CERTIFICATE` или один сертификат DER.

- [ ] **Шаг 5: Запустить тесты и проверки**

Запуск: `cargo test --locked -p litterkeep-webmail --lib` - Ожидается: PASS, 1 тест.
Запуск: `cargo fmt --all`, `cargo fmt --all -- --check`, `cargo clippy --locked -p litterkeep-webmail --all-targets -- -D warnings`.
Запуск для корневого пакета, так как `src/outbound_tls.rs` и `src/tls.rs` изменились: `cargo clippy --locked --all-targets -- -D warnings` и `cargo test --locked --lib`.

- [ ] **Шаг 6: Коммит**

```powershell
git add Cargo.toml Cargo.lock src/outbound_tls.rs src/tls.rs webmail
git commit -m "feat: add webmail package skeleton with health endpoint"
```
