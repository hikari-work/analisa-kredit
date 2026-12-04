//! Agunan (SPEC 04, API §3.6 AGN-1..AGN-13): create, detail, relasi, and the form schema.

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::modules::auth::AuthUser;
use crate::shared::pagination::PageParams;
use crate::state::AppState;

mod decimal;
mod shape;
use self::decimal::*;
mod kind;
use self::kind::*;
mod form;
use self::form::*;
mod persistence;
mod validation;
use self::persistence::*;
mod list;
use self::list::*;
mod create;
use self::create::*;
mod get;
use self::get::*;
mod update;
use self::update::*;
mod delete;
use self::delete::*;
mod relation_create;
use self::relation_create::*;
mod relation_update;
use self::relation_update::*;
mod relation_delete;
use self::relation_delete::*;

pub use self::create::{body_str, object_field};
pub use self::decimal::{dec_value, detail_dec, f64v, field_err};
pub use self::form::{Field, OptionItem, Section, sections_for};
pub use self::get::{PhotoOut, RelationOut};
pub use self::kind::KindOut;
pub use self::list::{CollateralRow, ListOut, ListRow, Totals, format_summary};
pub use self::persistence::{detail_payload, or_default, parse_relation, relation_payload};
pub use self::shape::{LTV_MAX, child_table, shape_of};
pub use self::validation::{
    DATE_FIELDS, RelationInput, non_empty, parent_values, require_detail, validate_detail,
    validate_relation,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/agunan/jenis", get(list_kind))
        .route("/api/v1/agunan/form-schema/{kode_jenis}", get(form_schema))
        .route("/api/v1/agunan", post(create_collateral))
        .route(
            "/api/v1/agunan/{id_agunan}",
            get(get_collateral)
                .put(update_collateral)
                .delete(delete_collateral),
        )
        .route(
            "/api/v1/permohonan/{id_kredit}/agunan",
            get(list_collateral),
        )
        .route(
            "/api/v1/permohonan/{id_kredit}/agunan/ringkasan",
            get(collateral_summary),
        )
        .route(
            "/api/v1/permohonan/{id_kredit}/agunan/{id_agunan}",
            post(create_relation)
                .patch(patch_relation)
                .delete(delete_relation),
        )
}
