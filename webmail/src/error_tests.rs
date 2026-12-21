use super::*;
use axum::body::to_bytes;
#[tokio::test]
async fn errors_follow_the_contract() {
    let cases = [
        (
            ApiError::BadRequest("bad".to_owned()),
            StatusCode::BAD_REQUEST,
            "bad_request",
        ),
        (
            ApiError::Unauthorized,
            StatusCode::UNAUTHORIZED,
            "unauthorized",
        ),
        (ApiError::Forbidden, StatusCode::FORBIDDEN, "forbidden"),
        (ApiError::NotFound, StatusCode::NOT_FOUND, "not_found"),
        (
            ApiError::PayloadTooLarge,
            StatusCode::PAYLOAD_TOO_LARGE,
            "payload_too_large",
        ),
        (
            ApiError::BadGateway("upstream".to_owned()),
            StatusCode::BAD_GATEWAY,
            "bad_gateway",
        ),
        (
            ApiError::GatewayTimeout,
            StatusCode::GATEWAY_TIMEOUT,
            "gateway_timeout",
        ),
    ];
    for (error, status, code) in cases {
        let (actual_status, actual_code, _) = error.parts();
        assert_eq!((actual_status, actual_code), (status, code));
    }
    let response = ApiError::NotFound.into_response();
    assert_eq!(response.status(), StatusCode::NOT_FOUND);
    let bytes = to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("body");
    let value: serde_json::Value = serde_json::from_slice(&bytes).expect("json");
    assert_eq!(
        value,
        serde_json::json!({"error": {"code": "not_found", "message": "not found"}})
    );
}
