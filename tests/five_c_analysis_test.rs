//! Coverage for the Analisa 5C module (SPEC 07): pure helpers, DTO mapping and
//! the handler's pre-database request validation.

// The frozen shared harness has one benign dead assignment.
#[allow(unused_assignments)]
mod common;

use axum::http::{Method, StatusCode};
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde_json::{Value, json};
use uuid::Uuid;

use analisa_kredit::error::Code;
use analisa_kredit::modules::auth::{AUD, Claims, ISS};
use analisa_kredit::modules::five_c_analysis::{
    FiveCAnalysisRow, NARRATIVE_MAX, PutBody, REQUIREMENT_MAX, cif_valid, compute_total_score,
    required_cif, validate_narrative, validate_optional, validate_score,
};

const CIF: &str = "3303160707740000";

fn dec(s: &str) -> Decimal {
    s.parse().expect("decimal literal")
}

fn ts(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s)
        .expect("rfc3339 timestamp")
        .with_timezone(&Utc)
}

/// Mint a fixed-time HS256 token; no clock reads, no database.
fn access_token(role: &str) -> String {
    let claims = Claims {
        iss: ISS.into(),
        aud: AUD.into(),
        sub: Uuid::nil().to_string(),
        role: role.into(),
        kode_kantor: "1075".into(),
        kode_wilayah: None,
        username: "penguji".into(),
        must_change_password: false,
        jti: "uji".into(),
        iat: 1_700_000_000,
        exp: 4_102_444_800,
    };
    jsonwebtoken::encode(
        &jsonwebtoken::Header::new(jsonwebtoken::Algorithm::HS256),
        &claims,
        &jsonwebtoken::EncodingKey::from_secret(common::TEST_JWT_SECRET),
    )
    .expect("mint test token")
}

fn narrative_body() -> Value {
    json!({
        "profile": "Profil sintetis",
        "watak": "Watak sintetis",
        "kemampuan": "Kemampuan sintetis",
        "modal": "Modal sintetis",
        "agunan": "Agunan sintetis",
        "kondisi_keuangan": "Kondisi sintetis",
    })
}

async fn put(app: &axum::Router, token: &str, cif: &str, body: Value) -> common::Reply {
    let uri = format!("/api/v1/analisa-5c/{cif}");
    let request = common::json_request(Method::PUT, &uri, Some(body), Some(token), None);
    common::send(app, request).await
}

async fn fetch(app: &axum::Router, token: &str, cif: &str) -> common::Reply {
    let uri = format!("/api/v1/analisa-5c/{cif}");
    let request = common::json_request(Method::GET, &uri, None, Some(token), None);
    common::send(app, request).await
}

fn sample_row(skor_total: Option<Decimal>) -> FiveCAnalysisRow {
    FiveCAnalysisRow {
        cif: CIF.into(),
        id_kredit: None,
        profile: "Profil sintetis".into(),
        watak: "Watak sintetis".into(),
        kemampuan: "Kemampuan sintetis".into(),
        modal: "Modal sintetis".into(),
        agunan: "Agunan sintetis".into(),
        kondisi_keuangan: "Kondisi sintetis".into(),
        skor_watak: Some(4),
        skor_kemampuan: Some(4),
        skor_modal: Some(3),
        skor_agunan: Some(4),
        skor_kondisi: Some(3),
        skor_total,
        rekomendasi: Some("LAYAK".into()),
        syarat: None,
        catatan: None,
        created_by: Uuid::nil(),
        updated_by: Uuid::nil(),
        created_at: ts("2026-12-02T03:00:00Z"),
        updated_at: ts("2026-12-02T03:10:00Z"),
    }
}

// --- score aggregation ------------------------------------------------------

#[test]
fn total_score_weighted_matches_spec_example() {
    assert_eq!(
        compute_total_score(Some(4), Some(4), Some(3), Some(4), Some(3)),
        Some(dec("3.75"))
    );
    assert_eq!(
        compute_total_score(Some(5), Some(5), Some(5), Some(5), Some(5)),
        Some(dec("5.00"))
    );
    assert_eq!(
        compute_total_score(Some(1), Some(1), Some(1), Some(1), Some(1)),
        Some(dec("1.00"))
    );
}

#[test]
fn total_score_is_rendered_with_two_decimals() {
    let example = compute_total_score(Some(4), Some(4), Some(3), Some(4), Some(3)).unwrap();
    let maximum = compute_total_score(Some(5), Some(5), Some(5), Some(5), Some(5)).unwrap();
    assert_eq!(example.to_string(), "3.75");
    assert_eq!(maximum.to_string(), "5.00");
}

#[test]
fn total_score_requires_all_five_dimensions() {
    assert_eq!(
        compute_total_score(Some(4), None, Some(3), Some(4), Some(3)),
        None
    );
    assert_eq!(
        compute_total_score(None, Some(4), Some(3), Some(4), Some(3)),
        None
    );
    assert_eq!(
        compute_total_score(Some(4), Some(4), None, Some(4), Some(3)),
        None
    );
    assert_eq!(
        compute_total_score(Some(4), Some(4), Some(3), None, Some(3)),
        None
    );
    assert_eq!(
        compute_total_score(Some(4), Some(4), Some(3), Some(4), None),
        None
    );
    assert_eq!(compute_total_score(None, None, None, None, None), None);
}

#[test]
fn each_dimension_uses_its_decimal_weight() {
    // All ones weigh 1.00; raising one dimension isolates that weight.
    assert_eq!(
        compute_total_score(Some(5), Some(1), Some(1), Some(1), Some(1)),
        Some(dec("2.20")),
        "watak weight is 30%"
    );
    assert_eq!(
        compute_total_score(Some(1), Some(5), Some(1), Some(1), Some(1)),
        Some(dec("2.00")),
        "kemampuan weight is 25%"
    );
    assert_eq!(
        compute_total_score(Some(1), Some(1), Some(5), Some(1), Some(1)),
        Some(dec("1.60")),
        "modal weight is 15%"
    );
    assert_eq!(
        compute_total_score(Some(1), Some(1), Some(1), Some(5), Some(1)),
        Some(dec("1.80")),
        "agunan weight is 20%"
    );
    assert_eq!(
        compute_total_score(Some(1), Some(1), Some(1), Some(1), Some(5)),
        Some(dec("1.40")),
        "kondisi weight is 10%"
    );
}

// --- CIF parsing ------------------------------------------------------------

#[test]
fn cif_valid_accepts_only_sixteen_ascii_digits() {
    assert!(cif_valid("3303160707740000"));
    assert!(!cif_valid(""), "empty CIF");
    assert!(!cif_valid("330316070774000"), "15 digits");
    assert!(!cif_valid("33031607077400000"), "17 digits");
    assert!(!cif_valid("330316070774000a"), "non-digit character");
    assert!(!cif_valid(" 3303160707740000"), "leading space");
    assert!(!cif_valid("3303160707740000 "), "trailing space");
    // Eight Arabic-Indic digits are 16 bytes, so only the ASCII check rejects them.
    assert!(!cif_valid("٣٣٠٣١٦٠٧"), "non-ASCII digits");
}

#[test]
fn required_cif_reports_validation_error_with_field() {
    assert!(required_cif(CIF).is_ok());

    let err = required_cif("123").expect_err("short CIF is rejected");
    assert_eq!(err.code, Code::Validation);
    assert_eq!(err.message, "cif harus 16 digit.");
    assert_eq!(
        err.fields.as_ref().and_then(|f| f.get("cif")),
        Some(&json!("harus 16 digit"))
    );
}

// --- narrative validation ---------------------------------------------------

#[test]
fn narrative_is_trimmed_and_bounded_by_chars() {
    assert_eq!(validate_narrative(Some("  hi  "), "watak").unwrap(), "hi");
    assert!(validate_narrative(Some("   "), "watak").is_err());
    assert!(validate_narrative(None, "watak").is_err());

    let max = "a".repeat(NARRATIVE_MAX);
    assert!(validate_narrative(Some(max.as_str()), "watak").is_ok());
    let over = "a".repeat(NARRATIVE_MAX + 1);
    assert!(validate_narrative(Some(over.as_str()), "watak").is_err());
}

#[test]
fn narrative_error_carries_field_and_message() {
    let missing = validate_narrative(None, "kondisi_keuangan").expect_err("missing narrative");
    assert_eq!(missing.code, Code::Validation);
    assert_eq!(missing.message, "kondisi_keuangan wajib diisi.");
    assert_eq!(
        missing
            .fields
            .as_ref()
            .and_then(|f| f.get("kondisi_keuangan")),
        Some(&json!("wajib diisi"))
    );

    let over = "a".repeat(NARRATIVE_MAX + 1);
    let too_long = validate_narrative(Some(over.as_str()), "profile").expect_err("over max");
    assert_eq!(too_long.code, Code::Validation);
    assert_eq!(too_long.message, "profile maksimal 10000 karakter.");
    assert_eq!(
        too_long.fields.as_ref().and_then(|f| f.get("profile")),
        Some(&json!("maksimal 10000 karakter"))
    );
}

#[test]
fn narrative_length_counts_chars_not_bytes() {
    let max_multibyte = "é".repeat(NARRATIVE_MAX);
    assert!(validate_narrative(Some(max_multibyte.as_str()), "watak").is_ok());
    let over_multibyte = "é".repeat(NARRATIVE_MAX + 1);
    assert!(validate_narrative(Some(over_multibyte.as_str()), "watak").is_err());
}

// --- optional text validation ----------------------------------------------

#[test]
fn optional_text_is_trimmed_and_empty_becomes_none() {
    assert_eq!(
        validate_optional(Some("  x  ".into()), "syarat", REQUIREMENT_MAX).unwrap(),
        Some("x".to_string())
    );
    assert_eq!(
        validate_optional(Some("   ".into()), "syarat", REQUIREMENT_MAX).unwrap(),
        None
    );
    assert_eq!(
        validate_optional(None, "syarat", REQUIREMENT_MAX).unwrap(),
        None
    );
}

#[test]
fn optional_text_rejects_over_max_with_field() {
    let max = "a".repeat(REQUIREMENT_MAX);
    assert_eq!(
        validate_optional(Some(max), "syarat", REQUIREMENT_MAX).unwrap(),
        Some("a".repeat(REQUIREMENT_MAX))
    );

    let over = "a".repeat(REQUIREMENT_MAX + 1);
    let err = validate_optional(Some(over), "catatan", REQUIREMENT_MAX).expect_err("over max");
    assert_eq!(err.code, Code::Validation);
    assert_eq!(err.message, "catatan maksimal 5000 karakter.");
    assert_eq!(
        err.fields.as_ref().and_then(|f| f.get("catatan")),
        Some(&json!("maksimal 5000 karakter"))
    );
}

// --- score range validation -------------------------------------------------

#[test]
fn score_accepts_only_one_through_five_or_none() {
    for score in 1..=5 {
        assert_eq!(
            validate_score(Some(score), "skor_watak").unwrap(),
            Some(score)
        );
    }
    assert_eq!(validate_score(None, "skor_watak").unwrap(), None);
    for bad in [0, 6, -1, i16::MAX, i16::MIN] {
        assert!(
            validate_score(Some(bad), "skor_watak").is_err(),
            "score {bad} must be rejected"
        );
    }
}

#[test]
fn score_error_names_the_field() {
    let err = validate_score(Some(6), "skor_kondisi").expect_err("6 is out of range");
    assert_eq!(err.code, Code::Validation);
    assert_eq!(err.message, "skor_kondisi harus 1..5.");
    assert_eq!(
        err.fields.as_ref().and_then(|f| f.get("skor_kondisi")),
        Some(&json!("harus 1..5"))
    );
}

// --- DTO mapping ------------------------------------------------------------

#[test]
fn put_body_deserializes_all_fields() {
    let body: PutBody = serde_json::from_value(json!({
        "id_kredit": "107520260715165802",
        "profile": "Profil sintetis",
        "watak": "Watak sintetis",
        "kemampuan": "Kemampuan sintetis",
        "modal": "Modal sintetis",
        "agunan": "Agunan sintetis",
        "kondisi_keuangan": "Kondisi sintetis",
        "skor_watak": 4,
        "skor_kemampuan": 3,
        "skor_modal": 2,
        "skor_agunan": 5,
        "skor_kondisi": 1,
        "rekomendasi": "LAYAK_DENGAN_SYARAT",
        "syarat": "Syarat sintetis",
        "catatan": "Catatan sintetis"
    }))
    .expect("valid body");

    assert_eq!(body.id_kredit.as_deref(), Some("107520260715165802"));
    assert_eq!(body.kondisi_keuangan.as_deref(), Some("Kondisi sintetis"));
    assert_eq!(body.skor_watak, Some(4));
    assert_eq!(body.skor_kemampuan, Some(3));
    assert_eq!(body.skor_kondisi, Some(1));
    assert_eq!(body.rekomendasi.as_deref(), Some("LAYAK_DENGAN_SYARAT"));
    assert_eq!(body.syarat.as_deref(), Some("Syarat sintetis"));
    assert_eq!(body.catatan.as_deref(), Some("Catatan sintetis"));
}

#[test]
fn put_body_defaults_every_field_to_none() {
    let body: PutBody = serde_json::from_value(json!({})).expect("empty body");
    assert!(body.id_kredit.is_none());
    assert!(body.profile.is_none());
    assert!(body.watak.is_none());
    assert!(body.kemampuan.is_none());
    assert!(body.modal.is_none());
    assert!(body.agunan.is_none());
    assert!(body.kondisi_keuangan.is_none());
    assert!(body.skor_watak.is_none());
    assert!(body.skor_kemampuan.is_none());
    assert!(body.skor_modal.is_none());
    assert!(body.skor_agunan.is_none());
    assert!(body.skor_kondisi.is_none());
    assert!(body.rekomendasi.is_none());
    assert!(body.syarat.is_none());
    assert!(body.catatan.is_none());
}

#[test]
fn put_body_rejects_unknown_fields_including_client_score_total() {
    let Err(err) = serde_json::from_value::<PutBody>(json!({"skor_total": 3.75})) else {
        panic!("client must not be able to send skor_total");
    };
    assert!(err.to_string().contains("unknown field"), "{err}");
    assert!(serde_json::from_value::<PutBody>(json!({"foo": 1})).is_err());
}

#[test]
fn put_body_rejects_wrongly_typed_score() {
    assert!(serde_json::from_value::<PutBody>(json!({"skor_watak": "4"})).is_err());
}

#[test]
fn row_serializes_spec_field_names_and_numeric_score() {
    let row = sample_row(Some(dec("3.75")));
    let value = serde_json::to_value(&row).expect("serialize row");

    assert_eq!(value["cif"], json!(CIF));
    assert_eq!(value["id_kredit"], Value::Null);
    assert_eq!(value["kondisi_keuangan"], json!("Kondisi sintetis"));
    assert_eq!(value["skor_watak"], json!(4));
    assert!(value["skor_total"].is_number(), "{value}");
    assert_eq!(value["skor_total"], json!(3.75));
    assert_eq!(value["syarat"], Value::Null);
    assert_eq!(value["rekomendasi"], json!("LAYAK"));

    let created = value["created_at"].as_str().expect("created_at string");
    assert_eq!(
        DateTime::parse_from_rfc3339(created)
            .expect("rfc3339")
            .with_timezone(&Utc),
        ts("2026-12-02T03:00:00Z")
    );
}

#[test]
fn row_serializes_absent_total_score_as_null() {
    let value = serde_json::to_value(sample_row(None)).expect("serialize row");
    assert_eq!(value["skor_total"], Value::Null);
}

// --- handler request validation (no database reached) -----------------------

#[tokio::test]
async fn put_rejects_role_without_write_access() {
    let app = common::lazy_app();
    let token = access_token("AO");
    let reply = put(&app, &token, CIF, json!({})).await;

    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(reply.error_code(), Some("FORBIDDEN"));
    assert_eq!(
        reply.json()["error"]["message"],
        json!("Anda tidak berhak melakukan aksi ini.")
    );
}

#[tokio::test]
async fn get_rejects_malformed_cif_before_storage() {
    let app = common::lazy_app();
    let token = access_token("AUDITOR");
    let reply = fetch(&app, &token, "123").await;

    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(reply.error_code(), Some("VALIDATION_ERROR"));
    assert_eq!(
        reply.json()["error"]["message"],
        json!("cif harus 16 digit.")
    );
    assert_eq!(
        reply.json()["error"]["fields"]["cif"],
        json!("harus 16 digit")
    );
}

#[tokio::test]
async fn put_rejects_malformed_cif_before_storage() {
    let app = common::lazy_app();
    let token = access_token("ANALIS");
    let reply = put(&app, &token, "123", json!({})).await;

    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(reply.error_code(), Some("VALIDATION_ERROR"));
    assert_eq!(
        reply.json()["error"]["fields"]["cif"],
        json!("harus 16 digit")
    );
}

#[tokio::test]
async fn put_rejects_unknown_field() {
    let app = common::lazy_app();
    let token = access_token("ANALIS");
    let reply = put(&app, &token, CIF, json!({"skor_total": 3.75})).await;

    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(reply.error_code(), Some("VALIDATION_ERROR"));
    assert!(
        reply.json()["error"]["fields"]["skor_total"].is_string(),
        "{:?}",
        reply.json()
    );
}

#[tokio::test]
async fn put_requires_each_of_the_six_narratives() {
    let app = common::lazy_app();
    let token = access_token("ANALIS");

    for field in [
        "profile",
        "watak",
        "kemampuan",
        "modal",
        "agunan",
        "kondisi_keuangan",
    ] {
        let mut body = narrative_body();
        body[field] = json!("   ");
        let reply = put(&app, &token, CIF, body).await;

        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{field}");
        assert_eq!(reply.error_code(), Some("VALIDATION_ERROR"), "{field}");
        assert_eq!(
            reply.json()["error"]["fields"][field],
            json!("wajib diisi"),
            "{field}"
        );
    }
}

#[tokio::test]
async fn put_rejects_each_out_of_range_score() {
    let app = common::lazy_app();
    let token = access_token("ANALIS");

    for field in [
        "skor_watak",
        "skor_kemampuan",
        "skor_modal",
        "skor_agunan",
        "skor_kondisi",
    ] {
        let mut body = narrative_body();
        body[field] = json!(0);
        let reply = put(&app, &token, CIF, body).await;

        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{field}");
        assert_eq!(reply.error_code(), Some("VALIDATION_ERROR"), "{field}");
        assert_eq!(
            reply.json()["error"]["fields"][field],
            json!("harus 1..5"),
            "{field}"
        );
    }
}

#[tokio::test]
async fn put_rejects_unknown_recommendation() {
    let app = common::lazy_app();
    let token = access_token("ANALIS");
    let mut body = narrative_body();
    body["rekomendasi"] = json!("MUNGKIN");
    let reply = put(&app, &token, CIF, body).await;

    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(reply.error_code(), Some("VALIDATION_ERROR"));
    assert_eq!(
        reply.json()["error"]["message"],
        json!("rekomendasi tidak valid.")
    );
    assert_eq!(
        reply.json()["error"]["fields"]["rekomendasi"],
        json!("harus LAYAK, LAYAK_DENGAN_SYARAT, atau TIDAK_LAYAK")
    );
}

#[tokio::test]
async fn put_requires_requirement_for_conditional_recommendation() {
    let app = common::lazy_app();
    let token = access_token("ANALIS");
    let mut body = narrative_body();
    body["rekomendasi"] = json!("LAYAK_DENGAN_SYARAT");
    let reply = put(&app, &token, CIF, body).await;

    assert_eq!(reply.status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(reply.error_code(), Some("UNPROCESSABLE"));
    assert_eq!(
        reply.json()["error"]["message"],
        json!("Syarat wajib diisi untuk rekomendasi LAYAK_DENGAN_SYARAT.")
    );
    assert_eq!(
        reply.json()["error"]["fields"]["syarat"],
        json!("wajib diisi")
    );
}

#[tokio::test]
async fn put_rejects_oversized_requirement() {
    let app = common::lazy_app();
    let token = access_token("ANALIS");
    let mut body = narrative_body();
    body["rekomendasi"] = json!("LAYAK");
    body["syarat"] = json!("a".repeat(REQUIREMENT_MAX + 1));
    let reply = put(&app, &token, CIF, body).await;

    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(reply.error_code(), Some("VALIDATION_ERROR"));
    assert_eq!(
        reply.json()["error"]["message"],
        json!("syarat maksimal 5000 karakter.")
    );
    assert_eq!(
        reply.json()["error"]["fields"]["syarat"],
        json!("maksimal 5000 karakter")
    );
}
