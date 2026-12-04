//! Simulasi angsuran (SPEC/API.md §3.12, SIM-1..SIM-4).
//!
//! Pure calculator; only `POST /simulasi/simpan` writes the `simulasi` table.
//! The PDF route writes an audit row and streams the document.

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::modules::auth::AuthUser;
use crate::shared::audit;
use crate::shared::money;
use crate::shared::pdf::Doc;
use crate::state::AppState;

pub mod calculator;
mod handlers;
pub mod parse;
pub mod serde_helpers;
pub mod shapes;

use self::calculator::*;
use self::handlers::*;
use self::parse::*;
use self::serde_helpers::*;
use self::shapes::*;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/simulasi", post(compute_only))
        .route("/api/v1/simulasi/pdf", get(pdf))
        .route("/api/v1/simulasi/simpan", post(save))
        .route("/api/v1/simulasi/{id}/hasil", get(result))
}
