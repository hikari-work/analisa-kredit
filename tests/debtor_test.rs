//! Unit and pre-database integration coverage for the `debtor` module.
//!
//! Pure helpers are exercised directly; the HTTP tests only hit paths that fail
//! before any database access (authentication, role checks, request parsing and
//! field validation), so they run on the lazy harness without Postgres or S3.

// The frozen harness assigns `has_body` before an early return; keep clippy
// quiet without touching that shared file.
#[allow(unused_assignments)]
mod common;

use std::str::FromStr;

use axum::Router;
use axum::http::{Method, StatusCode};
use chrono::NaiveDate;
use rust_decimal::Decimal;
use serde::Serialize;
use serde_json::{Map, Value, json};

use analisa_kredit::error::Code;
use analisa_kredit::modules::auth::{UserSummary, issue_access};
use analisa_kredit::modules::debtor::{
    CreditQuery, DetailRow, bad, compute_age, date, dec_opt, nonneg_small, nullable_dec,
    nullable_nonneg_small, nullable_text, num_opt, num_str, parse_spouse, req_text, req_text_max,
    require_keys, small, spouse_response, text, valid_3digit, valid_5digit, valid_cif, valid_email,
};
use analisa_kredit::shared::pagination::{LimitParams, PageParams};
use common::*;

const DEBTOR_CIF: &str = "3303160707740000";
const SPOUSE_CIF: &str = "3303160707740001";

fn day(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).expect("valid date")
}

/// Access token signed with the harness secret for the given role.
fn token(role: &str) -> String {
    let user = UserSummary {
        id: uuid::Uuid::nil(),
        username: "tester".into(),
        nama: "Tester".into(),
        role: role.into(),
        kode_kantor: "1075".into(),
        kode_wilayah: None,
        must_change_password: false,
    };
    issue_access(TEST_JWT_SECRET, &user).expect("issue access token")
}

async fn get_as(app: &Router, uri: &str, token: &str) -> Reply {
    send(app, json_request(Method::GET, uri, None, Some(token), None)).await
}

async fn post_as(app: &Router, uri: &str, body: Value, token: &str) -> Reply {
    send(
        app,
        json_request(Method::POST, uri, Some(body), Some(token), None),
    )
    .await
}

async fn put_as(app: &Router, uri: &str, body: Value, token: &str) -> Reply {
    send(
        app,
        json_request(Method::PUT, uri, Some(body), Some(token), None),
    )
    .await
}

fn field_error<'a>(reply: &'a Reply, field: &str) -> &'a str {
    reply.json()["error"]["fields"][field]
        .as_str()
        .unwrap_or("<missing>")
}

/// A create-debtor body that passes every check up to the region query.
fn debtor_body() -> Value {
    json!({
        "cif": DEBTOR_CIF,
        "nama_sesuai_id": "Budi Santoso",
        "nama_lengkap": "Budi Santoso",
        "nama_panggilan": "Budi",
        "jenis_id": "1",
        "jenis_kelamin": "l",
        "tempat_lahir": "Purbalingga",
        "tanggal_lahir": "1990-01-01",
        "status_perkawinan": "2",
        "agama": "1",
        "pendidikan": "3",
        "hobi": "Membaca",
        "hubungan_dengan_bank": "0001",
        "golongan_debitur": "1",
        "rt": "005",
        "rw": "013",
        "kode_provinsi": "0900",
        "kode_kabupaten": "0916",
        "kode_kecamatan": "09160p",
        "kode_desa": "0916pd",
        "tahun_tinggal": "5",
        "status_tempat_tinggal": "1",
        "nama_ibu_kandung": "Siti",
        "kode_sektor_ekonomi": "1",
        "pekerjaan": "034",
        "detail_pekerjaan": "Karyawan",
        "lama_bekerja_tahun": "5",
        "tempat_bekerja": "PT Contoh",
        "alamat_tempat_bekerja": "Jl Contoh",
        "sumber_penghasilan": "10",
        "pisah_harta": "n"
    })
}

fn spouse_map() -> Map<String, Value> {
    json!({
        "pasangan_cif": SPOUSE_CIF,
        "nama_sesuai_id": "Ani Wijaya",
        "tempat_lahir": "Purbalingga",
        "tanggal_lahir": "1992-02-29",
        "status_pasangan": "1",
        "pekerjaan": "034",
        "detail_pekerjaan": "Ibu rumah tangga",
        "alamat": "Jl Mawar",
        "rt": "005",
        "rw": "013",
        "kode_provinsi": "0900",
        "kode_kabupaten": "0916",
        "kode_kecamatan": "09160p",
        "kode_desa": "0916pd",
        "nomor_akta_perkawinan": "21/21/IV/1994"
    })
    .as_object()
    .expect("object")
    .clone()
}

// ---------------------------------------------------------------------------
// Validation helpers
// ---------------------------------------------------------------------------

#[test]
fn valid_cif_requires_exactly_sixteen_ascii_digits() {
    assert!(valid_cif("3303160707740000"));
    assert!(!valid_cif("330316070774000"), "15 digits");
    assert!(!valid_cif("33031607077400000"), "17 digits");
    assert!(!valid_cif("330316070774000a"), "letter");
    assert!(!valid_cif(""), "empty");
    assert!(!valid_cif("3303 1607 7400 00"), "spaces");
}

#[test]
fn digit_group_validators_check_exact_length() {
    assert!(valid_3digit("005"));
    assert!(!valid_3digit("05"));
    assert!(!valid_3digit("0005"));
    assert!(!valid_3digit("00a"));
    assert!(valid_5digit("12345"));
    assert!(!valid_5digit("1234"));
    assert!(!valid_5digit("123456"));
    assert!(!valid_5digit("1234a"));
}

#[test]
fn valid_email_requires_single_at_and_dotted_domain() {
    assert!(valid_email("budi@example.com"));
    assert!(valid_email("budi.santoso@mail.co.id"));
    assert!(!valid_email("budi"));
    assert!(!valid_email("budi@"));
    assert!(!valid_email("@example.com"));
    assert!(!valid_email("budi@@example.com"));
    assert!(!valid_email("budi@example"));
    assert!(!valid_email("budi@.com"));
    assert!(!valid_email("budi@com."));
    assert!(!valid_email("bu di@example.com"));
    assert!(!valid_email("budi@exa mple.com"));
}

#[test]
fn compute_age_floors_days_and_never_negative() {
    let dob = day(1974, 7, 7);
    let today = day(2026, 12, 2);
    assert_eq!(compute_age(dob, today), 52);
    assert_eq!(compute_age(today, dob), 0, "birth date in the future");
    assert_eq!(compute_age(dob, dob), 0, "born today");
    assert_eq!(compute_age(day(2000, 1, 1), day(2020, 1, 1)), 20);
}

#[test]
fn compute_age_boundary_around_birthday() {
    let born = day(2000, 3, 1);
    assert_eq!(
        compute_age(born, day(2020, 2, 29)),
        19,
        "day before 20th birthday"
    );
    assert_eq!(compute_age(born, day(2020, 3, 1)), 20, "on 20th birthday");
    assert_eq!(compute_age(born, day(2020, 3, 2)), 20, "day after");
}

#[test]
fn text_trims_and_accepts_numbers() {
    assert_eq!(text(json!("  Budi  "), "nama").unwrap(), "Budi");
    assert_eq!(text(json!(12), "nama").unwrap(), "12");
    let err = expect_err(text(json!(true), "nama"), "expected validation error");
    assert_eq!(err.code, Code::Validation);
    assert_eq!(field_of(&err, "nama"), "harus berupa teks");
}

#[test]
fn req_text_rejects_empty_after_trim() {
    assert_eq!(req_text(json!(" Budi "), "nama").unwrap(), "Budi");
    for empty in [json!(""), json!("   ")] {
        let err = expect_err(req_text(empty, "nama"), "expected error");
        assert_eq!(field_of(&err, "nama"), "wajib diisi");
    }
    let err = expect_err(req_text(Value::Null, "nama"), "expected error");
    assert_eq!(field_of(&err, "nama"), "harus berupa teks");
}

#[test]
fn req_text_max_counts_characters_not_bytes() {
    assert_eq!(req_text_max(json!("abc"), "nama", 3).unwrap(), "abc");
    let err = expect_err(
        req_text_max(json!("abcd"), "nama", 3),
        "expected validation error",
    );
    assert_eq!(field_of(&err, "nama"), "maksimal 3 karakter");

    let two_byte = "é".repeat(200);
    assert!(req_text_max(json!(two_byte), "nama", 200).is_ok());
    let over = "é".repeat(201);
    assert!(req_text_max(json!(over), "nama", 200).is_err());
}

#[test]
fn nullable_text_normalizes_empty_and_optional_dash() {
    assert_eq!(nullable_text(Value::Null, "x", false).unwrap(), None);
    assert_eq!(nullable_text(json!(""), "x", false).unwrap(), None);
    assert_eq!(nullable_text(json!("   "), "x", false).unwrap(), None);
    assert_eq!(nullable_text(json!("-"), "x", true).unwrap(), None);
    assert_eq!(
        nullable_text(json!("-"), "x", false).unwrap(),
        Some("-".to_string())
    );
    assert_eq!(
        nullable_text(json!("  nilai  "), "x", false).unwrap(),
        Some("nilai".to_string())
    );
    assert_eq!(
        nullable_text(json!(12), "x", false).unwrap(),
        Some("12".to_string())
    );
    assert!(nullable_text(json!(false), "x", false).is_err());
}

#[test]
fn date_parses_only_iso_year_month_day() {
    assert_eq!(
        date(json!("2026-01-02"), "tanggal").unwrap(),
        day(2026, 1, 2)
    );
    assert_eq!(
        date(json!(" 2026-01-02 "), "tanggal").unwrap(),
        day(2026, 1, 2)
    );
    for invalid in [
        "2026/01/02",
        "2026-13-01",
        "2026-02-30",
        "02-01-2026",
        "not-a-date",
    ] {
        let err = expect_err(date(json!(invalid), "tanggal"), "expected validation error");
        assert_eq!(err.code, Code::Validation, "input {invalid}");
        assert_eq!(field_of(&err, "tanggal"), "harus YYYY-MM-DD");
    }
    assert!(date(Value::Null, "tanggal").is_err());
    assert!(date(json!(20260102), "tanggal").is_err());
}

#[test]
fn small_accepts_integral_numbers_and_rejects_fractions() {
    assert_eq!(small(json!(12), "n").unwrap(), 12);
    assert_eq!(small(json!(-5), "n").unwrap(), -5);
    assert_eq!(small(json!(" 7 "), "n").unwrap(), 7);
    assert_eq!(small(json!(12.0), "n").unwrap(), 12);
    assert_eq!(small(json!(32767), "n").unwrap(), 32767);
    assert_eq!(small(json!(-32768), "n").unwrap(), -32768);

    for invalid in [
        json!(12.5),
        json!(true),
        json!(-32769),
        json!(32768),
        json!("abc"),
        Value::Null,
    ] {
        let err = expect_err(small(invalid.clone(), "n"), "expected validation error");
        assert_eq!(err.code, Code::Validation, "input {invalid}");
        assert_eq!(field_of(&err, "n"), "harus bilangan bulat");
    }
}

#[test]
fn nonneg_small_rejects_negative() {
    assert_eq!(nonneg_small(json!(0), "n").unwrap(), 0);
    assert_eq!(nonneg_small(json!(5), "n").unwrap(), 5);
    let err = expect_err(nonneg_small(json!(-1), "n"), "expected validation error");
    assert_eq!(field_of(&err, "n"), "tidak boleh negatif");
    assert!(nonneg_small(json!(1.5), "n").is_err());
}

#[test]
fn nullable_nonneg_small_allows_absent() {
    assert_eq!(nullable_nonneg_small(Value::Null, "n").unwrap(), None);
    assert_eq!(nullable_nonneg_small(json!(0), "n").unwrap(), Some(0));
    assert_eq!(nullable_nonneg_small(json!("3"), "n").unwrap(), Some(3));
    assert!(nullable_nonneg_small(json!(-1), "n").is_err());
}

#[test]
fn nullable_dec_parses_decimal_and_normalizes_dash() {
    assert_eq!(nullable_dec(Value::Null, "x").unwrap(), None);
    assert_eq!(nullable_dec(json!(""), "x").unwrap(), None);
    assert_eq!(nullable_dec(json!("-"), "x").unwrap(), None);
    assert_eq!(
        nullable_dec(json!(" 10.5 "), "x").unwrap(),
        Some(Decimal::from_str("10.5").unwrap())
    );
    assert_eq!(
        nullable_dec(json!(10), "x").unwrap(),
        Some(Decimal::from_str("10").unwrap())
    );
    for invalid in [json!("abc"), json!(true)] {
        let err = expect_err(nullable_dec(invalid, "x"), "expected validation error");
        assert_eq!(field_of(&err, "x"), "harus berupa angka");
    }
}

#[test]
fn require_keys_rejects_absent_blank_and_null() {
    let mut m = Map::new();
    m.insert("nama".into(), json!("Budi"));
    m.insert("umur".into(), json!(30));
    assert!(require_keys(&m, &["nama", "umur"]).is_ok());

    for (key, value) in [
        ("kota", None),
        ("kota", Some(Value::Null)),
        ("kota", Some(json!(""))),
        ("kota", Some(json!("   "))),
    ] {
        let mut m = Map::new();
        if let Some(v) = value {
            m.insert(key.into(), v);
        }
        let err = expect_err(require_keys(&m, &[key]), "expected validation error");
        assert_eq!(err.code, Code::Validation);
        assert_eq!(field_of(&err, key), "wajib diisi");
    }
}

#[test]
fn bad_builds_validation_error_with_field_map() {
    let err = bad("rt", "harus tepat 3 digit");
    assert_eq!(err.code, Code::Validation);
    assert_eq!(err.message, "rt harus tepat 3 digit.");
    assert_eq!(field_of(&err, "rt"), "harus tepat 3 digit");
}

fn field_of<'a>(err: &'a analisa_kredit::error::ApiError, name: &str) -> &'a str {
    err.fields
        .as_ref()
        .and_then(|f| f.get(name))
        .and_then(Value::as_str)
        .unwrap_or("<missing>")
}

/// Unwraps the error half without requiring the success type to be `Debug`.
fn expect_err<T, E>(result: Result<T, E>, context: &str) -> E {
    match result {
        Ok(_) => panic!("expected an error: {context}"),
        Err(err) => err,
    }
}

// ---------------------------------------------------------------------------
// DTO serialization and list formatting
// ---------------------------------------------------------------------------

#[derive(Serialize)]
struct NumOptWrap {
    #[serde(serialize_with = "num_opt")]
    v: Option<String>,
}

#[derive(Serialize)]
struct NumStrWrap {
    #[serde(serialize_with = "num_str")]
    v: String,
}

#[derive(Serialize)]
struct DecOptWrap {
    #[serde(serialize_with = "dec_opt")]
    v: Option<Decimal>,
}

#[test]
fn num_opt_serializes_numeric_strings_only() {
    let as_num = serde_json::to_value(NumOptWrap {
        v: Some("32767".into()),
    })
    .unwrap();
    assert_eq!(as_num["v"], json!(32767));

    for non_numeric in [Some("abc".to_string()), Some("1.5".to_string()), None] {
        let value = serde_json::to_value(NumOptWrap { v: non_numeric }).unwrap();
        assert_eq!(value["v"], Value::Null);
    }
}

#[test]
fn num_str_serializes_numbers_and_falls_back_to_string() {
    let numeric = serde_json::to_value(NumStrWrap { v: "1".into() }).unwrap();
    assert_eq!(numeric["v"], json!(1));
    let text = serde_json::to_value(NumStrWrap { v: "istri".into() }).unwrap();
    assert_eq!(text["v"], json!("istri"));
}

#[test]
fn dec_opt_serializes_decimal_as_number() {
    let some = serde_json::to_value(DecOptWrap {
        v: Some(Decimal::from_str("10.5").unwrap()),
    })
    .unwrap();
    assert_eq!(some["v"], json!(10.5));

    let none = serde_json::to_value(DecOptWrap { v: None }).unwrap();
    assert_eq!(none["v"], Value::Null);
}

#[test]
fn detail_formats_address_with_fixed_separators() {
    let row = DetailRow {
        cif: DEBTOR_CIF.into(),
        nama: "Budi Santoso".into(),
        alamat: Some("Jl Mawar".into()),
        rt: "005".into(),
        rw: "013".into(),
        desa: Some("Pengadegan".into()),
        kecamatan: Some("Pengadegan".into()),
        kabupaten: Some("Purbalingga".into()),
        provinsi: Some("Jawa Tengah".into()),
    };
    assert_eq!(
        row.detail(),
        "Jl Mawar RT. 005 RW. 013 Ds. Pengadegan Kec. Pengadegan Kab. Purbalingga Prop. Jawa Tengah"
    );
}

#[test]
fn detail_keeps_separators_when_parts_missing() {
    let row = DetailRow {
        cif: DEBTOR_CIF.into(),
        nama: "Budi Santoso".into(),
        alamat: None,
        rt: "005".into(),
        rw: "013".into(),
        desa: None,
        kecamatan: None,
        kabupaten: None,
        provinsi: None,
    };
    assert_eq!(row.detail(), " RT. 005 RW. 013 Ds.  Kec.  Kab.  Prop. ");
}

// ---------------------------------------------------------------------------
// Spouse parsing and response mapping
// ---------------------------------------------------------------------------

fn with(map: Map<String, Value>, key: &str, value: Value) -> Map<String, Value> {
    let mut m = map;
    m.insert(key.into(), value);
    m
}

fn without(mut map: Map<String, Value>, key: &str) -> Map<String, Value> {
    map.remove(key);
    map
}

#[test]
fn spouse_parse_accepts_a_complete_payload() {
    let data = parse_spouse(spouse_map()).expect("valid spouse");
    let response = serde_json::to_value(spouse_response(DEBTOR_CIF, &data)).unwrap();
    assert_eq!(response["debitur_cif"], json!(DEBTOR_CIF));
    assert_eq!(response["pasangan_cif"], json!(SPOUSE_CIF));
    assert_eq!(response["jenis_relasi"], json!("PASANGAN"));
    assert_eq!(response["status_pasangan"], json!(1));
    assert_eq!(response["nomor_akta_perkawinan"], json!("21/21/IV/1994"));
    assert_eq!(response["pasangan"]["cif"], json!(SPOUSE_CIF));
    assert_eq!(response["pasangan"]["nama_sesuai_id"], json!("Ani Wijaya"));
}

#[test]
fn spouse_parse_accepts_numeric_status_and_maps_it_to_number() {
    let data = parse_spouse(with(spouse_map(), "status_pasangan", json!(2))).expect("valid");
    let response = serde_json::to_value(spouse_response(DEBTOR_CIF, &data)).unwrap();
    assert_eq!(response["status_pasangan"], json!(2));
}

#[test]
fn spouse_parse_rejects_non_sixteen_digit_cif() {
    let err = expect_err(
        parse_spouse(with(spouse_map(), "pasangan_cif", json!("123"))),
        "expected validation error",
    );
    assert_eq!(err.code, Code::Validation);
    assert_eq!(field_of(&err, "pasangan_cif"), "harus 16 digit");
}

#[test]
fn spouse_parse_rejects_future_birth_date() {
    let err = expect_err(
        parse_spouse(with(spouse_map(), "tanggal_lahir", json!("2999-01-01"))),
        "expected validation error",
    );
    assert_eq!(field_of(&err, "tanggal_lahir"), "tidak boleh masa depan");
}

#[test]
fn spouse_parse_rejects_unknown_status() {
    let err = expect_err(
        parse_spouse(with(spouse_map(), "status_pasangan", json!("3"))),
        "expected validation error",
    );
    assert_eq!(field_of(&err, "status_pasangan"), "harus 1 atau 2");
}

#[test]
fn spouse_parse_rejects_malformed_rt_rw() {
    let err = expect_err(
        parse_spouse(with(spouse_map(), "rt", json!("12"))),
        "expected validation error",
    );
    assert_eq!(field_of(&err, "rt"), "harus tepat 3 digit");
    let err = expect_err(
        parse_spouse(with(spouse_map(), "rw", json!("1234"))),
        "expected validation error",
    );
    assert_eq!(field_of(&err, "rw"), "harus tepat 3 digit");
}

#[test]
fn spouse_parse_requires_every_field() {
    for key in [
        "pasangan_cif",
        "nama_sesuai_id",
        "tempat_lahir",
        "tanggal_lahir",
        "status_pasangan",
        "pekerjaan",
        "detail_pekerjaan",
        "alamat",
        "rt",
        "rw",
        "kode_provinsi",
        "kode_kabupaten",
        "kode_kecamatan",
        "kode_desa",
        "nomor_akta_perkawinan",
    ] {
        let err = expect_err(
            parse_spouse(without(spouse_map(), key)),
            "expected validation error",
        );
        assert_eq!(err.code, Code::Validation, "missing {key}");
        assert_eq!(field_of(&err, key), "wajib diisi", "missing {key}");
    }
}

// ---------------------------------------------------------------------------
// Pagination and credit parameters
// ---------------------------------------------------------------------------

#[test]
fn page_params_default_and_bounds() {
    let page = PageParams {
        page: None,
        per_page: None,
    }
    .resolve()
    .expect("defaults");
    assert_eq!((page.page, page.per_page, page.offset), (1, 25, 0));

    let page = PageParams {
        page: Some(3),
        per_page: Some(10),
    }
    .resolve()
    .expect("custom");
    assert_eq!(page.offset, 20);

    let err = expect_err(
        PageParams {
            page: Some(0),
            per_page: None,
        }
        .resolve(),
        "expected validation error",
    );
    assert_eq!(field_of(&err, "page"), "minimal 1");

    for invalid in [0, 201] {
        let err = expect_err(
            PageParams {
                page: None,
                per_page: Some(invalid),
            }
            .resolve(),
            "expected validation error",
        );
        assert_eq!(err.code, Code::Validation);
        assert_eq!(field_of(&err, "per_page"), "harus 1..200");
    }
    assert!(
        PageParams {
            page: None,
            per_page: Some(200)
        }
        .resolve()
        .is_ok()
    );
}

#[test]
fn limit_params_default_and_bounds() {
    assert_eq!(LimitParams { limit: None }.resolve(50).unwrap(), 50);
    assert_eq!(LimitParams { limit: None }.resolve(25).unwrap(), 25);
    assert_eq!(LimitParams { limit: Some(1) }.resolve(50).unwrap(), 1);
    assert_eq!(LimitParams { limit: Some(50) }.resolve(50).unwrap(), 50);

    for invalid in [0, 51] {
        let err = expect_err(
            LimitParams {
                limit: Some(invalid),
            }
            .resolve(50),
            "expected validation error",
        );
        assert_eq!(err.code, Code::Validation);
        assert_eq!(field_of(&err, "limit"), "harus 1..50");
    }
}

#[test]
fn credit_query_deserializes_q_and_limit() {
    let query: CreditQuery = serde_json::from_value(json!({"q": " 12 ", "limit": 10})).unwrap();
    assert_eq!(query.q.as_deref(), Some(" 12 "));
    assert_eq!(query.limit, Some(10));

    let query: CreditQuery = serde_json::from_value(json!({})).unwrap();
    assert!(query.q.is_none());
    assert!(query.limit.is_none());
}

// ---------------------------------------------------------------------------
// HTTP seam: authentication, roles, list defaults, validation errors
// ---------------------------------------------------------------------------

#[tokio::test]
async fn debitur_routes_reject_anonymous_requests() {
    let app = lazy_app();
    let requests = [
        (Method::GET, "/api/v1/debitur"),
        (Method::GET, "/api/v1/debitur/3303160707740000"),
        (Method::POST, "/api/v1/debitur"),
        (Method::GET, "/api/v1/debitur/3303160707740000/pasangan"),
        (Method::GET, "/api/v1/debitur/3303160707740000/kredit"),
    ];
    for (method, uri) in requests {
        let reply = send(&app, json_request(method, uri, None, None, None)).await;
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED, "{uri}");
        assert_eq!(reply.error_code(), Some("UNAUTHORIZED"), "{uri}");
    }
}

#[tokio::test]
async fn list_debtor_returns_empty_page_without_query() {
    let app = lazy_app();
    let reply = get_as(&app, "/api/v1/debitur", &token("AO")).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.json()["items"], json!([]));
    assert_eq!(reply.json()["total"], json!(0));
    assert_eq!(reply.json()["page"], json!(1));
    assert_eq!(reply.json()["per_page"], json!(25));
}

#[tokio::test]
async fn list_debtor_select2_returns_empty_array_without_query() {
    let app = lazy_app();
    let reply = get_as(&app, "/api/v1/debitur?format=select2", &token("AO")).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.json(), &json!([]));
}

#[tokio::test]
async fn list_debtor_treats_short_and_blank_queries_as_empty() {
    let app = lazy_app();
    let token = token("AO");
    for uri in [
        "/api/v1/debitur?q=a",
        "/api/v1/debitur?q=%20%20",
        "/api/v1/debitur?q=&format=select2",
    ] {
        let reply = get_as(&app, uri, &token).await;
        assert_eq!(reply.status, StatusCode::OK, "{uri}");
    }
}

#[tokio::test]
async fn list_debtor_rejects_page_below_one() {
    let app = lazy_app();
    let reply = get_as(&app, "/api/v1/debitur?page=0", &token("AO")).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(reply.error_code(), Some("VALIDATION_ERROR"));
    assert_eq!(field_error(&reply, "page"), "minimal 1");
}

#[tokio::test]
async fn list_debtor_rejects_per_page_outside_bounds() {
    let app = lazy_app();
    let token = token("AO");
    for per_page in [0, 201] {
        let uri = format!("/api/v1/debitur?per_page={per_page}");
        let reply = get_as(&app, &uri, &token).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(field_error(&reply, "per_page"), "harus 1..200");
    }
}

#[tokio::test]
async fn list_debtor_paginates_empty_result() {
    let app = lazy_app();
    let reply = get_as(&app, "/api/v1/debitur?q=a&page=2&per_page=10", &token("AO")).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.json()["items"], json!([]));
    assert_eq!(reply.json()["page"], json!(2));
    assert_eq!(reply.json()["per_page"], json!(10));
}

#[tokio::test]
async fn get_debtor_rejects_invalid_cif_before_database() {
    let app = lazy_app();
    let token = token("AO");
    for cif in ["123", "330316070774000a", "33031607077400000"] {
        let uri = format!("/api/v1/debitur/{cif}");
        let reply = get_as(&app, &uri, &token).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(field_error(&reply, "cif"), "harus 16 digit");
    }
}

#[tokio::test]
async fn create_debtor_rejects_role_outside_admin_ao() {
    let app = lazy_app();
    let reply = post_as(&app, "/api/v1/debitur", debtor_body(), &token("ANALIS")).await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(reply.error_code(), Some("FORBIDDEN"));
}

#[tokio::test]
async fn create_debtor_requires_cif() {
    let app = lazy_app();
    let body = without(debtor_body().as_object().unwrap().clone(), "cif");
    let reply = post_as(&app, "/api/v1/debitur", json!(body), &token("AO")).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(field_error(&reply, "cif"), "wajib diisi");
}

#[tokio::test]
async fn create_debtor_rejects_non_sixteen_digit_cif() {
    let app = lazy_app();
    let mut body = debtor_body();
    body["cif"] = json!("123");
    let reply = post_as(&app, "/api/v1/debitur", body, &token("AO")).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(field_error(&reply, "cif"), "harus 16 digit");
}

#[tokio::test]
async fn create_debtor_requires_mandatory_fields() {
    let app = lazy_app();
    let token = token("AO");
    for key in ["hobi", "nama_ibu_kandung", "pisah_harta"] {
        let body = without(debtor_body().as_object().unwrap().clone(), key);
        let reply = post_as(&app, "/api/v1/debitur", json!(body), &token).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{key}");
        assert_eq!(field_error(&reply, key), "wajib diisi", "{key}");
    }

    let mut body = debtor_body();
    body["hobi"] = Value::Null;
    let reply = post_as(&app, "/api/v1/debitur", body, &token).await;
    assert_eq!(field_error(&reply, "hobi"), "wajib diisi");
}

#[tokio::test]
async fn create_debtor_validates_gender() {
    let app = lazy_app();
    let mut body = debtor_body();
    body["jenis_kelamin"] = json!("x");
    let reply = post_as(&app, "/api/v1/debitur", body, &token("AO")).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(field_error(&reply, "jenis_kelamin"), "harus l atau p");
}

#[tokio::test]
async fn create_debtor_validates_rt_and_rw() {
    let app = lazy_app();
    let token = token("AO");
    for (key, value) in [("rt", "05"), ("rw", "1234")] {
        let mut body = debtor_body();
        body[key] = json!(value);
        let reply = post_as(&app, "/api/v1/debitur", body, &token).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{key}");
        assert_eq!(field_error(&reply, key), "harus tepat 3 digit", "{key}");
    }
}

#[tokio::test]
async fn create_debtor_validates_kode_pos() {
    let app = lazy_app();
    let mut body = debtor_body();
    body["kode_pos"] = json!("1234");
    let reply = post_as(&app, "/api/v1/debitur", body, &token("AO")).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(field_error(&reply, "kode_pos"), "harus 5 digit");
}

#[tokio::test]
async fn create_debtor_validates_email() {
    let app = lazy_app();
    let mut body = debtor_body();
    body["email"] = json!("budi.example.com");
    let reply = post_as(&app, "/api/v1/debitur", body, &token("AO")).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(field_error(&reply, "email"), "format salah");
}

#[tokio::test]
async fn create_debtor_validates_coordinates() {
    let app = lazy_app();
    let token = token("AO");

    let mut body = debtor_body();
    body["latitude"] = json!(91);
    let reply = post_as(&app, "/api/v1/debitur", body, &token).await;
    assert_eq!(field_error(&reply, "latitude"), "harus -90..90");

    let mut body = debtor_body();
    body["longitude"] = json!(-181);
    let reply = post_as(&app, "/api/v1/debitur", body, &token).await;
    assert_eq!(field_error(&reply, "longitude"), "harus -180..180");
}

#[tokio::test]
async fn create_debtor_validates_sumber_penghasilan() {
    let app = lazy_app();
    let mut body = debtor_body();
    body["sumber_penghasilan"] = json!("11");
    let reply = post_as(&app, "/api/v1/debitur", body, &token("AO")).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        field_error(&reply, "sumber_penghasilan"),
        "harus 10 atau 22"
    );
}

#[tokio::test]
async fn create_debtor_validates_pisah_harta() {
    let app = lazy_app();
    let mut body = debtor_body();
    body["pisah_harta"] = json!("x");
    let reply = post_as(&app, "/api/v1/debitur", body, &token("AO")).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(field_error(&reply, "pisah_harta"), "harus y atau n");
}

#[tokio::test]
async fn create_debtor_rejects_future_birth_date() {
    let app = lazy_app();
    let mut body = debtor_body();
    body["tanggal_lahir"] = json!("2999-01-01");
    let reply = post_as(&app, "/api/v1/debitur", body, &token("AO")).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        field_error(&reply, "tanggal_lahir"),
        "tidak boleh masa depan"
    );
}

#[tokio::test]
async fn create_debtor_requires_gelar_for_higher_education() {
    let app = lazy_app();
    let mut body = debtor_body();
    body["pendidikan"] = json!("6");
    let reply = post_as(&app, "/api/v1/debitur", body, &token("AO")).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        field_error(&reply, "gelar"),
        "wajib diisi bila pendidikan > 5"
    );
}

#[tokio::test]
async fn create_debtor_rejects_negative_counts() {
    let app = lazy_app();
    let token = token("AO");
    for key in ["tahun_tinggal", "lama_bekerja_tahun", "jumlah_anak"] {
        let mut body = debtor_body();
        body[key] = json!("-1");
        let reply = post_as(&app, "/api/v1/debitur", body, &token).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{key}");
        assert_eq!(field_error(&reply, key), "tidak boleh negatif", "{key}");
    }
}

#[tokio::test]
async fn create_debtor_enforces_name_length() {
    let app = lazy_app();
    let mut body = debtor_body();
    body["nama_lengkap"] = json!("a".repeat(201));
    let reply = post_as(&app, "/api/v1/debitur", body, &token("AO")).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(field_error(&reply, "nama_lengkap"), "maksimal 200 karakter");
}

#[tokio::test]
async fn create_spouse_validates_pasangan_cif() {
    let app = lazy_app();
    let token = token("AO");
    let uri = format!("/api/v1/debitur/{DEBTOR_CIF}/pasangan");

    let invalid = with(spouse_map(), "pasangan_cif", json!("123"));
    let reply = post_as(&app, &uri, json!(invalid), &token).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(field_error(&reply, "pasangan_cif"), "harus 16 digit");

    let missing = without(spouse_map(), "pasangan_cif");
    let reply = post_as(&app, &uri, json!(missing), &token).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(field_error(&reply, "pasangan_cif"), "wajib diisi");
}

#[tokio::test]
async fn create_spouse_validates_relation_fields() {
    let app = lazy_app();
    let token = token("AO");
    let uri = format!("/api/v1/debitur/{DEBTOR_CIF}/pasangan");

    let cases = [
        (
            "tanggal_lahir",
            json!("2999-01-01"),
            "tidak boleh masa depan",
        ),
        ("status_pasangan", json!("3"), "harus 1 atau 2"),
        ("rt", json!("12"), "harus tepat 3 digit"),
        ("rw", json!("1234"), "harus tepat 3 digit"),
    ];
    for (key, value, expected) in cases {
        let body = with(spouse_map(), key, value);
        let reply = post_as(&app, &uri, json!(body), &token).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{key}");
        assert_eq!(field_error(&reply, key), expected, "{key}");
    }
}

#[tokio::test]
async fn create_spouse_rejects_self_relation() {
    let app = lazy_app();
    let body = with(spouse_map(), "pasangan_cif", json!(DEBTOR_CIF));
    let uri = format!("/api/v1/debitur/{DEBTOR_CIF}/pasangan");
    let reply = post_as(&app, &uri, json!(body), &token("AO")).await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(reply.error_code(), Some("UNPROCESSABLE"));
    assert_eq!(
        field_error(&reply, "pasangan_cif"),
        "tidak boleh sama dengan cif"
    );
}

#[tokio::test]
async fn update_spouse_requires_path_cif_match() {
    let app = lazy_app();
    let body = with(spouse_map(), "pasangan_cif", json!("3303160707740002"));
    let uri = format!("/api/v1/debitur/{DEBTOR_CIF}/pasangan/{SPOUSE_CIF}");
    let reply = put_as(&app, &uri, json!(body), &token("AO")).await;
    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(reply.error_code(), Some("UNPROCESSABLE"));
    assert_eq!(
        field_error(&reply, "pasangan_cif"),
        "harus sama dengan path"
    );
}

#[tokio::test]
async fn debtor_credits_rejects_invalid_debitur_id() {
    let app = lazy_app();
    let reply = get_as(&app, "/api/v1/debitur/abc/kredit", &token("AO")).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(reply.error_code(), Some("VALIDATION_ERROR"));
    assert_eq!(field_error(&reply, "id_debitur"), "harus 16 digit");
}
