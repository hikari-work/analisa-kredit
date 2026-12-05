//! Debitur profile and pasangan (SPEC 01, API §3.2 DEB-1..DEB-14).

use std::str::FromStr;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use serde::{Deserialize, Serialize, Serializer};
use serde_json::{Map, Value, json};

use crate::error::{ApiError, ApiResult};
use crate::modules::auth::AuthUser;
use crate::shared::audit;
use crate::shared::pagination::{LimitParams, List, Page, PageParams};
use crate::state::AppState;

mod profile;
use self::profile::*;
mod validation;
use self::validation::*;
mod list;
use self::list::*;
mod crud;
use self::crud::*;
mod spouse;
use self::spouse::*;
mod credit;
use self::credit::*;
mod cif;
pub use self::cif::{
    CIF_RESERVATION_TTL_MINUTES, CifReservation, allocate_cif_tx, consume_cif_tx, release_cif_tx,
    reserve_cif_tx,
};
use self::cif::{release_cif, reserve_cif};

// Pure helpers and DTO types exercised by the integration tests in
// `tests/debtor_test.rs`.
pub use self::credit::CreditQuery;
pub use self::list::DetailRow;
pub use self::profile::{dec_opt, num_opt, num_str};
pub use self::spouse::{SpouseData, parse_spouse, spouse_response};
pub use self::validation::{
    bad, compute_age, date, nonneg_small, nullable_dec, nullable_nonneg_small, nullable_text,
    req_text, req_text_max, require_keys, small, text, valid_3digit, valid_5digit, valid_cif,
    valid_email, valid_nik,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/debitur", get(list_debtors).post(create_debtor))
        .route("/api/v1/debitur/{cif}", get(get_debtor).put(update_debtor))
        .route(
            "/api/v1/debitur/{cif}/pasangan",
            get(list_spouses).post(create_spouse),
        )
        .route(
            "/api/v1/debitur/{cif}/pasangan/{pasangan_cif}",
            axum::routing::put(update_spouse).delete(delete_spouse),
        )
        .route("/api/v1/debitur/{id_debitur}/kredit", get(debtor_credits))
        .route("/api/v1/cif-reservations", axum::routing::post(reserve_cif))
        .route(
            "/api/v1/cif-reservations/{cif}",
            axum::routing::delete(release_cif),
        )
}
