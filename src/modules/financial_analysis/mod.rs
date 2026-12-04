//! Analisa keuangan + repayment capacity (SPEC 06, API §3.8 AKU-1..AKU-13).
//!
//! Header key (cif, jenis_repayment, periode_laporan) is unique among active rows.
//! DB stores enum labels; the API echoes both the numeric legacy code and the label.

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post, put};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::PgPool;

use crate::error::{ApiError, ApiResult};
use crate::modules::auth::AuthUser;
use crate::shared::audit;
use crate::shared::pagination::{List, PageParams};
use crate::state::AppState;

mod mapping;
use self::mapping::*;
mod validation;
use self::validation::*;
mod shapes;
use self::shapes::*;
mod computation;
use self::computation::*;
mod shared_queries;
use self::shared_queries::*;
mod list;
use self::list::*;
mod by_debtor;
use self::by_debtor::*;
mod detail;
use self::detail::*;
mod create;
use self::create::*;
mod patch;
use self::patch::*;
mod delete;
use self::delete::*;
mod status;
use self::status::*;
mod balance_sheet;
use self::balance_sheet::*;
mod income_statement_header;
use self::income_statement_header::*;
mod income_statement_item;
use self::income_statement_item::*;
mod capacity;
use self::capacity::*;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/analisa-keuangan", get(list).post(create))
        .route(
            "/api/v1/analisa-keuangan/by-debitur/{id_debitur}",
            get(by_debtor),
        )
        .route(
            "/api/v1/analisa-keuangan/{id}",
            get(detail).patch(patch_header).delete(delete_header),
        )
        .route("/api/v1/analisa-keuangan/{id}/status", put(set_status))
        .route(
            "/api/v1/analisa-keuangan/{id}/neraca",
            put(put_balance_sheet),
        )
        .route(
            "/api/v1/analisa-keuangan/{id}/laba-rugi",
            put(put_income_statement),
        )
        .route(
            "/api/v1/analisa-keuangan/{id}/laba-rugi/item",
            post(create_item),
        )
        .route(
            "/api/v1/analisa-keuangan/{id}/laba-rugi/item/{item_id}",
            axum::routing::patch(patch_item).delete(delete_item),
        )
        .route(
            "/api/v1/analisa-keuangan/{id}/repayment-capacity",
            get(capacity),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn d(s: &str) -> Decimal {
        s.parse().unwrap()
    }

    #[test]
    fn mapping_accepts_code_and_label() {
        assert_eq!(kind_label("1"), Some("USAHA_GT_100JT"));
        assert_eq!(kind_label("usaha_lte_100jt"), Some("USAHA_LTE_100JT"));
        assert_eq!(kind_code("POTONG_GAJI"), Some("2"));
        assert_eq!(kind_label("5"), None);
        assert_eq!(period_label("1"), Some("LAPORAN_KEUANGAN_TERBARU"));
        assert_eq!(
            period_label("LAPORAN_KEUANGAN_TERBARU"),
            Some("LAPORAN_KEUANGAN_TERBARU")
        );
        assert_eq!(period_code("LAPORAN_KEUANGAN_TERBARU"), Some("1"));
    }

    #[test]
    fn capacity_matches_evidence_060() {
        let c = compute_capacity(d("656273300"), d("36666667"), d("60998900"));
        assert_eq!(c.angsuran_tahunan, d("731986800"));
        assert_eq!(c.kapasitas_tahunan, d("692939967"));
        assert_eq!(c.rasio, Some(d("0.9467")));
        assert_eq!(c.status, "TIDAK_MEMADAI");

        let zero = compute_capacity(d("100"), Decimal::ZERO, Decimal::ZERO);
        assert_eq!(zero.status, "TIDAK_DIHITUNG");
        assert_eq!(zero.rasio, None);

        let exact = compute_capacity(d("1200"), Decimal::ZERO, d("100"));
        assert_eq!(exact.status, "MEMADAI");
    }
}
