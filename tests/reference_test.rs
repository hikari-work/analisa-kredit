//! Coverage for the `reference` (referensi) module: the opsi domain whitelist,
//! the shared query parse helpers, the row/DTO shapes, and the auth/validation
//! contracts of the ref routes.
//!
//! Everything is deterministic and runs without Postgres or S3. The route tests
//! stop at the `AuthUser` extractor or at a handler validation branch, so the
//! lazy pool never opens a connection.

mod common;

use std::collections::BTreeSet;

use axum::Router;
use axum::http::{Method, StatusCode, header};
use axum::response::IntoResponse;
use chrono::{DateTime, NaiveDate, Utc};
use http_body_util::BodyExt;
use serde_json::{Value, json};
use uuid::Uuid;

use analisa_kredit::error::{ApiError, Code};
use analisa_kredit::modules::auth::{UserSummary, issue_access};
use analisa_kredit::modules::reference::{
    AuditRow, Bootstrap, Cached, CollateralKindRow, DOMAINS, IdName, RefRow, ReportRow, SearchRow,
    is_domain, optional, parse_date, required,
};

/// The 12 sandi-kredit domains live in their own tables (`14` §3.4) and must
/// never leak into the closed `ref_opsi` whitelist.
const SANDI_DOMAINS: [&str; 12] = [
    "kategori_debitur",
    "jenis_kredit",
    "sifat_kredit",
    "orientasi_penggunaan",
    "jenis_suku_bunga",
    "jenis_laporan_agunan",
    "skim_akad",
    "kredit_program",
    "golongan_penjamin",
    "bmpk",
    "golongan_nasabah",
    "cara_restruk",
];

fn field_error(err: &ApiError, name: &str) -> String {
    err.fields
        .as_ref()
        .and_then(|fields| fields.get(name))
        .and_then(Value::as_str)
        .unwrap_or_else(|| panic!("missing field {name}"))
        .to_string()
}

fn access_token(role: &str) -> String {
    let user = UserSummary {
        id: Uuid::nil(),
        username: "tester".into(),
        nama: "Tester".into(),
        role: role.into(),
        kode_kantor: "1075".into(),
        kode_wilayah: None,
        must_change_password: false,
    };
    issue_access(common::TEST_JWT_SECRET, &user).expect("issue access token")
}

async fn get_as(app: &Router, uri: &str, role: &str) -> common::Reply {
    let token = access_token(role);
    common::send(
        app,
        common::json_request(Method::GET, uri, None, Some(&token), None),
    )
    .await
}

// ---------------------------------------------------------------------------
// Opsi domain whitelist
// ---------------------------------------------------------------------------

#[test]
fn domain_whitelist_is_closed() {
    assert_eq!(DOMAINS.len(), 39);
    assert!(is_domain("agama"));
    assert!(is_domain("jenis_laporan"));
    assert!(!is_domain("kategori_debitur"));
    assert!(!is_domain(""));
}

#[test]
fn every_whitelisted_domain_is_recognized_and_unique() {
    let unique: BTreeSet<&str> = DOMAINS.iter().copied().collect();
    assert_eq!(unique.len(), DOMAINS.len(), "DOMAINS contains duplicates");

    for domain in DOMAINS {
        assert!(is_domain(domain), "whitelist lookup missed {domain}");
    }
    for domain in SANDI_DOMAINS {
        assert!(
            !is_domain(domain),
            "sandi-kredit domain {domain} leaked into the ref_opsi whitelist"
        );
    }
}

#[test]
fn is_domain_is_case_sensitive_and_exact() {
    assert!(!is_domain("Agama"));
    assert!(!is_domain("AGAMA"));
    assert!(!is_domain(" agama"));
    assert!(!is_domain("agama "));
    assert!(!is_domain("jenis-laporan"));
}

// ---------------------------------------------------------------------------
// required / optional / parse_date helpers
// ---------------------------------------------------------------------------

#[test]
fn required_accepts_bps_region_codes_verbatim() {
    // BPS codes are TEXT with leading zeros and letter suffixes; no numeric cast.
    for code in ["0900", "0916", "09160p", "0916pd", "002"] {
        let got = required(Some(code.to_string()), "kode")
            .unwrap_or_else(|_| panic!("rejected valid region code {code}"));
        assert_eq!(got, code, "region code {code} was altered");
    }
    assert_eq!(
        required(Some("  0900  ".into()), "provinsi").unwrap(),
        "0900"
    );
}

#[test]
fn required_rejects_missing_or_blank() {
    for value in [None, Some(String::new()), Some("   ".into())] {
        let err = required(value, "provinsi").expect_err("blank provinsi must be rejected");
        assert_eq!(err.code, Code::Validation);
        assert_eq!(err.message, "Parameter provinsi wajib diisi.");
        assert_eq!(field_error(&err, "provinsi"), "wajib diisi");
    }
}

#[test]
fn optional_trims_and_maps_blank_to_none() {
    assert_eq!(optional(None), None);
    assert_eq!(optional(Some(String::new())), None);
    assert_eq!(optional(Some("   ".into())), None);
    assert_eq!(optional(Some("  002 ".into())), Some("002".to_string()));
    assert_eq!(
        optional(Some(" Purbalingga ".into())),
        Some("Purbalingga".to_string())
    );
}

#[test]
fn parse_date_parses_iso_dates_and_blank_as_none() {
    assert_eq!(parse_date(None, "dari").unwrap(), None);
    assert_eq!(parse_date(Some("   ".into()), "dari").unwrap(), None);
    assert_eq!(
        parse_date(Some("2026-12-04".into()), "dari").unwrap(),
        Some(NaiveDate::from_ymd_opt(2026, 12, 4).unwrap())
    );
    // Leap day is valid only in a leap year.
    assert_eq!(
        parse_date(Some("2024-02-29".into()), "sampai").unwrap(),
        Some(NaiveDate::from_ymd_opt(2024, 2, 29).unwrap())
    );
}

#[test]
fn parse_date_rejects_malformed_and_calendar_invalid() {
    for value in [
        "04-12-2026",
        "not-a-date",
        "2023-02-29",
        "2026-13-01",
        "2026-12-04T00:00:00Z",
    ] {
        let err = parse_date(Some(value.to_string()), "sampai")
            .expect_err("malformed date must be rejected");
        assert_eq!(err.code, Code::Validation, "{value}");
        assert_eq!(err.message, "Parameter sampai harus YYYY-MM-DD.");
        assert_eq!(field_error(&err, "sampai"), "format tanggal salah");
    }
}

// ---------------------------------------------------------------------------
// Row / DTO serde shapes
// ---------------------------------------------------------------------------

#[test]
fn ref_row_serializes_as_kode_nama() {
    let value = serde_json::to_value(RefRow {
        kode: "1075".into(),
        nama: "Kantor Pusat".into(),
    })
    .unwrap();
    assert_eq!(value, json!({"kode": "1075", "nama": "Kantor Pusat"}));
}

#[test]
fn id_name_serializes_as_id_nama() {
    let value = serde_json::to_value(IdName {
        id: "ao.budi".into(),
        nama: "Budi".into(),
    })
    .unwrap();
    assert_eq!(value, json!({"id": "ao.budi", "nama": "Budi"}));
}

#[test]
fn search_row_carries_jenis() {
    let value = serde_json::to_value(SearchRow {
        kode: "0916pd".into(),
        nama: "Pengadegan".into(),
        jenis: "desa".into(),
    })
    .unwrap();
    assert_eq!(
        value,
        json!({"kode": "0916pd", "nama": "Pengadegan", "jenis": "desa"})
    );
}

#[test]
fn collateral_kind_row_carries_kelompok() {
    let value = serde_json::to_value(CollateralKindRow {
        kode: "602".into(),
        nama: "Deposito".into(),
        kelompok: "DEPOSITO".into(),
    })
    .unwrap();
    assert_eq!(
        value,
        json!({"kode": "602", "nama": "Deposito", "kelompok": "DEPOSITO"})
    );
}

#[test]
fn report_row_keeps_template_key_and_page_breaks() {
    let with_template = serde_json::to_value(ReportRow {
        kode: "A01".into(),
        jenis: 1,
        nama: "Analisa".into(),
        template_key: Some("analisa.php".into()),
        page_breaks: json!([3, 7]),
    })
    .unwrap();
    assert_eq!(
        with_template,
        json!({
            "kode": "A01",
            "jenis": 1,
            "nama": "Analisa",
            "template_key": "analisa.php",
            "page_breaks": [3, 7],
        })
    );

    let without_template = serde_json::to_value(ReportRow {
        kode: "A02".into(),
        jenis: 9,
        nama: "Ujicoba".into(),
        template_key: None,
        page_breaks: json!([]),
    })
    .unwrap();
    assert!(without_template["template_key"].is_null());
    assert_eq!(without_template["page_breaks"], json!([]));
}

#[test]
fn audit_row_serializes_all_columns() {
    let created = DateTime::parse_from_rfc3339("2026-12-04T08:24:48Z")
        .unwrap()
        .with_timezone(&Utc);
    let value = serde_json::to_value(AuditRow {
        id: 7,
        aktor: "admin".into(),
        aksi: "create".into(),
        entitas: "debitur".into(),
        entitas_id: Some("3303160707740000".into()),
        perubahan: Some(json!({"nama": "lama"})),
        created_at: created,
    })
    .unwrap();

    assert_eq!(value["id"], json!(7));
    assert_eq!(value["aktor"], json!("admin"));
    assert_eq!(value["aksi"], json!("create"));
    assert_eq!(value["entitas"], json!("debitur"));
    assert_eq!(value["entitas_id"], json!("3303160707740000"));
    assert_eq!(value["perubahan"], json!({"nama": "lama"}));
    assert_eq!(value["created_at"], serde_json::to_value(created).unwrap());

    let minimal = serde_json::to_value(AuditRow {
        id: 8,
        aktor: "system".into(),
        aksi: "delete".into(),
        entitas: "debitur".into(),
        entitas_id: None,
        perubahan: None,
        created_at: created,
    })
    .unwrap();
    assert!(minimal["entitas_id"].is_null());
    assert!(minimal["perubahan"].is_null());
}

#[test]
fn bootstrap_payload_has_the_spec_sections() {
    let bootstrap = Bootstrap {
        kantor: vec![RefRow {
            kode: "1075".into(),
            nama: "Kantor Pusat".into(),
        }],
        ljk: vec![],
        sektor_ekonomi: vec![],
        lokasi_proyek: vec![],
        jenis_agunan: vec![CollateralKindRow {
            kode: "602".into(),
            nama: "Deposito".into(),
            kelompok: "DEPOSITO".into(),
        }],
        laporan: vec![],
        opsi: std::collections::BTreeMap::from([(
            "agama".to_string(),
            vec![RefRow {
                kode: "1".into(),
                nama: "Islam".into(),
            }],
        )]),
    };
    let value = serde_json::to_value(&bootstrap).unwrap();

    for key in [
        "kantor",
        "ljk",
        "sektor_ekonomi",
        "lokasi_proyek",
        "jenis_agunan",
        "laporan",
        "opsi",
    ] {
        assert!(value.get(key).is_some(), "bootstrap lost section {key}");
    }
    assert_eq!(
        value["kantor"][0],
        json!({"kode": "1075", "nama": "Kantor Pusat"})
    );
    assert_eq!(
        value["jenis_agunan"][0],
        json!({"kode": "602", "nama": "Deposito", "kelompok": "DEPOSITO"})
    );
    assert_eq!(
        value["opsi"]["agama"][0],
        json!({"kode": "1", "nama": "Islam"})
    );
}

#[tokio::test]
async fn cached_response_sets_private_no_cache_and_json_body() {
    let response = Cached(json!({"items": []})).into_response();

    assert_eq!(
        response
            .headers()
            .get(header::CACHE_CONTROL)
            .and_then(|v| v.to_str().ok()),
        Some("private, no-cache")
    );
    assert_eq!(
        response
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok()),
        Some("application/json")
    );

    let bytes = response
        .into_body()
        .collect()
        .await
        .expect("collect body")
        .to_bytes();
    let body: Value = serde_json::from_slice(&bytes).expect("json body");
    assert_eq!(body, json!({"items": []}));
}

// ---------------------------------------------------------------------------
// Route contracts: auth guard and validation branches (no DB reached)
// ---------------------------------------------------------------------------

#[tokio::test]
async fn reference_routes_are_auth_guarded() {
    let app = common::lazy_app();
    let paths = [
        "/api/v1/ref/wilayah/provinsi",
        "/api/v1/ref/wilayah/kabupaten",
        "/api/v1/ref/wilayah/kecamatan",
        "/api/v1/ref/wilayah/desa",
        "/api/v1/ref/wilayah/search",
        "/api/v1/ref/laporan",
        "/api/v1/ref/kantor",
        "/api/v1/ref/ljk",
        "/api/v1/ref/sektor-ekonomi",
        "/api/v1/ref/bootstrap",
        "/api/v1/ref/ao",
        "/api/v1/ref/unit",
        "/api/v1/audit",
        "/api/v1/ref/opsi/agama",
    ];
    for path in paths {
        let reply = common::get(&app, path).await;
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED, "{path}");
        assert_eq!(reply.error_code(), Some("UNAUTHORIZED"), "{path}");
    }
}

#[tokio::test]
async fn required_region_parameters_are_rejected_before_db() {
    let app = common::lazy_app();
    for (uri, field) in [
        ("/api/v1/ref/wilayah/kabupaten", "provinsi"),
        ("/api/v1/ref/wilayah/kabupaten?provinsi=", "provinsi"),
        ("/api/v1/ref/wilayah/kecamatan", "kabupaten"),
        ("/api/v1/ref/wilayah/desa", "kecamatan"),
    ] {
        let reply = get_as(&app, uri, "AO").await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(reply.error_code(), Some("VALIDATION_ERROR"), "{uri}");
        assert_eq!(
            reply.json()["error"]["fields"][field],
            "wajib diisi",
            "{uri}"
        );
    }
}

#[tokio::test]
async fn region_search_requires_three_characters() {
    let app = common::lazy_app();

    let short = get_as(&app, "/api/v1/ref/wilayah/search?q=ab", "AO").await;
    assert_eq!(short.status, StatusCode::BAD_REQUEST);
    assert_eq!(short.error_code(), Some("VALIDATION_ERROR"));
    assert_eq!(short.json()["error"]["fields"]["q"], "minimal 3 karakter");

    let blank = get_as(&app, "/api/v1/ref/wilayah/search?q=", "AO").await;
    assert_eq!(blank.status, StatusCode::BAD_REQUEST);
    assert_eq!(blank.json()["error"]["fields"]["q"], "wajib diisi");
}

#[tokio::test]
async fn report_jenis_must_be_one_two_or_nine() {
    let app = common::lazy_app();
    for jenis in ["3", "0", "1.4", "abc"] {
        let uri = format!("/api/v1/ref/laporan?jenis={jenis}");
        let reply = get_as(&app, &uri, "AO").await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "jenis={jenis}");
        assert_eq!(
            reply.error_code(),
            Some("VALIDATION_ERROR"),
            "jenis={jenis}"
        );
        assert_eq!(
            reply.json()["error"]["fields"]["jenis"],
            "harus 1, 2, atau 9",
            "jenis={jenis}"
        );
    }
}

#[tokio::test]
async fn unknown_opsi_domain_is_not_found() {
    let app = common::lazy_app();
    for domain in ["kategori_debitur", "AGAMA", "tidak_ada"] {
        let uri = format!("/api/v1/ref/opsi/{domain}");
        let reply = get_as(&app, &uri, "AO").await;
        assert_eq!(reply.status, StatusCode::NOT_FOUND, "{domain}");
        assert_eq!(reply.error_code(), Some("NOT_FOUND"), "{domain}");
    }
}

#[tokio::test]
async fn limit_out_of_range_is_rejected_before_db() {
    let app = common::lazy_app();
    for uri in [
        "/api/v1/ref/sektor-ekonomi?limit=0",
        "/api/v1/ref/sektor-ekonomi?limit=51",
        "/api/v1/ref/wilayah/desa?kecamatan=09160p&limit=0",
    ] {
        let reply = get_as(&app, uri, "AO").await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(reply.error_code(), Some("VALIDATION_ERROR"), "{uri}");
        assert_eq!(reply.json()["error"]["fields"]["limit"], "harus 1..50");
    }
}

#[tokio::test]
async fn audit_requires_auditor_or_admin_role() {
    let app = common::lazy_app();
    let reply = get_as(&app, "/api/v1/audit", "AO").await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(reply.error_code(), Some("FORBIDDEN"));
}

#[tokio::test]
async fn audit_rejects_malformed_date_before_db() {
    let app = common::lazy_app();
    for role in ["AUDITOR", "ADMIN"] {
        let reply = get_as(&app, "/api/v1/audit?dari=bukan-tanggal", role).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "role={role}");
        assert_eq!(reply.error_code(), Some("VALIDATION_ERROR"), "role={role}");
        assert_eq!(
            reply.json()["error"]["fields"]["dari"],
            "format tanggal salah",
            "role={role}"
        );
    }
}
