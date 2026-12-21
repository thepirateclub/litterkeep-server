//! Проверка Origin на изменяющих запросах в дополнение к SameSite=Strict.

use super::auth::is_https;
use crate::error::ApiError;
use axum::extract::Request;
use axum::http::{HeaderMap, Method, header};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};

/// Отвергает изменяющий запрос с чужим Origin; запрос без Origin пропускается.
pub async fn check(request: Request, next: Next) -> Response {
    if is_unsafe(request.method()) && !origin_matches(request.headers()) {
        return ApiError::Forbidden.into_response();
    }
    next.run(request).await
}

fn is_unsafe(method: &Method) -> bool {
    matches!(
        *method,
        Method::POST | Method::PUT | Method::DELETE | Method::PATCH
    )
}

/// Origin совпадает с собственным адресом запроса; отсутствие Origin не запрещено.
fn origin_matches(headers: &HeaderMap) -> bool {
    let Some(origin) = headers.get(header::ORIGIN) else {
        return true;
    };
    let Ok(origin) = origin.to_str() else {
        return false;
    };
    let Some(host) = headers
        .get(header::HOST)
        .and_then(|value| value.to_str().ok())
    else {
        return false;
    };
    let scheme = match is_https(headers) {
        true => "https",
        false => "http",
    };
    origin.eq_ignore_ascii_case(&format!("{scheme}://{host}"))
}

#[cfg(test)]
#[path = "origin_tests.rs"]
mod origin_tests;
