//! Единый формат ошибок JSON API.

use axum::Json;
use axum::extract::rejection::JsonRejection;
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
/// Ошибка обработчика; ответ {"error": {"code", "message"}}.
#[derive(Debug, Eq, PartialEq)]
pub enum ApiError {
    BadRequest(String),
    Unauthorized,
    Forbidden,
    NotFound,
    PayloadTooLarge,
    BadGateway(String),
    GatewayTimeout,
}
impl ApiError {
    /// Статус, код и текст ошибки по контракту JSON API.
    pub fn parts(&self) -> (StatusCode, &'static str, &str) {
        match self {
            Self::BadRequest(message) => (StatusCode::BAD_REQUEST, "bad_request", message),
            Self::Unauthorized => (
                StatusCode::UNAUTHORIZED,
                "unauthorized",
                "authentication required",
            ),
            Self::Forbidden => (StatusCode::FORBIDDEN, "forbidden", "origin is not allowed"),
            Self::NotFound => (StatusCode::NOT_FOUND, "not_found", "not found"),
            Self::PayloadTooLarge => (
                StatusCode::PAYLOAD_TOO_LARGE,
                "payload_too_large",
                "request body is too large",
            ),
            Self::BadGateway(message) => (StatusCode::BAD_GATEWAY, "bad_gateway", message),
            Self::GatewayTimeout => (
                StatusCode::GATEWAY_TIMEOUT,
                "gateway_timeout",
                "the mail server did not answer in time",
            ),
        }
    }
}
impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let (status, code, message) = self.parts();
        let body = serde_json::json!({ "error": { "code": code, "message": message } });
        (status, Json(body)).into_response()
    }
}
impl From<JsonRejection> for ApiError {
    fn from(rejection: JsonRejection) -> Self {
        match rejection.status() {
            StatusCode::PAYLOAD_TOO_LARGE => Self::PayloadTooLarge,
            _ => Self::BadRequest(rejection.body_text()),
        }
    }
}

#[cfg(test)]
#[path = "error_tests.rs"]
mod error_tests;
