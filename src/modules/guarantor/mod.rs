//! Pendamping and penjamin relations.
//!
//! Neither is its own entity. Pendamping is a CIF-to-CIF relation on the
//! applicant. Penjamin is scoped to one credit application, because the same
//! applicant can have a different penjamin set on each credit. Both point at a
//! debitur CIF that must already exist.

use std::str::FromStr;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{delete, get};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::error::{ApiError, ApiResult};
use crate::modules::auth::AuthUser;
use crate::shared::audit;
use crate::shared::pagination::{LimitParams, List, Page};
use crate::state::AppState;

mod validation;
use self::validation::*;
mod list;
use self::list::*;
mod pendamping;
use self::pendamping::*;
mod penjamin;
use self::penjamin::*;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/penjamin", get(list_guarantors))
        .route(
            "/api/v1/debitur/{cif}/pendamping",
            get(list_pendamping).post(create_pendamping),
        )
        .route(
            "/api/v1/debitur/{cif}/pendamping/{pendamping_cif}",
            delete(delete_pendamping),
        )
        .route(
            "/api/v1/permohonan/{id_kredit}/penjamin",
            get(list_penjamin).post(create_penjamin),
        )
        .route(
            "/api/v1/permohonan/{id_kredit}/penjamin/{cif_penjamin}",
            delete(delete_penjamin),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body() -> Map<String, Value> {
        json!({
            "cif_penjamin": "3303160707740001",
            "nilai_jaminan": 1000000
        })
        .as_object()
        .unwrap()
        .clone()
    }

    #[test]
    fn penjamin_parses_and_keeps_credit_scope() {
        let d = parse_penjamin("107520261203184712", body()).unwrap();
        assert_eq!(d.id_kredit, "107520261203184712");
        assert_eq!(d.cif_penjamin, "3303160707740001");
        assert_eq!(d.nilai_jaminan, Decimal::from(1_000_000));
        assert!(parse_penjamin("", body()).is_err());
    }

    #[test]
    fn pendamping_rejects_self_and_short_cif() {
        let mut m = Map::new();
        m.insert("pendamping_cif".into(), json!("3303160707740009"));
        assert!(parse_pendamping("3303160707740009", m).is_err());
        let mut m = Map::new();
        m.insert("pendamping_cif".into(), json!("123"));
        assert!(parse_pendamping("3303160707740009", m).is_err());
    }
}
