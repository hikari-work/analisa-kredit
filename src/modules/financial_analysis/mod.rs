//! Analisa keuangan + repayment capacity (SPEC 06, API §3.8 AKU-1..AKU-13).
//!
//! Header key (cif, jenis_repayment, periode_laporan) is unique among active rows.
//! DB stores enum labels; the API echoes both the numeric legacy code and the label.

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::PgPool;

use crate::error::{ApiError, ApiResult};
use crate::modules::auth::AuthUser;
use crate::shared::audit;
use crate::shared::pagination::{List, PageParams};
use crate::state::AppState;

pub mod mapping;
use self::mapping::*;
pub mod validation;
use self::validation::*;
pub mod shapes;
use self::shapes::*;
pub mod computation;
use self::computation::*;
mod shared_queries;
use self::shared_queries::*;
mod list;
use self::list::*;
mod by_debtor;
use self::by_debtor::*;
mod detail;
use self::detail::*;
mod create;
use self::create::*;
mod patch;
use self::patch::*;
mod delete;
use self::delete::*;
mod status;
use self::status::*;
mod balance_sheet;
use self::balance_sheet::*;
mod income_statement_header;
use self::income_statement_header::*;
pub mod income_statement_item;
use self::income_statement_item::*;
mod capacity;
use self::capacity::*;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/analisa-keuangan", get(list).post(create))
        .route(
            "/api/v1/analisa-keuangan/by-debitur/{id_debitur}",
            get(by_debtor),
        )
        .route(
            "/api/v1/analisa-keuangan/{id}",
            get(detail).patch(patch_header).delete(delete_header),
        )
        .route("/api/v1/analisa-keuangan/{id}/status", put(set_status))
        .route(
            "/api/v1/analisa-keuangan/{id}/neraca",
            put(put_balance_sheet),
        )
        .route(
            "/api/v1/analisa-keuangan/{id}/laba-rugi",
            put(put_income_statement),
        )
        .route(
            "/api/v1/analisa-keuangan/{id}/laba-rugi/item",
            post(create_item),
        )
        .route(
            "/api/v1/analisa-keuangan/{id}/laba-rugi/item/{item_id}",
            axum::routing::patch(patch_item).delete(delete_item),
        )
        .route(
            "/api/v1/analisa-keuangan/{id}/repayment-capacity",
            get(capacity),
        )
}
