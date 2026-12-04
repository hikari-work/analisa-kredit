//! Report catalog + PDF rendering (SPEC 11, API §3.13 LAP-1..LAP-3).
//!
//! Shortcut: SPEC asks for a Typst template per report; until those exist this
//! module renders one pragmatic summary sheet with the built-in `pdf::Doc`.
//! Replace `build_doc` with the Typst pipeline when `templates/laporan/*.typ` land.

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
    CreditInfo, DebtorInfo, RenderBody, build_doc, full_address, opt_rp, pdf_response,
};
use self::render::{pdf_alias, render};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/laporan/catalog", get(catalog))
        .route("/api/v1/laporan/render", post(render))
        .route("/api/v1/laporan/{kode}/pdf", get(pdf_alias))
}
