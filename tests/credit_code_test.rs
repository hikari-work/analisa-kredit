//! Integration tests for the sandi kredit (`credit_code`) module.
//!
//! The module's parsing, rule validation, and response mapping are pure, so these
//! tests never open a database connection, reach S3, or sleep. Requests through
//! the router stop at the `AuthUser` extractor or the role check, before any SQL.

// `common` is frozen and carries an `unused_assignments` lint; scope the allow
// here rather than editing the shared harness.
#[allow(unused_assignments)]
mod common;

use std::str::FromStr;

use axum::extract::Query;
use axum::http::{Method, StatusCode};
use axum::response::IntoResponse;
use chrono::{DateTime, NaiveDate, TimeZone, Utc};
use http_body_util::BodyExt;
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use rust_decimal::Decimal;
use serde_json::{Map, Value, json};
use uuid::Uuid;

use analisa_kredit::error::ApiError;
use analisa_kredit::modules::auth::{AUD, Claims, ISS};
use analisa_kredit::modules::credit_code::{
    CreditCodeInput, CreditCodeRefs, CreditCodeResponse, CreditCodeRow, ProjectLocationQuery,
    RefRow, opt_date, opt_decimal, opt_i16, opt_text, parse_body, text, validate,
};

const CREDIT_ID: &str = "107520260715165802";

const REQUIRED_TEXT_FIELDS: [&str; 14] = [
    "kategori_debitur",
    "jenis_kredit",
    "sifat_kredit",
    "jenis_penggunaan",
    "orientasi_penggunaan",
    "sektor_ekonomi",
    "lokasi_proyek",
    "jenis_suku_bunga",
    "jenis_laporan_agunan",
    "skim_akad_kredit",
    "kredit_program",
    "golongan_penjamin",
    "bmpk",
    "golongan_nasabah",
];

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
    validate(v).into_iter().map(|(field, _)| field).collect()
}

fn messages(v: &CreditCodeInput, field: &str) -> Vec<String> {
    validate(v)
        .into_iter()
        .filter(|(name, _)| *name == field)
        .map(|(_, message)| message)
        .collect()
}

fn has_error(v: &CreditCodeInput, field: &str, message: &str) -> bool {
    validate(v)
        .iter()
        .any(|(name, text)| *name == field && text == message)
}

fn blank_field(v: &mut CreditCodeInput, field: &str) {
    match field {
        "kategori_debitur" => v.kategori_debitur.clear(),
        "jenis_kredit" => v.jenis_kredit.clear(),
        "sifat_kredit" => v.sifat_kredit.clear(),
        "jenis_penggunaan" => v.jenis_penggunaan.clear(),
        "orientasi_penggunaan" => v.orientasi_penggunaan.clear(),
        "sektor_ekonomi" => v.sektor_ekonomi.clear(),
        "lokasi_proyek" => v.lokasi_proyek.clear(),
        "jenis_suku_bunga" => v.jenis_suku_bunga.clear(),
        "jenis_laporan_agunan" => v.jenis_laporan_agunan.clear(),
        "skim_akad_kredit" => v.skim_akad_kredit.clear(),
        "kredit_program" => v.kredit_program.clear(),
        "golongan_penjamin" => v.golongan_penjamin.clear(),
        "bmpk" => v.bmpk.clear(),
        "golongan_nasabah" => v.golongan_nasabah.clear(),
        other => panic!("unknown required field {other}"),
    }
}

fn json_object(entries: &[(&str, Value)]) -> Map<String, Value> {
    entries
        .iter()
        .map(|(key, value)| ((*key).to_string(), value.clone()))
        .collect()
}

fn full_body() -> Map<String, Value> {
    json_object(&[
        ("kategori_debitur", json!(" 80 ")),
        ("jenis_kredit", json!("05")),
        ("sifat_kredit", json!("9")),
        ("jenis_penggunaan", json!("10")),
        ("orientasi_penggunaan", json!("9")),
        ("sektor_ekonomi", json!("01469")),
        ("lokasi_proyek", json!("33.03")),
        ("nilai_proyek", json!(550_000_000)),
        ("jenis_suku_bunga", json!("1")),
        ("jenis_laporan_agunan", json!("19")),
        ("skim_akad_kredit", json!("00")),
        ("kredit_program", json!("001")),
        ("golongan_penjamin", json!("000")),
        ("bmpk", json!("00")),
        ("golongan_nasabah", json!("875")),
        ("cara_restruk", json!("01")),
        ("frekuensi_restruk", json!("2")),
        ("awal_restruk", json!("2026-01-01")),
        ("akhir_restruk", json!("2026-02-01")),
    ])
}

// --- parse: text -----------------------------------------------------------

#[test]
fn text_trims_strings_and_stringifies_numbers() {
    let mut m = json_object(&[("field", json!("  hello  "))]);
    assert_eq!(text(&mut m, "field"), "hello");
    assert!(!m.contains_key("field"), "text consumes the key");

    let mut m = json_object(&[("field", json!(42))]);
    assert_eq!(text(&mut m, "field"), "42");
}

#[test]
fn text_returns_empty_for_missing_or_non_scalar_values() {
    for value in [Value::Null, json!(true), json!([1, 2]), json!({"a": 1})] {
        let mut m = json_object(&[("field", value.clone())]);
        assert_eq!(text(&mut m, "field"), "", "value {value}");
    }
    let mut m = Map::new();
    assert_eq!(text(&mut m, "field"), "");
}

#[test]
fn opt_text_is_none_for_missing_or_blank_values() {
    let mut m = Map::new();
    assert_eq!(opt_text(&mut m, "field"), None);

    let mut m = json_object(&[("field", json!("   "))]);
    assert_eq!(opt_text(&mut m, "field"), None);

    let mut m = json_object(&[("field", json!(" x "))]);
    assert_eq!(opt_text(&mut m, "field").as_deref(), Some("x"));
}

// --- parse: opt_i16 --------------------------------------------------------

#[test]
fn opt_i16_accepts_numbers_and_numeric_strings() {
    let mut errs = Vec::new();

    let mut m = json_object(&[("f", json!(3))]);
    assert_eq!(opt_i16(&mut m, "f", &mut errs), Some(3));

    let mut m = json_object(&[("f", json!(" 7 "))]);
    assert_eq!(opt_i16(&mut m, "f", &mut errs), Some(7));

    let mut m = json_object(&[("f", json!(-2))]);
    assert_eq!(opt_i16(&mut m, "f", &mut errs), Some(-2));

    assert!(errs.is_empty(), "{errs:?}");
}

#[test]
fn opt_i16_is_none_for_missing_null_and_blank() {
    let mut errs = Vec::new();

    let mut m = Map::new();
    assert_eq!(opt_i16(&mut m, "f", &mut errs), None);

    let mut m = json_object(&[("f", Value::Null)]);
    assert_eq!(opt_i16(&mut m, "f", &mut errs), None);

    let mut m = json_object(&[("f", json!("  "))]);
    assert_eq!(opt_i16(&mut m, "f", &mut errs), None);

    assert!(errs.is_empty(), "{errs:?}");
}

#[test]
fn opt_i16_rejects_non_integer_values() {
    for value in [
        json!("abc"),
        json!(true),
        json!([1]),
        json!(1.5),
        json!(40000),
    ] {
        let mut errs = Vec::new();
        let mut m = json_object(&[("frekuensi_restruk", value.clone())]);
        assert_eq!(
            opt_i16(&mut m, "frekuensi_restruk", &mut errs),
            None,
            "value {value}"
        );
        assert_eq!(
            errs,
            vec![("frekuensi_restruk", "harus bilangan bulat".to_string())],
            "value {value}"
        );
    }
}

// --- parse: opt_date -------------------------------------------------------

#[test]
fn opt_date_parses_iso_dates_and_skips_missing_or_blank() {
    let mut errs = Vec::new();

    let mut m = json_object(&[("f", json!(" 2026-02-01 "))]);
    assert_eq!(
        opt_date(&mut m, "f", &mut errs),
        NaiveDate::from_ymd_opt(2026, 2, 1)
    );

    let mut m = Map::new();
    assert_eq!(opt_date(&mut m, "f", &mut errs), None);

    let mut m = json_object(&[("f", json!(""))]);
    assert_eq!(opt_date(&mut m, "f", &mut errs), None);

    assert!(errs.is_empty(), "{errs:?}");
}

#[test]
fn opt_date_rejects_invalid_and_non_string_values() {
    for value in [json!("2026-02-30"), json!("01/02/2026"), json!(20260201)] {
        let mut errs = Vec::new();
        let mut m = json_object(&[("awal_restruk", value.clone())]);
        assert_eq!(
            opt_date(&mut m, "awal_restruk", &mut errs),
            None,
            "value {value}"
        );
        assert_eq!(
            errs,
            vec![("awal_restruk", "harus YYYY-MM-DD".to_string())],
            "value {value}"
        );
    }
}

// --- parse: opt_decimal ----------------------------------------------------

#[test]
fn opt_decimal_accepts_numbers_and_numeric_strings() {
    let mut errs = Vec::new();

    let mut m = json_object(&[("f", json!(550_000_000))]);
    assert_eq!(
        opt_decimal(&mut m, "f", &mut errs),
        Some(Decimal::from(550_000_000i64))
    );

    let mut m = json_object(&[("f", json!(" 1.25 "))]);
    assert_eq!(
        opt_decimal(&mut m, "f", &mut errs),
        Some(Decimal::from_str("1.25").unwrap())
    );

    let mut m = json_object(&[("f", json!("-5"))]);
    assert_eq!(
        opt_decimal(&mut m, "f", &mut errs),
        Some(Decimal::from(-5i64))
    );

    assert!(errs.is_empty(), "{errs:?}");
}

#[test]
fn opt_decimal_is_none_for_missing_null_and_blank() {
    let mut errs = Vec::new();

    let mut m = Map::new();
    assert_eq!(opt_decimal(&mut m, "f", &mut errs), None);

    let mut m = json_object(&[("f", Value::Null)]);
    assert_eq!(opt_decimal(&mut m, "f", &mut errs), None);

    let mut m = json_object(&[("f", json!(" "))]);
    assert_eq!(opt_decimal(&mut m, "f", &mut errs), None);

    assert!(errs.is_empty(), "{errs:?}");
}

#[test]
fn opt_decimal_rejects_non_numeric_values() {
    for value in [json!("abc"), json!("1,5"), json!(true)] {
        let mut errs = Vec::new();
        let mut m = json_object(&[("nilai_proyek", value.clone())]);
        assert_eq!(
            opt_decimal(&mut m, "nilai_proyek", &mut errs),
            None,
            "value {value}"
        );
        assert_eq!(
            errs,
            vec![("nilai_proyek", "harus berupa angka".to_string())],
            "value {value}"
        );
    }
}

// --- parse: parse_body -----------------------------------------------------

#[test]
fn parse_body_extracts_and_trims_every_field() {
    let (input, errs) = parse_body(full_body());
    assert!(errs.is_empty(), "{errs:?}");

    assert_eq!(input.kategori_debitur, "80");
    assert_eq!(input.jenis_kredit, "05");
    assert_eq!(input.sifat_kredit, "9");
    assert_eq!(input.jenis_penggunaan, "10");
    assert_eq!(input.orientasi_penggunaan, "9");
    assert_eq!(input.sektor_ekonomi, "01469");
    assert_eq!(input.lokasi_proyek, "33.03");
    assert_eq!(input.nilai_proyek, Some(Decimal::from(550_000_000i64)));
    assert_eq!(input.jenis_suku_bunga, "1");
    assert_eq!(input.jenis_laporan_agunan, "19");
    assert_eq!(input.skim_akad_kredit, "00");
    assert_eq!(input.kredit_program, "001");
    assert_eq!(input.golongan_penjamin, "000");
    assert_eq!(input.bmpk, "00");
    assert_eq!(input.golongan_nasabah, "875");
    assert_eq!(input.cara_restruk.as_deref(), Some("01"));
    assert_eq!(input.frekuensi_restruk, Some(2));
    assert_eq!(input.awal_restruk, NaiveDate::from_ymd_opt(2026, 1, 1));
    assert_eq!(input.akhir_restruk, NaiveDate::from_ymd_opt(2026, 2, 1));
}

#[test]
fn parse_body_defaults_missing_fields_to_empty() {
    let (input, errs) = parse_body(Map::new());
    assert!(errs.is_empty(), "{errs:?}");

    assert_eq!(input.kategori_debitur, "");
    assert_eq!(input.bmpk, "");
    assert_eq!(input.nilai_proyek, None);
    assert_eq!(input.cara_restruk, None);
    assert_eq!(input.frekuensi_restruk, None);
}

#[test]
fn parse_body_reports_each_malformed_field() {
    let body = json_object(&[
        ("nilai_proyek", json!("abc")),
        ("frekuensi_restruk", json!("x")),
        ("awal_restruk", json!("nope")),
        ("akhir_restruk", json!(12)),
    ]);
    let (input, mut errs) = parse_body(body);
    errs.sort();

    let mut expected = vec![
        ("nilai_proyek", "harus berupa angka".to_string()),
        ("frekuensi_restruk", "harus bilangan bulat".to_string()),
        ("awal_restruk", "harus YYYY-MM-DD".to_string()),
        ("akhir_restruk", "harus YYYY-MM-DD".to_string()),
    ];
    expected.sort();

    assert_eq!(errs, expected);
    assert_eq!(input.nilai_proyek, None);
    assert_eq!(input.frekuensi_restruk, None);
    assert_eq!(input.awal_restruk, None);
    assert_eq!(input.akhir_restruk, None);
}

#[test]
fn parse_body_treats_blank_restructuring_fields_as_absent() {
    let body = json_object(&[
        ("cara_restruk", json!("   ")),
        ("frekuensi_restruk", json!("")),
        ("awal_restruk", json!("")),
        ("akhir_restruk", Value::Null),
    ]);
    let (input, errs) = parse_body(body);
    assert!(errs.is_empty(), "{errs:?}");

    assert_eq!(input.cara_restruk, None);
    assert_eq!(input.frekuensi_restruk, None);
    assert_eq!(input.awal_restruk, None);
    assert_eq!(input.akhir_restruk, None);
}

#[test]
fn parse_body_ignores_server_owned_fields() {
    let mut body = full_body();
    body.insert("id_kredit".into(), json!("999999999999999999"));
    body.insert("method".into(), json!("save"));

    let (input, errs) = parse_body(body);
    assert!(errs.is_empty(), "{errs:?}");
    assert_eq!(input.kategori_debitur, "80");
}

// --- rules: validate (ported inline coverage + boundaries) -----------------

#[test]
fn valid_input_has_no_errors() {
    assert!(validate(&valid()).is_empty());
}

#[test]
fn every_required_text_field_reports_wajib_diisi() {
    for field in REQUIRED_TEXT_FIELDS {
        let mut v = valid();
        blank_field(&mut v, field);
        assert!(
            has_error(&v, field, "wajib diisi"),
            "field {field} did not report wajib diisi: {:?}",
            validate(&v)
        );
    }
}

#[test]
fn missing_value_reports_required() {
    let mut v = valid();
    v.nilai_proyek = None;
    assert_eq!(
        messages(&v, "nilai_proyek"),
        vec!["wajib diisi".to_string()]
    );
}

#[test]
fn productive_usage_rejects_zero_value() {
    let mut v = valid();
    v.nilai_proyek = Some(Decimal::ZERO);
    assert!(fields(&v).contains(&"nilai_proyek"));
    assert!(has_error(
        &v,
        "nilai_proyek",
        "harus lebih besar dari 0 untuk jenis penggunaan 10/20"
    ));
}

#[test]
fn productive_usage_20_rejects_zero_and_accepts_positive() {
    let mut v = valid();
    v.jenis_penggunaan = "20".into();
    v.nilai_proyek = Some(Decimal::ZERO);
    assert!(has_error(
        &v,
        "nilai_proyek",
        "harus lebih besar dari 0 untuk jenis penggunaan 10/20"
    ));

    v.nilai_proyek = Some(Decimal::ONE);
    assert!(!fields(&v).contains(&"nilai_proyek"));
}

#[test]
fn negative_value_is_rejected_before_the_zero_rule() {
    let mut v = valid();
    v.nilai_proyek = Some(Decimal::from(-1i64));
    assert_eq!(
        messages(&v, "nilai_proyek"),
        vec!["tidak boleh negatif".to_string()]
    );
}

#[test]
fn consumptive_usage_requires_category_99_and_orientation_9() {
    let mut v = valid();
    v.jenis_penggunaan = "35".into();
    v.nilai_proyek = Some(Decimal::ZERO);
    v.kategori_debitur = "80".into();
    v.orientasi_penggunaan = "1".into();
    let reported = fields(&v);
    assert!(reported.contains(&"kategori_debitur"));
    assert!(reported.contains(&"orientasi_penggunaan"));
    assert!(has_error(
        &v,
        "kategori_debitur",
        "harus 99 untuk jenis penggunaan 35/39"
    ));
    assert!(has_error(
        &v,
        "orientasi_penggunaan",
        "harus 9 untuk jenis penggunaan 35/39"
    ));
}

#[test]
fn consumptive_usage_rejects_positive_value() {
    let mut v = valid();
    v.jenis_penggunaan = "39".into();
    v.kategori_debitur = "99".into();
    v.orientasi_penggunaan = "9".into();
    assert!(fields(&v).contains(&"nilai_proyek"));
    assert!(has_error(
        &v,
        "nilai_proyek",
        "harus 0 untuk jenis penggunaan 35/39"
    ));
}

#[test]
fn consumptive_usage_reports_every_violation() {
    let mut v = valid();
    v.jenis_penggunaan = "35".into();
    v.nilai_proyek = Some(Decimal::ONE);
    v.kategori_debitur = "80".into();
    v.orientasi_penggunaan = "1".into();

    assert_eq!(
        messages(&v, "nilai_proyek"),
        vec!["harus 0 untuk jenis penggunaan 35/39".to_string()]
    );
    assert_eq!(
        messages(&v, "kategori_debitur"),
        vec!["harus 99 untuk jenis penggunaan 35/39".to_string()]
    );
    assert_eq!(
        messages(&v, "orientasi_penggunaan"),
        vec!["harus 9 untuk jenis penggunaan 35/39".to_string()]
    );
}

#[test]
fn consumptive_usage_accepts_zero_value_and_valid_classification() {
    for code in ["35", "39"] {
        let mut v = valid();
        v.jenis_penggunaan = code.into();
        v.nilai_proyek = Some(Decimal::ZERO);
        v.kategori_debitur = "99".into();
        v.orientasi_penggunaan = "9".into();
        assert!(validate(&v).is_empty(), "{code}: {:?}", validate(&v));
    }
}

#[test]
fn consumptive_usage_without_value_only_reports_required() {
    let mut v = valid();
    v.jenis_penggunaan = "35".into();
    v.nilai_proyek = None;
    v.kategori_debitur = "99".into();
    v.orientasi_penggunaan = "9".into();
    assert_eq!(
        messages(&v, "nilai_proyek"),
        vec!["wajib diisi".to_string()]
    );
}

#[test]
fn restructuring_fields_are_all_or_none() {
    let mut v = valid();
    v.cara_restruk = Some("01".into());
    let reported = fields(&v);
    assert!(reported.contains(&"frekuensi_restruk"));
    assert!(reported.contains(&"awal_restruk"));
    assert!(reported.contains(&"akhir_restruk"));
    assert!(has_error(
        &v,
        "frekuensi_restruk",
        "wajib diisi bila cara_restruk diisi"
    ));
    assert!(has_error(
        &v,
        "awal_restruk",
        "wajib diisi bila cara_restruk diisi"
    ));
    assert!(has_error(
        &v,
        "akhir_restruk",
        "wajib diisi bila cara_restruk diisi"
    ));

    let mut v = valid();
    v.frekuensi_restruk = Some(1);
    assert!(fields(&v).contains(&"cara_restruk"));
    assert!(has_error(
        &v,
        "cara_restruk",
        "wajib diisi bila mengisi data restrukturisasi"
    ));
}

#[test]
fn restructuring_dates_without_cara_report_cara_restruk() {
    let mut v = valid();
    v.awal_restruk = Some(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
    assert!(has_error(
        &v,
        "cara_restruk",
        "wajib diisi bila mengisi data restrukturisasi"
    ));
}

#[test]
fn restructuring_with_cara_but_no_dates_reports_both_dates() {
    let mut v = valid();
    v.cara_restruk = Some("01".into());
    v.frekuensi_restruk = Some(1);
    assert!(has_error(
        &v,
        "awal_restruk",
        "wajib diisi bila cara_restruk diisi"
    ));
    assert!(has_error(
        &v,
        "akhir_restruk",
        "wajib diisi bila cara_restruk diisi"
    ));
}

#[test]
fn restructuring_rejects_reversed_dates() {
    let mut v = valid();
    v.cara_restruk = Some("01".into());
    v.frekuensi_restruk = Some(1);
    v.awal_restruk = Some(NaiveDate::from_ymd_opt(2026, 2, 1).unwrap());
    v.akhir_restruk = Some(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
    assert!(fields(&v).contains(&"akhir_restruk"));
    assert!(has_error(
        &v,
        "akhir_restruk",
        "tidak boleh sebelum awal_restruk"
    ));
}

#[test]
fn restructuring_allows_equal_start_and_end_dates() {
    let mut v = valid();
    v.cara_restruk = Some("01".into());
    v.frekuensi_restruk = Some(0);
    v.awal_restruk = Some(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
    v.akhir_restruk = Some(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
    assert!(validate(&v).is_empty(), "{:?}", validate(&v));
}

#[test]
fn restructuring_frequency_must_be_non_negative() {
    let mut v = valid();
    v.cara_restruk = Some("01".into());
    v.frekuensi_restruk = Some(-1);
    v.awal_restruk = Some(NaiveDate::from_ymd_opt(2026, 1, 1).unwrap());
    v.akhir_restruk = Some(NaiveDate::from_ymd_opt(2026, 1, 2).unwrap());
    assert_eq!(
        messages(&v, "frekuensi_restruk"),
        vec!["tidak boleh negatif".to_string()]
    );
}

#[test]
fn missing_required_fields_are_reported() {
    let mut v = valid();
    v.bmpk = String::new();
    v.nilai_proyek = None;
    let reported = fields(&v);
    assert!(reported.contains(&"bmpk"));
    assert!(reported.contains(&"nilai_proyek"));
}

// --- model: CreditCodeResponse mapping and serde ---------------------------

fn updated_at() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 1, 2, 3, 4, 5).unwrap()
}

fn updated_by() -> Uuid {
    Uuid::parse_str("00000000-0000-4000-8000-0000000000aa").unwrap()
}

fn sample_row() -> CreditCodeRow {
    CreditCodeRow {
        kategori_debitur: "80".into(),
        jenis_kredit: "05".into(),
        sifat_kredit: "9".into(),
        jenis_penggunaan: "10".into(),
        orientasi_penggunaan: "9".into(),
        sektor_ekonomi: "01469".into(),
        lokasi_proyek: "33.03".into(),
        nilai_proyek: Decimal::from(550_000_000i64),
        jenis_suku_bunga: "1".into(),
        jenis_laporan_agunan: "19".into(),
        skim_akad_kredit: "00".into(),
        kredit_program: "001".into(),
        golongan_penjamin: "000".into(),
        bmpk: "00".into(),
        golongan_nasabah: "875".into(),
        cara_restruk: Some("01".into()),
        frekuensi_restruk: Some(2),
        awal_restruk: NaiveDate::from_ymd_opt(2026, 1, 1),
        akhir_restruk: NaiveDate::from_ymd_opt(2026, 2, 1),
        updated_at: updated_at(),
        updated_by: Some(updated_by()),
    }
}

#[test]
fn response_without_row_reports_absent_with_zero_value() {
    let response = CreditCodeResponse::new(CREDIT_ID, None);
    assert!(!response.exists);
    assert_eq!(response.id_kredit, CREDIT_ID);
    assert_eq!(response.nilai_proyek, Decimal::ZERO);
    assert_eq!(response.kategori_debitur, None);
    assert_eq!(response.golongan_nasabah, None);
    assert_eq!(response.updated_at, None);
    assert_eq!(response.updated_by, None);
}

#[test]
fn response_with_row_maps_every_column() {
    let response = CreditCodeResponse::new(CREDIT_ID, Some(sample_row()));
    assert!(response.exists);
    assert_eq!(response.id_kredit, CREDIT_ID);
    assert_eq!(response.kategori_debitur.as_deref(), Some("80"));
    assert_eq!(response.jenis_kredit.as_deref(), Some("05"));
    assert_eq!(response.sifat_kredit.as_deref(), Some("9"));
    assert_eq!(response.jenis_penggunaan.as_deref(), Some("10"));
    assert_eq!(response.orientasi_penggunaan.as_deref(), Some("9"));
    assert_eq!(response.sektor_ekonomi.as_deref(), Some("01469"));
    assert_eq!(response.lokasi_proyek.as_deref(), Some("33.03"));
    assert_eq!(response.nilai_proyek, Decimal::from(550_000_000i64));
    assert_eq!(response.jenis_suku_bunga.as_deref(), Some("1"));
    assert_eq!(response.jenis_laporan_agunan.as_deref(), Some("19"));
    assert_eq!(response.skim_akad_kredit.as_deref(), Some("00"));
    assert_eq!(response.kredit_program.as_deref(), Some("001"));
    assert_eq!(response.golongan_penjamin.as_deref(), Some("000"));
    assert_eq!(response.bmpk.as_deref(), Some("00"));
    assert_eq!(response.golongan_nasabah.as_deref(), Some("875"));
    assert_eq!(response.cara_restruk.as_deref(), Some("01"));
    assert_eq!(response.frekuensi_restruk, Some(2));
    assert_eq!(response.awal_restruk, NaiveDate::from_ymd_opt(2026, 1, 1));
    assert_eq!(response.akhir_restruk, NaiveDate::from_ymd_opt(2026, 2, 1));
    assert_eq!(response.updated_at, Some(updated_at()));
    assert_eq!(response.updated_by, Some(updated_by()));
}

#[test]
fn response_maps_legacy_agunan_code_9_to_19() {
    let mut row = sample_row();
    row.jenis_laporan_agunan = "9".into();
    let response = CreditCodeResponse::new(CREDIT_ID, Some(row));
    assert_eq!(response.jenis_laporan_agunan.as_deref(), Some("19"));
}

#[test]
fn response_keeps_non_legacy_agunan_codes() {
    let mut row = sample_row();
    row.jenis_laporan_agunan = "20".into();
    let response = CreditCodeResponse::new(CREDIT_ID, Some(row));
    assert_eq!(response.jenis_laporan_agunan.as_deref(), Some("20"));
}

#[test]
fn response_serializes_decimal_as_json_number() {
    let value =
        serde_json::to_value(CreditCodeResponse::new(CREDIT_ID, Some(sample_row()))).unwrap();
    assert_eq!(value["exists"], json!(true));
    assert_eq!(value["id_kredit"], json!(CREDIT_ID));
    assert!(value["nilai_proyek"].is_number());
    assert_eq!(value["nilai_proyek"].as_f64(), Some(550_000_000.0));
    assert_eq!(value["jenis_laporan_agunan"], json!("19"));
    assert_eq!(value["updated_by"], json!(updated_by().to_string()));
    assert!(
        value["updated_at"]
            .as_str()
            .is_some_and(|s| s.starts_with("2026-01-02T03:04:05")),
        "updated_at = {}",
        value["updated_at"]
    );
}

#[test]
fn row_serializes_all_audit_columns() {
    let value = serde_json::to_value(sample_row()).unwrap();
    assert_eq!(value["kategori_debitur"], json!("80"));
    assert!(value["nilai_proyek"].is_number());
    assert_eq!(value["nilai_proyek"].as_f64(), Some(550_000_000.0));
    assert_eq!(value["jenis_laporan_agunan"], json!("19"));
    assert_eq!(value["updated_by"], json!(updated_by().to_string()));
    assert!(
        value["updated_at"]
            .as_str()
            .is_some_and(|s| s.starts_with("2026-01-02T03:04:05")),
        "updated_at = {}",
        value["updated_at"]
    );
}

// --- handlers: catalog shape and query params ------------------------------

#[test]
fn ref_row_serializes_as_kode_and_nama() {
    let value = serde_json::to_value(RefRow {
        kode: "19".into(),
        nama: "KUK".into(),
    })
    .unwrap();
    assert_eq!(value, json!({"kode": "19", "nama": "KUK"}));
}

#[test]
fn credit_code_refs_serializes_thirteen_catalog_lists() {
    let refs = CreditCodeRefs {
        kategori_debitur: Vec::new(),
        jenis_kredit: Vec::new(),
        sifat_kredit: Vec::new(),
        jenis_penggunaan: Vec::new(),
        orientasi_penggunaan: Vec::new(),
        jenis_suku_bunga: Vec::new(),
        jenis_laporan_agunan: Vec::new(),
        skim_akad_kredit: Vec::new(),
        kredit_program: Vec::new(),
        golongan_penjamin: Vec::new(),
        bmpk: Vec::new(),
        golongan_nasabah: Vec::new(),
        cara_restruk: Vec::new(),
    };
    let value = serde_json::to_value(&refs).unwrap();
    let object = value.as_object().expect("catalog object");
    let expected = [
        "kategori_debitur",
        "jenis_kredit",
        "sifat_kredit",
        "jenis_penggunaan",
        "orientasi_penggunaan",
        "jenis_suku_bunga",
        "jenis_laporan_agunan",
        "skim_akad_kredit",
        "kredit_program",
        "golongan_penjamin",
        "bmpk",
        "golongan_nasabah",
        "cara_restruk",
    ];
    assert_eq!(object.len(), expected.len());
    for key in expected {
        assert!(
            object.get(key).is_some_and(Value::is_array),
            "missing catalog {key}"
        );
    }
}

#[test]
fn project_location_query_reads_optional_q() {
    let uri: axum::http::Uri = "/api/v1/ref/lokasi-proyek?q=pur".parse().unwrap();
    let Query(query) = Query::<ProjectLocationQuery>::try_from_uri(&uri).unwrap();
    assert_eq!(query.q.as_deref(), Some("pur"));

    let uri: axum::http::Uri = "/api/v1/ref/lokasi-proyek".parse().unwrap();
    let Query(query) = Query::<ProjectLocationQuery>::try_from_uri(&uri).unwrap();
    assert_eq!(query.q, None);
}

// --- error mapping ---------------------------------------------------------

#[tokio::test]
async fn validation_failures_map_to_bad_request_field_errors() {
    let body = json_object(&[("bmpk", json!(""))]);
    let (input, mut errors) = parse_body(body);
    errors.extend(validate(&input));

    let mut error = ApiError::validation("Data sandi kredit tidak valid.");
    for (field, message) in errors {
        error = error.field(field, message);
    }

    let response = error.into_response();
    assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    let body: Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(body["error"]["code"], "VALIDATION_ERROR");
    assert_eq!(body["error"]["message"], "Data sandi kredit tidak valid.");
    assert_eq!(body["error"]["fields"]["bmpk"], "wajib diisi");
    assert_eq!(body["error"]["fields"]["nilai_proyek"], "wajib diisi");
}

// --- authorization and route guards ---------------------------------------

/// Deterministic HS256 token: fixed claims, far-future expiry, test secret.
fn token_for(role: &str) -> String {
    let claims = Claims {
        iss: ISS.into(),
        aud: AUD.into(),
        sub: "00000000-0000-4000-8000-000000000001".into(),
        role: role.into(),
        kode_kantor: "1075".into(),
        kode_wilayah: None,
        username: "sandi.analis".into(),
        must_change_password: false,
        jti: "00000000-0000-4000-8000-000000000002".into(),
        iat: 1_800_000_000,
        exp: 4_000_000_000,
    };
    encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(common::TEST_JWT_SECRET),
    )
    .unwrap()
}

#[tokio::test]
async fn every_credit_code_route_requires_authentication() {
    let app = common::lazy_app();
    let credit_path = format!("/api/v1/permohonan/{CREDIT_ID}/sandi-kredit");
    let requests = [
        (Method::GET, credit_path.as_str(), None),
        (Method::PUT, credit_path.as_str(), Some(json!({}))),
        (Method::GET, "/api/v1/ref/sandi-kredit", None),
        (Method::GET, "/api/v1/ref/lokasi-proyek", None),
    ];

    for (method, uri, payload) in requests {
        let request = common::json_request(method, uri, payload, None, None);
        let reply = common::send(&app, request).await;
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED, "{uri}");
        assert_eq!(reply.error_code(), Some("UNAUTHORIZED"), "{uri}");
    }
}

#[tokio::test]
async fn put_credit_code_is_forbidden_for_every_role_except_analis() {
    let app = common::lazy_app();
    let path = format!("/api/v1/permohonan/{CREDIT_ID}/sandi-kredit");
    let roles = [
        "ADMIN",
        "AO",
        "KOMITE",
        "KEPALA_CABANG",
        "KEPALA_WILAYAH",
        "DIREKTUR_BISNIS",
        "DIREKTUR_UTAMA",
        "AUDITOR",
    ];

    for role in roles {
        let token = token_for(role);
        let request = common::json_request(Method::PUT, &path, Some(json!({})), Some(&token), None);
        let reply = common::send(&app, request).await;
        assert_eq!(reply.status, StatusCode::FORBIDDEN, "role {role}");
        assert_eq!(reply.error_code(), Some("FORBIDDEN"), "role {role}");
    }
}

#[tokio::test]
async fn malformed_bearer_token_is_unauthorized() {
    let app = common::lazy_app();
    let request = common::json_request(
        Method::GET,
        "/api/v1/ref/sandi-kredit",
        None,
        Some("not-a-jwt"),
        None,
    );
    let reply = common::send(&app, request).await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert_eq!(reply.error_code(), Some("UNAUTHORIZED"));
}
