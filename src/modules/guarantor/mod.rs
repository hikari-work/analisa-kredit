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

// Pure helpers and item types exposed so the integration tests can exercise them
// without a database. No production behavior depends on these re-exports.
pub use self::list::{ListQuery, SearchItem, SearchRow};
pub use self::pendamping::{PendampingItem, PendampingRow};
pub use self::penjamin::{PenjaminItem, PenjaminRow};
pub use self::validation::{
    PendampingData, PenjaminData, READ_ROLES, WRITE_ROLES, bad, parse_pendamping, parse_penjamin,
    req_text, take, text, valid_cif,
};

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
