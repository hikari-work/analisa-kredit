//! Foto module tests: pure helpers, DTO mapping, multipart parsing, and the
//! auth/validation gates that run before any database or S3 access.
//!
//! Everything here is deterministic: no Postgres, S3, network, sleeps, or
//! wall-clock reads.

#[allow(unused_assignments)] // frozen shared harness carries this rustc warning
mod common;

use axum::body::Body;
use axum::extract::{FromRequest, Multipart};
use axum::http::{Request, StatusCode, header};
use chrono::{DateTime, TimeZone, Utc};
use serde_json::{Value, json};
use uuid::Uuid;

use analisa_kredit::error::Code;
use analisa_kredit::modules::auth::{AUD, AuthUser, Claims, ISS};
use analisa_kredit::modules::photo::{
    ConclusionBody, ConclusionResponse, FileKind, Group, GroupQuery, ListQuery, PatchBody,
    PhotoRow, SummaryRow, UploadParts, can_write, check_filters, check_shape, collateral_group,
    group_response, is_category, is_entity, normalize_group, page_of, read_multipart, required,
    sniff,
};
use common::TEST_JWT_SECRET;

const BOUNDARY: &str = "foto-test-boundary";
const CIF: &str = "3303160707740000";
const CREDIT_ID: &str = "990020260715165802";
const AGUNAN_ID: &str = "AGN-990020260715165802-001";
const CREATED_BY: Uuid = Uuid::from_u128(7);

fn fixed_time() -> DateTime<Utc> {
    Utc.with_ymd_and_hms(2026, 7, 15, 10, 11, 30)
        .single()
        .expect("fixed timestamp")
}

fn group(
    entitas: &str,
    entitas_id: &str,
    kategori: &str,
    jenis_usaha: Option<i16>,
    id_kredit: Option<&str>,
) -> Group {
    Group {
        entitas: entitas.into(),
        entitas_id: entitas_id.into(),
        kategori: kategori.into(),
        jenis_usaha,
        id_kredit: id_kredit.map(str::to_owned),
    }
}

fn user(role: &str, id: Uuid) -> AuthUser {
    AuthUser {
        id,
        username: "tester".into(),
        role: role.into(),
        kode_kantor: "1075".into(),
        kode_wilayah: None,
        must_change_password: false,
    }
}

fn sample_row() -> PhotoRow {
    PhotoRow {
        id: 42,
        entitas: "DEBITUR".into(),
        entitas_id: CIF.into(),
        kategori: "RUMAH".into(),
        jenis_usaha: None,
        id_kredit: None,
        mime: "image/jpeg".into(),
        size_bytes: 1234,
        keterangan: "Foto rumah".into(),
        kesimpulan: None,
        lokasi: None,
        latitude: None,
        longitude: None,
        urutan: 1,
        created_by: CREATED_BY,
        created_at: fixed_time(),
    }
}

// --- file sniffing and mapping -------------------------------------------------

#[test]
fn sniff_detects_jpeg_png_and_pdf_magic_bytes() {
    assert_eq!(sniff(&[0xFF, 0xD8, 0xFF, 0xE0, 0x00]), Some(FileKind::Jpeg));
    assert_eq!(
        sniff(&[0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00]),
        Some(FileKind::Png)
    );
    assert_eq!(sniff(b"%PDF-1.7"), Some(FileKind::Pdf));
}

#[test]
fn sniff_rejects_unknown_truncated_and_empty_input() {
    assert_eq!(sniff(b"GIF89a"), None);
    assert_eq!(sniff(b""), None);
    assert_eq!(sniff(&[0xFF, 0xD8]), None);
    assert_eq!(sniff(&[0x25, 0x50, 0x44, 0x46]), None);
    assert_eq!(sniff(b"plain text"), None);
}

#[test]
fn file_kind_maps_mime_and_extension() {
    assert_eq!(FileKind::Jpeg.mime(), "image/jpeg");
    assert_eq!(FileKind::Png.mime(), "image/png");
    assert_eq!(FileKind::Pdf.mime(), "application/pdf");
    assert_eq!(FileKind::Jpeg.ext(), "jpg");
    assert_eq!(FileKind::Png.ext(), "png");
    assert_eq!(FileKind::Pdf.ext(), "pdf");
}

// --- group shape and normalization --------------------------------------------

#[test]
fn check_shape_accepts_every_valid_category_combination() {
    assert!(check_shape(&group("DEBITUR", CIF, "RUMAH", None, None)).is_ok());
    assert!(check_shape(&group("DEBITUR", CIF, "USAHA", Some(1), None)).is_ok());
    assert!(check_shape(&group("DEBITUR", CIF, "USAHA", Some(10), None)).is_ok());
    assert!(check_shape(&group("KREDIT", CREDIT_ID, "SURVEI", None, Some(CREDIT_ID))).is_ok());
    assert!(
        check_shape(&group(
            "KREDIT",
            CREDIT_ID,
            "REALISASI",
            None,
            Some(CREDIT_ID)
        ))
        .is_ok()
    );
    assert!(check_shape(&group("AGUNAN", AGUNAN_ID, "AGUNAN", None, None)).is_ok());
}

#[test]
fn check_shape_rejects_each_invalid_combination_and_names_the_field() {
    let cases = [
        (group("KREDIT", CIF, "RUMAH", None, None), "entitas"),
        (group("DEBITUR", CIF, "RUMAH", Some(1), None), "jenis_usaha"),
        (
            group("DEBITUR", CIF, "RUMAH", None, Some(CREDIT_ID)),
            "id_kredit",
        ),
        (group("DEBITUR", CIF, "USAHA", None, None), "jenis_usaha"),
        (group("DEBITUR", CIF, "USAHA", Some(0), None), "jenis_usaha"),
        (
            group("DEBITUR", CIF, "USAHA", Some(11), None),
            "jenis_usaha",
        ),
        (
            group("DEBITUR", CIF, "USAHA", Some(3), Some(CREDIT_ID)),
            "id_kredit",
        ),
        (
            group("DEBITUR", CREDIT_ID, "SURVEI", None, Some(CREDIT_ID)),
            "entitas",
        ),
        (
            group("KREDIT", CREDIT_ID, "SURVEI", Some(1), Some(CREDIT_ID)),
            "jenis_usaha",
        ),
        (
            group("KREDIT", CREDIT_ID, "SURVEI", None, None),
            "id_kredit",
        ),
        (
            group("KREDIT", CREDIT_ID, "SURVEI", None, Some("999")),
            "id_kredit",
        ),
        (
            group("KREDIT", CREDIT_ID, "REALISASI", None, Some("999")),
            "id_kredit",
        ),
        (group("DEBITUR", AGUNAN_ID, "AGUNAN", None, None), "entitas"),
        (
            group("AGUNAN", AGUNAN_ID, "AGUNAN", Some(1), None),
            "jenis_usaha",
        ),
        (
            group("AGUNAN", AGUNAN_ID, "AGUNAN", None, Some(CREDIT_ID)),
            "id_kredit",
        ),
        (group("DEBITUR", CIF, "FOTO", None, None), "kategori"),
    ];
    for (g, field) in cases {
        let err = check_shape(&g).expect_err("shape must be rejected");
        assert_eq!(err.0, field, "group {g:?}");
    }
}

#[test]
fn check_shape_enforces_entitas_id_length() {
    let empty = group("DEBITUR", "", "RUMAH", None, None);
    assert_eq!(check_shape(&empty).unwrap_err().0, "entitas_id");

    let max = "9".repeat(64);
    assert!(check_shape(&group("DEBITUR", &max, "RUMAH", None, None)).is_ok());

    let too_long = "9".repeat(65);
    assert_eq!(
        check_shape(&group("DEBITUR", &too_long, "RUMAH", None, None))
            .unwrap_err()
            .0,
        "entitas_id"
    );
}

#[test]
fn normalize_group_derives_credit_id_for_survey_and_realisasi() {
    for kategori in ["SURVEI", "REALISASI"] {
        let q = GroupQuery {
            entitas: Some("KREDIT".into()),
            entitas_id: Some(CREDIT_ID.into()),
            kategori: Some(kategori.into()),
            ..Default::default()
        };
        let g = normalize_group(&q).expect("valid survey group");
        assert_eq!(g.id_kredit.as_deref(), Some(CREDIT_ID), "{kategori}");
    }
}

#[test]
fn normalize_group_trims_fields_and_keeps_a_matching_credit_id() {
    let q = GroupQuery {
        entitas: Some("  KREDIT ".into()),
        entitas_id: Some(format!("  {CREDIT_ID}  ")),
        kategori: Some(" SURVEI ".into()),
        id_kredit: Some(format!("  {CREDIT_ID}  ")),
        ..Default::default()
    };
    let g = normalize_group(&q).expect("trimmed group");
    assert_eq!(g.entitas, "KREDIT");
    assert_eq!(g.entitas_id, CREDIT_ID);
    assert_eq!(g.kategori, "SURVEI");
    assert_eq!(g.id_kredit.as_deref(), Some(CREDIT_ID));
}

#[test]
fn normalize_group_rejects_a_mismatched_credit_id() {
    let q = GroupQuery {
        entitas: Some("KREDIT".into()),
        entitas_id: Some(CREDIT_ID.into()),
        kategori: Some("SURVEI".into()),
        id_kredit: Some("990020261020221248".into()),
        ..Default::default()
    };
    let err = normalize_group(&q).unwrap_err();
    assert_eq!(err.code, Code::Validation);
    assert_eq!(
        err.fields.unwrap()["id_kredit"],
        json!("harus sama dengan entitas_id")
    );
}

#[test]
fn normalize_group_requires_the_three_group_keys() {
    let missing_entitas = GroupQuery {
        entitas_id: Some(CIF.into()),
        kategori: Some("RUMAH".into()),
        ..Default::default()
    };
    let err = normalize_group(&missing_entitas).unwrap_err();
    assert_eq!(err.fields.unwrap()["entitas"], json!("wajib diisi"));

    let blank_entitas_id = GroupQuery {
        entitas: Some("DEBITUR".into()),
        entitas_id: Some("   ".into()),
        kategori: Some("RUMAH".into()),
        ..Default::default()
    };
    let err = normalize_group(&blank_entitas_id).unwrap_err();
    assert_eq!(err.fields.unwrap()["entitas_id"], json!("wajib diisi"));

    let missing_kategori = GroupQuery {
        entitas: Some("DEBITUR".into()),
        entitas_id: Some(CIF.into()),
        ..Default::default()
    };
    let err = normalize_group(&missing_kategori).unwrap_err();
    assert_eq!(err.fields.unwrap()["kategori"], json!("wajib diisi"));
}

// --- required, allowlists, filters --------------------------------------------

#[test]
fn required_trims_and_rejects_blank_values() {
    assert_eq!(required(Some("  x ".into()), "keterangan").unwrap(), "x");

    for value in [None, Some(String::new()), Some("   ".to_string())] {
        let err = required(value, "keterangan").unwrap_err();
        assert_eq!(err.code, Code::Validation);
        assert_eq!(err.fields.unwrap()["keterangan"], json!("wajib diisi"));
    }
}

#[test]
fn entity_and_category_allowlists_are_exact() {
    for entity in ["DEBITUR", "KREDIT", "AGUNAN"] {
        assert!(is_entity(entity), "{entity}");
    }
    assert!(!is_entity("debitur"));
    assert!(!is_entity("PENJAMIN"));

    for kategori in ["RUMAH", "USAHA", "SURVEI", "REALISASI", "AGUNAN"] {
        assert!(is_category(kategori), "{kategori}");
    }
    assert!(!is_category("FOTO"));
    assert!(!is_category(""));
}

#[test]
fn check_filters_accepts_empty_and_fully_specified_filters() {
    assert!(check_filters(&GroupQuery::default()).is_ok());
    assert!(
        check_filters(&GroupQuery {
            entitas: Some("DEBITUR".into()),
            entitas_id: Some(CIF.into()),
            kategori: Some("USAHA".into()),
            jenis_usaha: Some(10),
            id_kredit: None,
        })
        .is_ok()
    );
    assert!(
        check_filters(&GroupQuery {
            entitas: Some("KREDIT".into()),
            entitas_id: Some(CREDIT_ID.into()),
            kategori: Some("SURVEI".into()),
            jenis_usaha: None,
            id_kredit: Some(CREDIT_ID.into()),
        })
        .is_ok()
    );
}

#[test]
fn check_filters_rejects_unknown_entity_and_category() {
    let err = check_filters(&GroupQuery {
        entitas: Some("PENJAMIN".into()),
        ..Default::default()
    })
    .unwrap_err();
    assert_eq!(err.fields.unwrap()["entitas"], json!("tidak valid"));

    let err = check_filters(&GroupQuery {
        kategori: Some("FOTO".into()),
        entitas_id: Some("1".into()),
        ..Default::default()
    })
    .unwrap_err();
    assert_eq!(err.fields.unwrap()["kategori"], json!("tidak valid"));
}

#[test]
fn check_filters_requires_entitas_id_when_category_is_set() {
    let err = check_filters(&GroupQuery {
        kategori: Some("RUMAH".into()),
        ..Default::default()
    })
    .unwrap_err();
    assert_eq!(err.fields.unwrap()["entitas_id"], json!("wajib diisi"));

    let err = check_filters(&GroupQuery {
        kategori: Some("RUMAH".into()),
        entitas_id: Some("   ".into()),
        ..Default::default()
    })
    .unwrap_err();
    assert_eq!(err.fields.unwrap()["entitas_id"], json!("wajib diisi"));
}

#[test]
fn check_filters_validates_jenis_usaha_and_id_kredit() {
    for n in [0, 11] {
        let err = check_filters(&GroupQuery {
            kategori: Some("USAHA".into()),
            entitas_id: Some(CIF.into()),
            jenis_usaha: Some(n),
            ..Default::default()
        })
        .unwrap_err();
        assert_eq!(err.fields.unwrap()["jenis_usaha"], json!("harus 1..10"));
    }

    let err = check_filters(&GroupQuery {
        kategori: Some("RUMAH".into()),
        entitas_id: Some(CIF.into()),
        jenis_usaha: Some(3),
        ..Default::default()
    })
    .unwrap_err();
    assert_eq!(
        err.fields.unwrap()["jenis_usaha"],
        json!("hanya untuk USAHA")
    );

    let err = check_filters(&GroupQuery {
        id_kredit: Some("   ".into()),
        ..Default::default()
    })
    .unwrap_err();
    assert_eq!(err.fields.unwrap()["id_kredit"], json!("tidak valid"));
}

#[test]
fn list_query_filters_copies_group_fields() {
    let q: ListQuery = serde_json::from_value(json!({
        "entitas": "DEBITUR",
        "entitas_id": CIF,
        "kategori": "USAHA",
        "jenis_usaha": 4,
        "id_kredit": null,
        "page": 2,
        "per_page": 50
    }))
    .expect("list query deserializes");

    let f = q.filters();
    assert_eq!(f.entitas.as_deref(), Some("DEBITUR"));
    assert_eq!(f.entitas_id.as_deref(), Some(CIF));
    assert_eq!(f.kategori.as_deref(), Some("USAHA"));
    assert_eq!(f.jenis_usaha, Some(4));
    assert_eq!(f.id_kredit, None);
}

// --- pagination and ownership -------------------------------------------------

#[test]
fn page_of_defaults_and_computes_offset() {
    let p = page_of(None, None).expect("default page");
    assert_eq!((p.page, p.per_page, p.offset), (1, 25, 0));

    let p = page_of(Some(3), Some(10)).expect("explicit page");
    assert_eq!((p.page, p.per_page, p.offset), (3, 10, 20));

    let p = page_of(Some(1), Some(100)).expect("upper bound");
    assert_eq!((p.page, p.per_page, p.offset), (1, 100, 0));
}

#[test]
fn page_of_rejects_out_of_range_values() {
    let err = page_of(Some(0), None).err().expect("page 0 is rejected");
    assert_eq!(err.fields.unwrap()["page"], json!("minimal 1"));
    let err = page_of(Some(-1), None)
        .err()
        .expect("negative page is rejected");
    assert_eq!(err.fields.unwrap()["page"], json!("minimal 1"));

    for per_page in [0, -1, 101] {
        let err = page_of(None, Some(per_page))
            .err()
            .expect("per_page out of range is rejected");
        assert_eq!(err.fields.unwrap()["per_page"], json!("harus 1..100"));
    }
}

#[test]
fn can_write_allows_write_roles_and_the_creator_only() {
    let owner = Uuid::from_u128(7);
    let other = Uuid::from_u128(8);

    for role in ["ADMIN", "AO", "ANALIS"] {
        assert!(can_write(&user(role, other), owner), "{role}");
    }
    assert!(can_write(&user("KOMITE", owner), owner));
    assert!(!can_write(&user("KOMITE", other), owner));
    assert!(!can_write(&user("AUDITOR", other), owner));
}

#[test]
fn collateral_group_builds_an_agunan_group_that_passes_shape_checks() {
    let g = collateral_group(AGUNAN_ID.into());
    assert_eq!(g.entitas, "AGUNAN");
    assert_eq!(g.entitas_id, AGUNAN_ID);
    assert_eq!(g.kategori, "AGUNAN");
    assert!(g.jenis_usaha.is_none());
    assert!(g.id_kredit.is_none());
    assert!(check_shape(&g).is_ok());
}

// --- DTO mapping --------------------------------------------------------------

#[test]
fn photo_row_into_item_builds_the_download_url_and_copies_metadata() {
    let item = sample_row().into_item();
    assert_eq!(item.id, 42);
    assert_eq!(item.url, "/api/v1/foto/42/file");
    assert_eq!(item.entitas, "DEBITUR");
    assert_eq!(item.entitas_id, CIF);
    assert_eq!(item.kategori, "RUMAH");
    assert_eq!(item.mime, "image/jpeg");
    assert_eq!(item.size_bytes, 1234);
    assert_eq!(item.keterangan, "Foto rumah");
    assert_eq!(item.urutan, 1);
    assert_eq!(item.created_by, CREATED_BY);
    assert_eq!(item.created_at, fixed_time());
}

#[test]
fn photo_item_serializes_expected_json_fields() {
    let v = serde_json::to_value(sample_row().into_item()).expect("serialize item");
    assert_eq!(v["url"], json!("/api/v1/foto/42/file"));
    assert_eq!(v["id"], json!(42));
    assert_eq!(v["jenis_usaha"], Value::Null);
    assert_eq!(v["id_kredit"], Value::Null);
    assert_eq!(v["latitude"], Value::Null);
    assert_eq!(
        v["created_by"],
        json!("00000000-0000-0000-0000-000000000007")
    );
    let created_at = v["created_at"].as_str().expect("created_at is a string");
    assert!(
        created_at.starts_with("2026-07-15T10:11:30"),
        "{created_at}"
    );
}

#[test]
fn conclusion_response_serializes_group_metadata() {
    let response = ConclusionResponse {
        entitas: "DEBITUR".into(),
        entitas_id: CIF.into(),
        kategori: "USAHA".into(),
        jenis_usaha: Some(3),
        id_kredit: None,
        kesimpulan: Some("Usaha berjalan lancar".into()),
        lokasi: Some("Desa Pengadegan".into()),
        latitude: Some(-7.38),
        longitude: Some(109.41),
        jumlah_foto: 6,
    };
    let v = serde_json::to_value(response).expect("serialize conclusion");
    assert_eq!(v["jenis_usaha"], json!(3));
    assert_eq!(v["id_kredit"], Value::Null);
    assert_eq!(v["jumlah_foto"], json!(6));
    assert_eq!(v["latitude"], json!(-7.38));
}

#[test]
fn patch_body_accepts_only_keterangan() {
    let patch: PatchBody =
        serde_json::from_value(json!({"keterangan": "Tampak depan"})).expect("valid patch");
    assert_eq!(patch.keterangan.as_deref(), Some("Tampak depan"));

    let empty: PatchBody = serde_json::from_value(json!({})).expect("empty patch");
    assert!(empty.keterangan.is_none());

    assert!(
        serde_json::from_value::<PatchBody>(json!({
            "keterangan": "x",
            "lokasi": "somewhere"
        }))
        .is_err()
    );
}

#[test]
fn conclusion_body_deserializes_optional_group_fields() {
    let body: ConclusionBody = serde_json::from_value(json!({
        "kesimpulan": "ok",
        "lokasi": "Desa Pengadegan",
        "latitude": -7.38,
        "longitude": 109.41
    }))
    .expect("valid conclusion body");
    assert_eq!(body.kesimpulan.as_deref(), Some("ok"));
    assert_eq!(body.lokasi.as_deref(), Some("Desa Pengadegan"));
    assert_eq!(body.latitude, Some(-7.38));
    assert_eq!(body.longitude, Some(109.41));

    let empty: ConclusionBody = serde_json::from_value(json!({})).expect("empty body");
    assert!(empty.kesimpulan.is_none());
    assert!(empty.lokasi.is_none());
    assert!(empty.latitude.is_none());
    assert!(empty.longitude.is_none());
}

#[test]
fn group_response_copies_group_identity_and_summary() {
    let g = group("KREDIT", CREDIT_ID, "SURVEI", None, Some(CREDIT_ID));
    let summary = SummaryRow {
        jumlah_foto: 2,
        kesimpulan: Some("Kondisi baik".into()),
        lokasi: None,
        latitude: None,
        longitude: None,
    };

    let response = group_response(&g, summary);
    assert_eq!(response.entitas, "KREDIT");
    assert_eq!(response.entitas_id, CREDIT_ID);
    assert_eq!(response.kategori, "SURVEI");
    assert_eq!(response.jenis_usaha, None);
    assert_eq!(response.id_kredit.as_deref(), Some(CREDIT_ID));
    assert_eq!(response.kesimpulan.as_deref(), Some("Kondisi baik"));
    assert_eq!(response.lokasi, None);
    assert_eq!(response.jumlah_foto, 2);
}

// --- multipart parsing --------------------------------------------------------

fn multipart_request(body: Vec<u8>) -> Request<Body> {
    Request::builder()
        .method("POST")
        .uri("/api/v1/foto")
        .header(
            header::CONTENT_TYPE,
            format!("multipart/form-data; boundary={BOUNDARY}"),
        )
        .body(Body::from(body))
        .expect("multipart request")
}

async fn parse_parts(body: Vec<u8>) -> UploadParts {
    let request = multipart_request(body);
    let multipart = Multipart::from_request(request, &())
        .await
        .unwrap_or_else(|_| panic!("valid multipart body"));
    read_multipart(multipart).await.expect("multipart parts")
}

#[tokio::test]
async fn read_multipart_extracts_file_bytes_and_description() {
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; \
             filename=\"foto.jpg\"\r\nContent-Type: image/jpeg\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(&[0xFF, 0xD8, 0xFF, 0x00]);
    body.extend_from_slice(
        format!(
            "\r\n--{BOUNDARY}\r\nContent-Disposition: form-data; \
             name=\"keterangan\"\r\n\r\nFoto rumah\r\n--{BOUNDARY}--\r\n"
        )
        .as_bytes(),
    );

    let parts = parse_parts(body).await;
    assert_eq!(
        parts.file.as_deref(),
        Some([0xFF_u8, 0xD8, 0xFF, 0x00].as_slice())
    );
    assert_eq!(parts.keterangan.as_deref(), Some("Foto rumah"));
}

#[tokio::test]
async fn read_multipart_leaves_absent_fields_none() {
    let body = format!(
        "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"keterangan\"\r\n\r\n\
         Hanya teks\r\n--{BOUNDARY}--\r\n"
    );

    let parts = parse_parts(body.into_bytes()).await;
    assert!(parts.file.is_none());
    assert_eq!(parts.keterangan.as_deref(), Some("Hanya teks"));
}

#[tokio::test]
async fn read_multipart_ignores_unknown_fields() {
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"lain\"\r\n\r\n\
             diabaikan\r\n--{BOUNDARY}\r\nContent-Disposition: form-data; \
             name=\"file\"; filename=\"f.pdf\"\r\nContent-Type: application/pdf\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(b"%PDF-1.7");
    body.extend_from_slice(format!("\r\n--{BOUNDARY}--\r\n").as_bytes());

    let parts = parse_parts(body).await;
    assert_eq!(parts.file.as_deref(), Some(b"%PDF-1.7".as_slice()));
    assert!(parts.keterangan.is_none());
}

// --- auth and pre-storage validation through the router -----------------------

fn token(role: &str, exp: i64) -> String {
    let claims = Claims {
        iss: ISS.into(),
        aud: AUD.into(),
        sub: Uuid::nil().to_string(),
        role: role.into(),
        kode_kantor: "1075".into(),
        kode_wilayah: None,
        username: "tester".into(),
        must_change_password: false,
        jti: "00000000-0000-0000-0000-000000000001".into(),
        iat: 1_700_000_000,
        exp,
    };
    jsonwebtoken::encode(
        &jsonwebtoken::Header::new(jsonwebtoken::Algorithm::HS256),
        &claims,
        &jsonwebtoken::EncodingKey::from_secret(TEST_JWT_SECRET),
    )
    .expect("encode test token")
}

fn request(
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: (Option<&str>, Vec<u8>),
) -> Request<Body> {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    if let Some(content_type) = body.0 {
        builder = builder.header(header::CONTENT_TYPE, content_type);
    }
    builder.body(Body::from(body.1)).expect("request")
}

fn json_body(value: Value) -> (Option<&'static str>, Vec<u8>) {
    (
        Some("application/json"),
        serde_json::to_vec(&value).expect("serialize body"),
    )
}

fn field<'a>(reply: &'a common::Reply, name: &str) -> Option<&'a Value> {
    reply
        .json()
        .get("error")
        .and_then(|e| e.get("fields"))
        .and_then(|f| f.get(name))
}

#[tokio::test]
async fn photo_routes_require_authentication() {
    let app = common::lazy_app();
    let routes = [
        ("GET", "/api/v1/foto"),
        (
            "POST",
            "/api/v1/foto?entitas=DEBITUR&entitas_id=3303160707740000&kategori=RUMAH",
        ),
        (
            "GET",
            "/api/v1/foto/kesimpulan?entitas=DEBITUR&entitas_id=3303160707740000&kategori=RUMAH",
        ),
        (
            "PUT",
            "/api/v1/foto/kesimpulan?entitas=DEBITUR&entitas_id=3303160707740000&kategori=RUMAH",
        ),
        ("PATCH", "/api/v1/foto/1"),
        ("DELETE", "/api/v1/foto/1"),
        ("GET", "/api/v1/foto/1/file"),
        ("GET", "/api/v1/agunan/AGN-1/foto"),
        ("POST", "/api/v1/agunan/AGN-1/foto"),
    ];

    for (method, uri) in routes {
        let reply = common::send(&app, request(method, uri, None, (None, Vec::new()))).await;
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED, "{method} {uri}");
        assert_eq!(reply.error_code(), Some("UNAUTHORIZED"), "{method} {uri}");
    }
}

#[tokio::test]
async fn photo_routes_reject_expired_and_malformed_tokens() {
    let app = common::lazy_app();
    let expired = token("AO", 1_700_000_001);
    for bad in [expired.as_str(), "not-a-jwt"] {
        let reply = common::send(
            &app,
            request("GET", "/api/v1/foto", Some(bad), (None, Vec::new())),
        )
        .await;
        assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
        assert_eq!(reply.error_code(), Some("UNAUTHORIZED"));
    }
}

#[tokio::test]
async fn upload_rejects_role_without_write_access_before_storage() {
    let app = common::lazy_app();
    let token = token("KOMITE", 4_000_000_000);
    let uri = "/api/v1/foto?entitas=DEBITUR&entitas_id=3303160707740000&kategori=RUMAH";
    let mut body = Vec::new();
    body.extend_from_slice(
        format!(
            "--{BOUNDARY}\r\nContent-Disposition: form-data; name=\"file\"; \
             filename=\"foto.jpg\"\r\nContent-Type: image/jpeg\r\n\r\n"
        )
        .as_bytes(),
    );
    body.extend_from_slice(&[0xFF, 0xD8, 0xFF, 0x00]);
    body.extend_from_slice(
        format!(
            "\r\n--{BOUNDARY}\r\nContent-Disposition: form-data; \
             name=\"keterangan\"\r\n\r\nFoto\r\n--{BOUNDARY}--\r\n"
        )
        .as_bytes(),
    );
    let content_type = format!("multipart/form-data; boundary={BOUNDARY}");

    let reply = common::send(
        &app,
        request("POST", uri, Some(&token), (Some(&content_type), body)),
    )
    .await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(reply.error_code(), Some("FORBIDDEN"));
}

#[tokio::test]
async fn put_conclusion_rejects_role_without_write_access_before_storage() {
    let app = common::lazy_app();
    let token = token("KOMITE", 4_000_000_000);
    let uri = "/api/v1/foto/kesimpulan?entitas=DEBITUR&entitas_id=3303160707740000&kategori=RUMAH";

    let reply = common::send(
        &app,
        request(
            "PUT",
            uri,
            Some(&token),
            json_body(json!({"kesimpulan": "ok"})),
        ),
    )
    .await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(reply.error_code(), Some("FORBIDDEN"));
}

#[tokio::test]
async fn list_photo_rejects_invalid_filters_before_storage() {
    let app = common::lazy_app();
    let token = token("AUDITOR", 4_000_000_000);
    let cases = [
        ("/api/v1/foto?entitas=PENJAMIN", "entitas"),
        ("/api/v1/foto?kategori=RUMAH", "entitas_id"),
        (
            "/api/v1/foto?kategori=USAHA&entitas_id=3303160707740000&jenis_usaha=11",
            "jenis_usaha",
        ),
        ("/api/v1/foto?page=0", "page"),
        ("/api/v1/foto?per_page=101", "per_page"),
    ];

    for (uri, expected) in cases {
        let reply = common::send(&app, request("GET", uri, Some(&token), (None, Vec::new()))).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(reply.error_code(), Some("VALIDATION_ERROR"), "{uri}");
        assert!(field(&reply, expected).is_some(), "{uri}: {expected}");
    }
}

#[tokio::test]
async fn patch_photo_rejects_invalid_bodies_before_storage() {
    let app = common::lazy_app();
    let token = token("ADMIN", 4_000_000_000);
    let bodies = [
        json!({"keterangan": "x", "lokasi": "somewhere"}),
        json!({}),
        json!({"keterangan": "   "}),
        json!({"keterangan": "x".repeat(256)}),
    ];

    for body in bodies {
        let reply = common::send(
            &app,
            request("PATCH", "/api/v1/foto/1", Some(&token), json_body(body)),
        )
        .await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST);
        assert_eq!(reply.error_code(), Some("VALIDATION_ERROR"));
        assert!(field(&reply, "keterangan").is_some());
    }
}

#[tokio::test]
async fn put_conclusion_validates_group_fields_before_storage() {
    let app = common::lazy_app();
    let token = token("ADMIN", 4_000_000_000);
    let rumah =
        "/api/v1/foto/kesimpulan?entitas=DEBITUR&entitas_id=3303160707740000&kategori=RUMAH";
    let usaha = "/api/v1/foto/kesimpulan?entitas=DEBITUR&entitas_id=3303160707740000&kategori=USAHA&jenis_usaha=1";

    let cases = [
        (rumah, json!({"kesimpulan": "   "}), "kesimpulan"),
        (rumah, json!({"kesimpulan": "x".repeat(2001)}), "kesimpulan"),
        (usaha, json!({"kesimpulan": "ok"}), "lokasi"),
        (
            usaha,
            json!({"kesimpulan": "ok", "lokasi": "x".repeat(256)}),
            "lokasi",
        ),
        (
            rumah,
            json!({"kesimpulan": "ok", "lokasi": "Desa"}),
            "lokasi",
        ),
        (
            rumah,
            json!({"kesimpulan": "ok", "latitude": -7.38}),
            "latitude",
        ),
        (
            rumah,
            json!({"kesimpulan": "ok", "latitude": 91.0, "longitude": 0.0}),
            "latitude",
        ),
        (
            rumah,
            json!({"kesimpulan": "ok", "latitude": 0.0, "longitude": 181.0}),
            "longitude",
        ),
    ];

    for (uri, body, expected) in cases {
        let reply = common::send(&app, request("PUT", uri, Some(&token), json_body(body))).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{expected}");
        assert_eq!(reply.error_code(), Some("VALIDATION_ERROR"), "{expected}");
        assert!(field(&reply, expected).is_some(), "{expected}");
    }
}
