use std::collections::HashMap;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, header};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::Utc;
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgPool;
use sqlx::types::Json as SqlJson;

use crate::error::{ApiError, ApiResult};
use crate::modules::auth::AuthUser;
use crate::shared::audit;
use crate::shared::pdf::Doc;
use crate::state::AppState;

mod catalog;
pub use self::catalog::{
    Catalog, CatalogItem, CatalogKind, PageBreak, kind_meta, normalize_kind, required_credit,
    required_nik, resolve_page_breaks, sanitize_filename, selected_from_query, value_code,
    value_kind,
};
use self::catalog::{ReportDbRow, catalog};
mod render;
pub use self::render::{
    CreditInfo, DebtorInfo, RenderBody, build_fallback_sheet, full_address, opt_rp, pdf_response,
};
use self::render::{pdf_alias, render};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/laporan/catalog", get(catalog))
        .route("/api/v1/laporan/render", post(render))
        .route("/api/v1/laporan/{kode}/pdf", get(pdf_alias))
}
