//! SLIK (external loan facilities), SPEC 08 / API §3.10 SLK-1..SLK-6.
//!
//! Every row belongs to one permohonan (`id_kredit`, nullable) and copies the
//! debitur `cif` from it. Rows with `id_kredit IS NULL` are still returned for a
//! debitur lookup.

use std::collections::HashSet;

use axum::extract::{Multipart, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::error::{ApiError, ApiResult};
use crate::modules::auth::AuthUser;
use crate::shared::audit;
use crate::shared::pagination::{List, PageParams};
use crate::state::AppState;

pub mod enums;
use self::enums::*;
pub mod input;
use self::input::*;
pub mod csv;
use self::csv::*;
pub mod queries;
use self::queries::*;
pub mod list;
use self::list::*;
pub mod summary;
use self::summary::*;
mod create;
use self::create::*;
mod update;
use self::update::*;
mod delete;
use self::delete::*;
mod import;
use self::import::*;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/slik", get(list).post(create))
        .route("/api/v1/slik/ringkasan", get(summary))
        .route("/api/v1/slik/import", post(import_csv))
        .route(
            "/api/v1/slik/{id}",
            axum::routing::put(update).delete(delete),
        )
}
