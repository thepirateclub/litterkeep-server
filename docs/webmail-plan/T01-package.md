# Task T1: Workspace and package skeleton

Part of the webmail implementation plan. Read [README.md](README.md) first: it holds the global constraints, the shared contract, the JSON shapes and the server facts.

**Files:**
- Modify: `Cargo.toml` (add the `[workspace]` table)
- Modify: `src/outbound_tls.rs` (`pub(crate) fn client_config` becomes `pub fn client_config`; add `pub fn client_config_with_roots`)
- Modify: `src/tls.rs` (add `pub fn ca_certificates`)
- Create: `webmail/Cargo.toml`, `webmail/src/lib.rs`, `webmail/src/main.rs`, `webmail/src/api/mod.rs`, `webmail/src/api/health_tests.rs`

**Interfaces:**
- Consumes: nothing.
- Produces: `litterkeep_webmail::api::router() -> axum::Router`; `litterkeep_server::outbound_tls::client_config(&[u8]) -> io::Result<Arc<ClientConfig>>`, `litterkeep_server::outbound_tls::client_config_with_roots(&[Vec<u8>]) -> io::Result<Arc<ClientConfig>>` and `litterkeep_server::tls::ca_certificates(&[u8]) -> io::Result<Vec<Vec<u8>>>` as public functions.

- [ ] **Step 1: Add the workspace member and the dependencies**

Add to the root `Cargo.toml` after `[package]`:

```toml
[workspace]
members = ["webmail"]
```

Create `webmail/Cargo.toml`:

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

From `webmail/` add the dependencies and let cargo write the versions into the manifest and the lockfile:

```powershell
cargo add axum
cargo add tokio --no-default-features --features rt-multi-thread,macros,net,time,signal,io-util,sync
cargo add serde --features derive
cargo add serde_json
cargo add rustls@0.23.45 --no-default-features --features std,ring,tls12
cargo add ring@0.17.14
cargo add --dev tower --features util
```

- [ ] **Step 2: Write the failing test**

Create `webmail/src/api/health_tests.rs`:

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

Create `webmail/src/lib.rs`:

```rust
//! Веб-почта: JSON API поверх IMAP, SMTP и ManageSieve.

#![deny(unsafe_code)]

pub mod api;
```

Create `webmail/src/api/mod.rs` with the test wired and no handler yet:

```rust
//! Маршрутизатор HTTP: сборка приложения и служебный эндпоинт.

#[cfg(test)]
#[path = "health_tests.rs"]
mod health_tests;
```

- [ ] **Step 3: Run the test to verify it fails**

Run: `cargo test --locked -p litterkeep-webmail --lib`
Expected: FAIL, `cannot find function router in module api` (the manifest is new, so the first run without `--locked` updates `Cargo.lock`; run `cargo build -p litterkeep-webmail` once before the locked command).

- [ ] **Step 4: Write the minimal implementation**

Replace `webmail/src/api/mod.rs`:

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

Create `webmail/src/main.rs`:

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

Widen the TLS helpers: in `src/outbound_tls.rs` change `pub(crate) fn client_config(ca_der: &[u8])` to `pub fn client_config(ca_der: &[u8])` and add `pub fn client_config_with_roots(certificates: &[Vec<u8>]) -> io::Result<Arc<ClientConfig>>`; `client_config` builds a single-root config through `client_config_with_roots(&[ca_der.to_vec()])`. In `src/tls.rs` add `pub fn ca_certificates(bytes: &[u8]) -> io::Result<Vec<Vec<u8>>>`, which accepts a PEM bundle with `CERTIFICATE` blocks or one DER certificate.

- [ ] **Step 5: Run the tests and the gate**

Run: `cargo test --locked -p litterkeep-webmail --lib` - Expected: PASS, 1 test.
Run: `cargo fmt --all`, `cargo fmt --all -- --check`, `cargo clippy --locked -p litterkeep-webmail --all-targets -- -D warnings`.
Run for the root package, because `src/outbound_tls.rs` and `src/tls.rs` changed: `cargo clippy --locked --all-targets -- -D warnings` and `cargo test --locked --lib`.

- [ ] **Step 6: Commit**

```powershell
git add Cargo.toml Cargo.lock src/outbound_tls.rs src/tls.rs webmail
git commit -m "feat: add webmail package skeleton with health endpoint"
```
