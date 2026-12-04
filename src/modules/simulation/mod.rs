//! Simulasi angsuran (SPEC/API.md §3.12, SIM-1..SIM-4).
//!
//! Pure calculator; only `POST /simulasi/simpan` writes the `simulasi` table.
//! The PDF route writes an audit row and streams the document.

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use rust_decimal::prelude::ToPrimitive;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::modules::auth::AuthUser;
use crate::shared::audit;
use crate::shared::money;
use crate::shared::pdf::Doc;
use crate::state::AppState;

mod shapes;
use self::shapes::*;
mod parse;
use self::parse::*;
mod calculator;
use self::calculator::*;
mod handlers;
use self::handlers::*;
mod serde_helpers;
use self::serde_helpers::*;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/simulasi", post(compute_only))
        .route("/api/v1/simulasi/pdf", get(pdf))
        .route("/api/v1/simulasi/simpan", post(save))
        .route("/api/v1/simulasi/{id}/hasil", get(result))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(amount: i64, term: i32, rate: i64, system: &str) -> Input {
        Input {
            jumlah: Decimal::from(amount),
            jangka: term,
            suku: Decimal::from(rate),
            sistem: system.to_string(),
            tanggal: NaiveDate::from_ymd_opt(2026, 7, 11).unwrap(),
        }
    }

    #[test]
    fn flat_matches_page_19() {
        let j = compute_schedule(&input(550_000_000, 24, 9, "flat"));
        assert_eq!(j.hasil.len(), 24);
        assert_eq!(j.hasil[0].bunga, Decimal::from(4_125_000));
        assert_eq!(j.hasil[0].pokok, Decimal::from(22_916_700));
        assert_eq!(j.hasil[0].total, Decimal::from(27_041_700));
        assert_eq!(j.angsuran_per_bulan, Some(Decimal::from(27_041_700)));
        assert_eq!(j.hasil.last().unwrap().saldo, Decimal::ZERO);
    }

    #[test]
    fn annuity_matches_spec_example() {
        let j = compute_schedule(&input(10_000_000, 10, 10, "anuitas"));
        let a: Decimal = "1046403.81".parse().unwrap();
        assert_eq!(j.angsuran_per_bulan, Some(a));
        assert_eq!(j.hasil[0].pokok, "963070.48".parse().unwrap());
        assert_eq!(j.hasil[0].bunga, "83333.33".parse().unwrap());
        assert_eq!(j.hasil.last().unwrap().saldo, Decimal::ZERO);
    }

    #[test]
    fn every_system_has_n_rows_and_closes_at_zero() {
        for system in ["anuitas", "bt", "efektif", "flat", "rc"] {
            let j = compute_schedule(&input(10_000_000, 10, 10, system));
            assert_eq!(j.hasil.len(), 10, "{system}");
            assert_eq!(j.hasil.last().unwrap().saldo, Decimal::ZERO, "{system}");
            let total_principal: Decimal = j.hasil.iter().map(|r| r.pokok).sum();
            assert_eq!(total_principal, Decimal::from(10_000_000), "{system}");
        }
    }

    #[test]
    fn variable_systems_have_no_fixed_installment() {
        for system in ["bt", "efektif", "rc"] {
            assert_eq!(
                compute_schedule(&input(10_000_000, 10, 10, system)).angsuran_per_bulan,
                None,
                "{system}"
            );
        }
        assert!(
            compute_schedule(&input(10_000_000, 10, 10, "anuitas"))
                .angsuran_per_bulan
                .is_some()
        );
        assert!(
            compute_schedule(&input(10_000_000, 10, 10, "flat"))
                .angsuran_per_bulan
                .is_some()
        );
    }

    #[test]
    fn zero_rate_annuity_splits_principal() {
        let j = compute_schedule(&input(12_000_000, 12, 0, "anuitas"));
        assert_eq!(j.total_bunga, Decimal::ZERO);
        assert_eq!(j.hasil.last().unwrap().saldo, Decimal::ZERO);
    }

    #[test]
    fn dates_step_one_month() {
        let j = compute_schedule(&input(1_000_000, 2, 0, "efektif"));
        assert_eq!(
            j.hasil[0].tanggal,
            NaiveDate::from_ymd_opt(2026, 8, 11).unwrap()
        );
        assert_eq!(
            j.hasil[1].tanggal,
            NaiveDate::from_ymd_opt(2026, 9, 11).unwrap()
        );
    }
}
