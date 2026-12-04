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
use self::parse::*;
mod rules;
use self::rules::*;
mod model;
use self::model::*;
mod handlers;
use self::handlers::*;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/permohonan/{id_kredit}/sandi-kredit",
            get(get_credit_code).put(put_credit_code),
        )
        .route("/api/v1/ref/sandi-kredit", get(credit_code_refs))
        .route("/api/v1/ref/lokasi-proyek", get(project_locations))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn valid() -> CreditCodeInput {
        CreditCodeInput {
            kategori_debitur: "80".into(),
            jenis_kredit: "05".into(),
            sifat_kredit: "9".into(),
            jenis_penggunaan: "10".into(),
            orientasi_penggunaan: "9".into(),
            sektor_ekonomi: "01469".into(),
            lokasi_proyek: "33.03".into(),
            nilai_proyek: Some(Decimal::from(550_000_000i64)),
            jenis_suku_bunga: "1".into(),
            jenis_laporan_agunan: "19".into(),
            skim_akad_kredit: "00".into(),
            kredit_program: "001".into(),
            golongan_penjamin: "000".into(),
            bmpk: "00".into(),
            golongan_nasabah: "875".into(),
            cara_restruk: None,
            frekuensi_restruk: None,
            awal_restruk: None,
            akhir_restruk: None,
        }
    }

    fn fields(v: &CreditCodeInput) -> Vec<&'static str> {
        validate(v).into_iter().map(|(f, _)| f).collect()
    }

    #[test]
    fn accepts_valid_input() {
        assert!(validate(&valid()).is_empty());
    }

    #[test]
    fn productive_needs_positive_value() {
        let mut v = valid();
        v.nilai_proyek = Some(Decimal::ZERO);
        assert!(fields(&v).contains(&"nilai_proyek"));
    }

    #[test]
    fn consumptive_needs_category_99_and_orientation_9() {
        let mut v = valid();
        v.jenis_penggunaan = "35".into();
        v.nilai_proyek = Some(Decimal::ZERO);
        v.kategori_debitur = "80".into();
        v.orientasi_penggunaan = "1".into();
        let f = fields(&v);
        assert!(f.contains(&"kategori_debitur"));
        assert!(f.contains(&"orientasi_penggunaan"));
    }

    #[test]
    fn consumptive_rejects_positive_value() {
        let mut v = valid();
        v.jenis_penggunaan = "39".into();
        v.kategori_debitur = "99".into();
        v.orientasi_penggunaan = "9".into();
        assert!(fields(&v).contains(&"nilai_proyek"));
    }

    #[test]
    fn restructuring_is_all_or_none() {
        let mut v = valid();
        v.cara_restruk = Some("01".into());
        let f = fields(&v);
        assert!(f.contains(&"frekuensi_restruk"));
        assert!(f.contains(&"awal_restruk"));
        assert!(f.contains(&"akhir_restruk"));

        let mut v = valid();
        v.frekuensi_restruk = Some(1);
        assert!(fields(&v).contains(&"cara_restruk"));
    }

    #[test]
    fn restructuring_rejects_reversed_dates() {
        let mut v = valid();
        v.cara_restruk = Some("01".into());
        v.frekuensi_restruk = Some(1);
        v.awal_restruk = Some(NaiveDate::from_ymd_opt(2026, 2, 1).unwrap());
        v.akhir_restruk = Some(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
        assert!(fields(&v).contains(&"akhir_restruk"));
    }

    #[test]
    fn missing_required_field_is_reported() {
        let mut v = valid();
        v.bmpk = String::new();
        v.nilai_proyek = None;
        let f = fields(&v);
        assert!(f.contains(&"bmpk"));
        assert!(f.contains(&"nilai_proyek"));
    }
}
