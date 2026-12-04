//! Permohonan kredit (SPEC 03, API §3.3 PRM-1..PRM-16).

use std::str::FromStr;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, Duration, FixedOffset, NaiveDate, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Map, Value, json};
use sqlx::{Postgres, Transaction};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::modules::auth::AuthUser;
use crate::shared::audit;
use crate::shared::money::{compute_installment, compute_provision, due_date};
use crate::shared::pagination::{List, PageParams};
use crate::state::AppState;

mod rules;
use self::rules::*;
mod parse;
use self::parse::*;
mod model;
use self::model::*;
mod list;
mod validation;
use self::list::*;
mod create;
use self::create::*;
mod detail;
use self::detail::*;
mod patch;
use self::patch::*;
mod delete;
use self::delete::*;
mod submit;
use self::submit::*;
mod status;
use self::status::*;
mod deviation;
use self::deviation::*;
mod calculation;
use self::calculation::*;

pub use self::calculation::{InstallmentResponse, query_int, query_money};
pub use self::deviation::{DeviationInput, parse_deviation};
pub use self::model::{CreditApplication, Deviation, Summary, blank, diff};
pub use self::parse::{
    bad, date_of, money, opt_date, opt_money, opt_small, opt_text, optional, req_text, small, take,
};
pub use self::rules::{
    PERCENT_MAX, STATUSES, ensure_scope, is_legal_transition, money_ok, new_id, valid_status,
};
pub use self::validation::{apply_body, recompute, validate};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/permohonan", get(list).post(create))
        .route(
            "/api/v1/permohonan/kalkulasi/provisi",
            get(calculate_provision),
        )
        .route(
            "/api/v1/permohonan/kalkulasi/angsuran",
            get(calculate_installment),
        )
        .route(
            "/api/v1/permohonan/kalkulasi/jatuh-tempo",
            get(calculate_due_date),
        )
        .route(
            "/api/v1/permohonan/{id}",
            get(detail).patch(patch).delete(delete_application),
        )
        .route("/api/v1/permohonan/{id}/ajukan", post(submit))
        .route("/api/v1/permohonan/{id}/status", post(update_status))
        .route(
            "/api/v1/permohonan/{id}/deviasi",
            get(list_deviations).post(create_deviation),
        )
        .route(
            "/api/v1/deviasi/{id}",
            axum::routing::patch(update_deviation).delete(delete_deviation),
        )
}
