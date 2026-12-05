//! Route-contract pin for the domain refactor.
//!
//! Every domain router must keep answering at its SPEC path. An unauthenticated
//! request is rejected by the `AuthUser` extractor before any DB work, so this
//! runs without Postgres or S3.

use std::sync::Arc;

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use http_body_util::BodyExt;
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;

use analisa_kredit::config::Config;
use analisa_kredit::create_app;
use analisa_kredit::shared::storage::Storage;
use analisa_kredit::state::AppState;

fn test_state() -> AppState {
    let cfg = Config {
        database_url: "postgres://test:test@127.0.0.1:1/test".into(),
        jwt_secret: b"0123456789abcdef0123456789abcdef".to_vec(),
        bind_addr: "127.0.0.1:0".into(),
        app_origins: vec!["http://localhost".into()],
        s3_endpoint: "http://127.0.0.1:1".into(),
        s3_region: "us-east-1".into(),
        s3_bucket: "test".into(),
        s3_access_key: "test".into(),
        s3_secret_key: "test".into(),
        bootstrap_admin_username: "admin".into(),
        bootstrap_admin_password: String::new(),
        bootstrap_admin_nama: "Admin".into(),
        bootstrap_admin_kode_kantor: "1075".into(),
    };
    let pool = PgPoolOptions::new()
        .connect_lazy(&cfg.database_url)
        .expect("lazy pool");
    let storage = Arc::new(Storage::new(&cfg));
    AppState::new(pool, cfg, storage)
}

async fn request_status(method: Method, path: &str) -> (StatusCode, serde_json::Value) {
    let req = Request::builder()
        .method(method)
        .uri(path)
        .body(Body::empty())
        .unwrap();
    let res = create_app(test_state()).oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = res.into_body().collect().await.unwrap().to_bytes();
    let body = serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null);
    (status, body)
}

#[tokio::test]
async fn every_domain_route_is_registered_and_guarded() {
    let paths = [
        ("agunan", "/api/v1/agunan/jenis"),
        ("analisa_5c", "/api/v1/analisa-5c/1234567890123456"),
        ("analisa_keuangan", "/api/v1/analisa-keuangan"),
        ("auth", "/api/v1/auth/me"),
        ("debitur", "/api/v1/debitur"),
        (
            "debitur_pendamping",
            "/api/v1/debitur/1234567890123456/pendamping",
        ),
        ("foto", "/api/v1/foto"),
        ("komite", "/api/v1/komite"),
        ("laporan", "/api/v1/laporan/catalog"),
        ("penjamin", "/api/v1/penjamin"),
        ("permohonan", "/api/v1/permohonan"),
        (
            "permohonan_penjamin",
            "/api/v1/permohonan/107520261203184712/penjamin",
        ),
        ("refs", "/api/v1/ref/kantor"),
        ("sandi", "/api/v1/ref/sandi-kredit"),
        ("simulasi", "/api/v1/simulasi/pdf"),
        ("slik", "/api/v1/slik"),
    ];
    for (domain, path) in paths {
        let (status, body) = request_status(Method::GET, path).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{domain}: {path}");
        assert_eq!(body["error"]["code"], "UNAUTHORIZED", "{domain}: {path}");
    }
}

#[tokio::test]
async fn pengguna_create_is_registered_and_guarded() {
    let (status, body) = request_status(Method::POST, "/api/v1/pengguna").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["code"], "UNAUTHORIZED");
}

#[tokio::test]
async fn cif_reservations_are_registered_and_guarded() {
    for (method, path) in [
        (Method::POST, "/api/v1/cif-reservations"),
        (Method::DELETE, "/api/v1/cif-reservations/1234567890123456"),
    ] {
        let (status, body) = request_status(method, path).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{path}");
        assert_eq!(body["error"]["code"], "UNAUTHORIZED", "{path}");
    }
}

#[tokio::test]
async fn unknown_api_path_keeps_json_404() {
    let (status, body) = request_status(Method::GET, "/api/v1/tidak-ada").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], "NOT_FOUND");
}
