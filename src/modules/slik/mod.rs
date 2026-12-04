//! SLIK (external loan facilities), SPEC 08 / API §3.10 SLK-1..SLK-6.
//!
//! Every row belongs to one permohonan (`id_kredit`, nullable) and copies the
//! debitur `cif` from it. Rows with `id_kredit IS NULL` are still returned for a
//! debitur lookup.

use std::collections::HashSet;

use axum::extract::{Multipart, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value, json};

use crate::error::{ApiError, ApiResult};
use crate::modules::auth::AuthUser;
use crate::shared::audit;
use crate::shared::pagination::{List, PageParams};
use crate::state::AppState;

mod enums;
use self::enums::*;
mod input;
use self::input::*;
mod csv;
use self::csv::*;
mod queries;
use self::queries::*;
mod list;
use self::list::*;
mod summary;
use self::summary::*;
mod create;
use self::create::*;
mod update;
use self::update::*;
mod delete;
use self::delete::*;
mod import;
use self::import::*;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/slik", get(list).post(create))
        .route("/api/v1/slik/ringkasan", get(summary))
        .route("/api/v1/slik/import", post(import_csv))
        .route(
            "/api/v1/slik/{id}",
            axum::routing::put(update).delete(delete),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> SlikInput {
        SlikInput {
            status_milik: "DEBITUR",
            nama_pemilik: "Asif".into(),
            kode_ljk: "002".into(),
            nomor_pinjaman: None,
            sistem_angsuran: None,
            jangka_waktu: None,
            kualitas: "LANCAR",
            jenis_penggunaan: None,
            plafon: Decimal::ZERO,
            bakidebet: Decimal::ZERO,
            tunggakan_bunga: Decimal::ZERO,
            tunggakan_pokok: Decimal::ZERO,
            total_angsuran: Decimal::ZERO,
            status_permohonan: "TETAP_JALAN",
            digabung: false,
            keterangan: None,
        }
    }

    #[test]
    fn normalizes_legacy_codes_and_case() {
        assert_eq!(norm_enum("1", OWNERSHIP_STATUS), Some("DEBITUR"));
        assert_eq!(
            norm_enum("pemilik_pengurus", OWNERSHIP_STATUS),
            Some("PEMILIK_PENGURUS")
        );
        assert_eq!(norm_enum("5", QUALITY), Some("MACET"));
        assert_eq!(norm_enum("33", QUALITY), None);
        assert_eq!(norm_enum("20", USAGE_KIND), Some("INVESTASI"));
        assert_eq!(norm_enum("anuitas", INSTALLMENT_SYSTEM), Some("ANUITAS"));
        assert_eq!(norm_enum("4", APPLICATION_STATUS), Some("TAKE_OVER"));
    }

    #[test]
    fn bool_values() {
        assert_eq!(bool_str("y"), Some(true));
        assert_eq!(bool_str("N"), Some(false));
        assert_eq!(bool_str(""), Some(false));
        assert_eq!(bool_str("mungkin"), None);
    }

    #[test]
    fn npl_needs_description() {
        let mut i = sample();
        i.kualitas = "MACET";
        assert!(validate(&i, true).is_err());
        i.keterangan = Some("  ".into());
        assert!(validate(&i, true).is_err());
        i.keterangan = Some("restrukturisasi".into());
        assert!(validate(&i, true).is_ok());
    }

    #[test]
    fn merged_needs_credit() {
        let mut i = sample();
        i.digabung = true;
        assert!(validate(&i, false).is_err());
        assert!(validate(&i, true).is_ok());
    }

    #[test]
    fn negative_amount_rejected() {
        let mut i = sample();
        i.plafon = Decimal::NEGATIVE_ONE;
        assert!(validate(&i, true).is_err());
    }

    #[test]
    fn csv_split_handles_quotes() {
        let f = csv_split(r#"a,"b,c","d""e",f"#);
        assert_eq!(f, vec!["a", "b,c", "d\"e", "f"]);
        assert_eq!(csv_split("1,2,"), vec!["1", "2", ""]);
        assert_eq!(csv_split(r#""x,y",z"#), vec!["x,y", "z"]);
    }

    #[test]
    fn csv_row_maps_legacy_values() {
        let line = "1,Asif,002,123,flat,53,1,10,\"1,000,000\",0,0,0,100,1,y,ok";
        let f = csv_split(line);
        assert_eq!(f.len(), 16);
        let i = row_input(&f).unwrap();
        assert_eq!(i.status_milik, "DEBITUR");
        assert_eq!(i.kualitas, "LANCAR");
        assert_eq!(i.sistem_angsuran, Some("FLAT"));
        assert_eq!(i.jenis_penggunaan, Some("MODAL_KERJA"));
        assert_eq!(i.status_permohonan, "TETAP_JALAN");
        assert_eq!(i.plafon, "1000000".parse::<Decimal>().unwrap());
        assert!(i.digabung);
    }
}
