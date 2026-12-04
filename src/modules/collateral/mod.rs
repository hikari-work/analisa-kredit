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

mod shape;
use self::shape::*;
mod decimal;
use self::decimal::*;
mod kind;
use self::kind::*;
mod form;
use self::form::*;
mod validation;
use self::validation::*;
mod persistence;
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

#[cfg(test)]
mod tests {
    use super::*;

    fn d(v: i64) -> Decimal {
        Decimal::from(v)
    }

    fn rel(
        binding: &str,
        rank: Option<i16>,
        binding_value: Option<Decimal>,
        notary: Option<&str>,
        guarantor_id: Option<&str>,
    ) -> RelationInput {
        RelationInput {
            nilai_diagunkan: Some(d(100)),
            pengikatan: Some(binding.to_string()),
            peringkat: rank,
            nilai_pengikatan: binding_value,
            notaris: notary.map(str::to_string),
            id_penjamin: guarantor_id.map(str::to_string),
        }
    }

    #[test]
    fn shape_mapping_follows_group_and_code() {
        assert_eq!(shape_of("TABUNGAN", "201"), "TABUNGAN_DEPOSITO");
        assert_eq!(shape_of("DEPOSITO", "202"), "TABUNGAN_DEPOSITO");
        assert_eq!(shape_of("KENDARAAN", "501"), "KENDARAAN");
        assert_eq!(shape_of("TANAH_BANGUNAN", "602"), "TANAH_BANGUNAN");
        assert_eq!(shape_of("KIOS", "608"), "KIOS");
        assert_eq!(shape_of("SK", "802"), "SK");
        assert_eq!(shape_of("SK", "812"), "IJAZAH");
        assert_eq!(shape_of("SPH", "821"), "SK");
    }

    #[test]
    fn relation_rules_1_to_4() {
        assert!(validate_relation(&rel("01", None, Some(d(1)), Some("N"), Some("P"))).is_err());
        assert!(validate_relation(&rel("02", Some(1), None, None, Some("P"))).is_err());
        assert!(validate_relation(&rel("01", Some(1), None, Some("N"), Some("P"))).is_err());
        assert!(validate_relation(&rel("03", None, Some(d(1)), None, Some("P"))).is_err());
        assert!(validate_relation(&rel("02", None, None, None, None)).is_err());
        assert!(validate_relation(&rel("01", Some(1), Some(d(1)), Some("N"), Some("P"))).is_ok());
        assert!(validate_relation(&rel("02", None, None, None, Some("P"))).is_ok());
    }
}
