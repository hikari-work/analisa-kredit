//! 09 §4: sandi kredit (klasifikasi OJK), 1-1 dengan `permohonan_kredit`.

use std::str::FromStr;

use axum::extract::{Path, Query, State};
use axum::http::HeaderMap;
use axum::routing::get;
use axum::{Json, Router};
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::modules::auth::AuthUser;
use crate::shared::audit;
use crate::state::AppState;

mod parse;
mod rules;
use self::rules::*;
mod model;
use self::model::*;
mod handlers;
use self::handlers::*;

pub use self::handlers::{CreditCodeRefs, ProjectLocationQuery};
pub use self::model::{CreditCodeResponse, CreditCodeRow};
pub use self::parse::{
    CreditCodeInput, RefRow, WRITE_ROLES, opt_date, opt_decimal, opt_i16, opt_text, parse_body,
    text,
};
pub use self::rules::validate;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/permohonan/{id_kredit}/sandi-kredit",
            get(get_credit_code).put(put_credit_code),
        )
        .route("/api/v1/ref/sandi-kredit", get(credit_code_refs))
        .route("/api/v1/ref/lokasi-proyek", get(project_locations))
}
