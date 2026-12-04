//! Shared harness for the integration tests under `tests/`.
//!
//! Unit tests use [`lazy_app`] / [`send`] so they never touch Postgres or S3.
//! Database-backed end-to-end tests use [`db_state`], which returns `None` when
//! the dev stack is not running so `cargo test` still passes on a bare checkout.
//!
//! This module is frozen: test files may use it, but must not edit it.

#![allow(dead_code)]

use std::sync::Arc;
use std::time::Duration;

use axum::Router;
use axum::body::Body;
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use http_body_util::BodyExt;
use serde_json::Value;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tower::ServiceExt;

use analisa_kredit::config::Config;
use analisa_kredit::create_app;
use analisa_kredit::shared::storage::Storage;
use analisa_kredit::state::AppState;

/// Fixed secret used by the pure (no-database) tests.
pub const TEST_JWT_SECRET: &[u8] = b"0123456789abcdef0123456789abcdef";

/// `Config` that points at an unreachable database and S3 endpoint.
pub fn test_config() -> Config {
    Config {
        database_url: "postgres://test:test@127.0.0.1:1/test".into(),
        jwt_secret: TEST_JWT_SECRET.to_vec(),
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
    }
}

/// `Config` from `.env` when present, otherwise the fixed test config.
pub fn env_config() -> Config {
    dotenvy::dotenv().ok();
    Config::from_env().unwrap_or_else(|_| test_config())
}

/// Application state with a lazy pool: building the router performs no I/O.
pub fn lazy_state() -> AppState {
    let cfg = test_config();
    let pool = PgPoolOptions::new()
        .connect_lazy(&cfg.database_url)
        .expect("lazy pool");
    let storage = Arc::new(Storage::new(&cfg));
    AppState::new(pool, cfg, storage)
}

/// Router over [`lazy_state`], for auth/validation/routing tests.
pub fn lazy_app() -> Router {
    create_app(lazy_state())
}

/// Connect to `DATABASE_URL` (from `.env` or the environment) and run the
/// migrations. Returns `None` when no database is reachable, so a test can
/// skip instead of failing on a machine without `docker compose up`.
pub async fn db_pool() -> Option<PgPool> {
    dotenvy::dotenv().ok();
    let url = std::env::var("DATABASE_URL").ok()?;
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(3))
        .connect(&url)
        .await
        .ok()?;
    sqlx::migrate!("./migrations").run(&pool).await.ok()?;
    Some(pool)
}

/// Application state backed by the real dev database (no S3 bucket is created).
pub async fn db_state() -> Option<AppState> {
    let pool = db_pool().await?;
    let cfg = env_config();
    let storage = Arc::new(Storage::new(&cfg));
    Some(AppState::new(pool, cfg, storage))
}

/// An HTTP reply captured for assertions.
pub struct Reply {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Value,
}

impl Reply {
    pub fn json(&self) -> &Value {
        &self.body
    }

    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers.get(name).and_then(|v| v.to_str().ok())
    }

    pub fn error_code(&self) -> Option<&str> {
        self.body
            .get("error")
            .and_then(|e| e.get("code"))
            .and_then(Value::as_str)
    }
}

/// Send a request through the router and decode the JSON body (or `Null`).
pub async fn send(app: &Router, request: Request<Body>) -> Reply {
    let res = app.clone().oneshot(request).await.expect("router response");
    let status = res.status();
    let headers = res.headers().clone();
    let bytes = res
        .into_body()
        .collect()
        .await
        .expect("body collected")
        .to_bytes();
    let body = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    Reply {
        status,
        headers,
        body,
    }
}

/// Build a JSON request. `token` adds `Authorization: Bearer`, `csrf` adds
/// `x-csrf-token`.
pub fn json_request(
    method: Method,
    uri: &str,
    body: Option<Value>,
    token: Option<&str>,
    csrf: Option<&str>,
) -> Request<Body> {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(value) = body {
        builder = builder.header(header::CONTENT_TYPE, "application/json");
        let bytes = serde_json::to_vec(&value).expect("serialize request body");
        if let Some(t) = token {
            builder = builder.header(header::AUTHORIZATION, format!("Bearer {t}"));
        }
        if let Some(c) = csrf {
            builder = builder.header("x-csrf-token", c);
        }
        return builder.body(Body::from(bytes)).expect("request");
    }
    if let Some(t) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    if let Some(c) = csrf {
        builder = builder.header("x-csrf-token", c);
    }
    builder.body(Body::empty()).expect("request")
}

/// Convenience `GET` without credentials.
pub async fn get(app: &Router, uri: &str) -> Reply {
    send(app, json_request(Method::GET, uri, None, None, None)).await
}

/// Convenience JSON `POST` without credentials.
pub async fn post_json(app: &Router, uri: &str, body: Value) -> Reply {
    send(app, json_request(Method::POST, uri, Some(body), None, None)).await
}

/// A short unique suffix for rows created by a database-backed test.
pub fn unique_suffix() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("{}-{n}", std::process::id())
}
