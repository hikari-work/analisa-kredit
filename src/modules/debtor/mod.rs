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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cif_and_age() {
        assert!(valid_cif("3303160707740009"));
        assert!(!valid_cif("330316070774000"));
        assert!(!valid_cif("330316070774000a"));

        let dob = NaiveDate::from_ymd_opt(1974, 7, 7).unwrap();
        let today = NaiveDate::from_ymd_opt(2026, 12, 2).unwrap();
        assert_eq!(compute_age(dob, today), 52);
        assert_eq!(compute_age(today, dob), 0);
    }
}
