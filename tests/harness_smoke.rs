//! Self-check for the shared harness: the lazy app answers and guards routes.

mod common;

use axum::http::StatusCode;

use common::*;

#[tokio::test]
async fn harness_lazy_app_is_guarded() {
    let app = lazy_app();
    let reply = get(&app, "/api/v1/debitur").await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert_eq!(reply.error_code(), Some("UNAUTHORIZED"));
}

#[tokio::test]
async fn harness_json_request_round_trips() {
    let app = lazy_app();
    let reply = post_json(&app, "/api/v1/auth/login", serde_json::json!({})).await;
    assert!(reply.status.is_client_error());
    assert!(reply.json().is_object() || reply.json().is_null());
}
