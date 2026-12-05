use axum::extract::{DefaultBodyLimit, State};
use axum::http::{HeaderValue, Method, header};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde_json::json;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::TraceLayer;

use crate::error::ApiError;
use crate::modules::{
    auth, collateral, committee, credit_application, credit_code, debtor, financial_analysis,
    five_c_analysis, guarantor, photo, reference, report, simulation, slik, user,
};
use crate::state::AppState;

async fn healthz(State(st): State<AppState>) -> Result<Json<serde_json::Value>, ApiError> {
    sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&st.pool)
        .await?;
    Ok(Json(json!({"status": "ok", "db": "ok"})))
}

async fn api_not_found() -> ApiError {
    ApiError::not_found("Endpoint tidak ditemukan.")
}

async fn spa_or_api_404(uri: axum::http::Uri) -> Response {
    if uri.path().starts_with("/api/") || uri.path() == "/healthz" {
        return api_not_found().await.into_response();
    }
    match tokio::fs::read("web/dist/index.html").await {
        Ok(bytes) => ([(header::CONTENT_TYPE, "text/html; charset=utf-8")], bytes).into_response(),
        Err(_) => api_not_found().await.into_response(),
    }
}

fn security_headers<S: Clone + Send + Sync + 'static>(router: Router<S>) -> Router<S> {
    const CSP: &str = "default-src 'self'; script-src 'self'; style-src 'self' 'unsafe-inline'; \
         img-src 'self' data:; font-src 'self'; connect-src 'self'; object-src 'none'; \
         frame-ancestors 'none'; base-uri 'self'; form-action 'self'";
    router
        .layer(SetResponseHeaderLayer::overriding(
            header::STRICT_TRANSPORT_SECURITY,
            HeaderValue::from_static("max-age=31536000; includeSubDomains"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_FRAME_OPTIONS,
            HeaderValue::from_static("DENY"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::REFERRER_POLICY,
            HeaderValue::from_static("no-referrer"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::HeaderName::from_static("permissions-policy"),
            HeaderValue::from_static("camera=(), microphone=(), geolocation=()"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(CSP),
        ))
        .layer(SetResponseHeaderLayer::if_not_present(
            header::CACHE_CONTROL,
            HeaderValue::from_static("no-store"),
        ))
}

pub fn build(st: AppState) -> Router {
    let origins: Vec<HeaderValue> = st
        .cfg
        .app_origins
        .iter()
        .filter_map(|o| o.parse().ok())
        .collect();
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_credentials(true)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            header::HeaderName::from_static("x-csrf-token"),
        ]);

    let api = Router::new()
        .route("/healthz", get(healthz))
        .merge(auth::router())
        .merge(reference::router())
        .merge(debtor::router())
        .merge(guarantor::router())
        .merge(credit_application::router())
        .merge(collateral::router())
        .merge(photo::router())
        .merge(financial_analysis::router())
        .merge(five_c_analysis::router())
        .merge(slik::router())
        .merge(credit_code::router())
        .merge(simulation::router())
        .merge(report::router())
        .merge(committee::router())
        .merge(user::router());

    let router = if std::path::Path::new("web/dist/index.html").exists() {
        api.fallback(spa_or_api_404)
    } else {
        api.fallback(api_not_found)
    };

    security_headers(router)
        .layer(TraceLayer::new_for_http())
        .layer(cors)
        .layer(DefaultBodyLimit::max(12 * 1024 * 1024))
        .layer(axum::middleware::from_fn_with_state(
            st.clone(),
            auth::password_guard,
        ))
        .with_state(st)
}
