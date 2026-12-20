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
