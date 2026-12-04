//! Unit and route-contract coverage for the guarantor (penjamin/pendamping)
//! module.
//!
//! Pure parsing, role gates, and DTO mappings are exercised directly. Route
//! tests only touch paths that fail before database access: authentication,
//! role denial, malformed input, and the empty-search shortcut.

// The frozen harness carries a pre-existing `unused_assignments` warning; scope
// it here so this test target can build under `-D warnings` without editing it.
#[allow(unused_assignments)]
mod common;

use axum::http::{Method, StatusCode};
use chrono::{DateTime, Utc};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use rust_decimal::Decimal;
use serde_json::{Map, Value, json};
use uuid::Uuid;

use analisa_kredit::error::{ApiError, Code};
use analisa_kredit::modules::auth::{AuthUser, Claims};
use analisa_kredit::modules::guarantor::{
    ListQuery, PendampingRow, PenjaminRow, READ_ROLES, SearchItem, SearchRow, WRITE_ROLES, bad,
    parse_pendamping, parse_penjamin, req_text, take, text, valid_cif,
};
use analisa_kredit::shared::pagination::LimitParams;

use common::{Reply, TEST_JWT_SECRET, json_request, lazy_app, send};

const CIF_A: &str = "3303160707740001";
const CIF_B: &str = "3303160707740009";
const ID_KREDIT: &str = "107520261203184712";

fn object(value: Value) -> Map<String, Value> {
    value
        .as_object()
        .expect("test body is a JSON object")
        .clone()
}

fn field_value<'a>(error: &'a ApiError, name: &str) -> Option<&'a str> {
    error.fields.as_ref()?.get(name)?.as_str()
}

fn assert_validation(error: &ApiError, field: &str, message: &str) {
    assert_eq!(error.code, Code::Validation);
    assert_eq!(error.code.name(), "VALIDATION_ERROR");
    assert_eq!(error.message, format!("{field} {message}."));
    assert_eq!(field_value(error, field), Some(message));
}

fn parse_error<T>(result: Result<T, ApiError>, message: &str) -> ApiError {
    result.err().expect(message)
}

fn token(role: &str) -> String {
    let claims = Claims {
        iss: "analisa-kredit".into(),
        aud: "analisa-kredit-spa".into(),
        sub: "00000000-0000-4000-8000-000000000001".into(),
        role: role.into(),
        kode_kantor: "1075".into(),
        kode_wilayah: None,
        username: "tester".into(),
        must_change_password: false,
        jti: "test-token".into(),
        iat: 1_735_689_600,
        exp: 4_102_444_800,
    };
    encode(
        &Header::new(Algorithm::HS256),
        &claims,
        &EncodingKey::from_secret(TEST_JWT_SECRET),
    )
    .expect("sign test token")
}

fn auth_user(role: &str, office: &str) -> AuthUser {
    AuthUser {
        id: Uuid::nil(),
        username: "tester".into(),
        role: role.into(),
        kode_kantor: office.into(),
        kode_wilayah: None,
        must_change_password: false,
    }
}

fn fixed_time() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2026-01-02T03:04:05Z")
        .expect("fixed timestamp")
        .with_timezone(&Utc)
}

fn penjamin_row() -> PenjaminRow {
    PenjaminRow {
        id_kredit: ID_KREDIT.into(),
        cif_penjamin: CIF_A.into(),
        nilai_jaminan: "1000000.00".parse().expect("decimal"),
        nama_sesuai_id: "Uji Penjamin".into(),
        alamat: Some("Jl. Uji".into()),
        rt: "005".into(),
        rw: "013".into(),
        desa: Some("Desa Uji".into()),
        kecamatan: Some("Kec Uji".into()),
        kabupaten: Some("Kab Uji".into()),
        provinsi: Some("Prov Uji".into()),
        created_at: fixed_time(),
    }
}

fn pendamping_row() -> PendampingRow {
    PendampingRow {
        debitur_cif: CIF_A.into(),
        pendamping_cif: CIF_B.into(),
        nama_sesuai_id: "Uji Pendamping".into(),
        alamat: Some("Jl. Uji".into()),
        rt: "005".into(),
        rw: "013".into(),
        desa: Some("Desa Uji".into()),
        kecamatan: Some("Kec Uji".into()),
        kabupaten: Some("Kab Uji".into()),
        provinsi: Some("Prov Uji".into()),
        created_at: fixed_time(),
    }
}

const FULL_DETAIL: &str =
    "Jl. Uji RT. 005 RW. 013 Ds. Desa Uji Kec. Kec Uji Kab. Kab Uji Prop. Prov Uji";

async fn get_request(uri: &str, token: Option<&str>) -> Reply {
    let app = lazy_app();
    send(&app, json_request(Method::GET, uri, None, token, None)).await
}

async fn send_request(
    method: Method,
    uri: &str,
    body: Option<Value>,
    token: Option<&str>,
) -> Reply {
    let app = lazy_app();
    send(&app, json_request(method, uri, body, token, None)).await
}

// --- CIF and text helpers -------------------------------------------------

#[test]
fn valid_cif_accepts_exactly_sixteen_ascii_digits() {
    assert!(valid_cif(CIF_A));
    assert!(valid_cif("0000000000000000"));
    assert!(!valid_cif("330316070774000"));
    assert!(!valid_cif("33031607077400011"));
    assert!(!valid_cif("330316070774000a"));
    assert!(!valid_cif(" 3303160707740001"));
    assert!(!valid_cif(""));

    let non_ascii_digits = "٣".repeat(8);
    assert_eq!(non_ascii_digits.len(), 16);
    assert!(!valid_cif(&non_ascii_digits));
}

#[test]
fn text_trims_strings_and_accepts_numbers() {
    assert_eq!(text(json!("  nama  "), "nama").expect("string"), "nama");
    assert_eq!(text(json!(42), "umur").expect("integer"), "42");
    assert_eq!(text(json!(3.5), "rasio").expect("float"), "3.5");
}

#[test]
fn text_rejects_values_that_are_neither_string_nor_number() {
    for value in [json!(null), json!(true), json!([1]), json!({"a": 1})] {
        let error = text(value, "nama").expect_err("must reject");
        assert_validation(&error, "nama", "harus berupa teks");
    }
}

#[test]
fn req_text_requires_a_non_blank_value() {
    assert_eq!(req_text(json!("  x "), "field").expect("trimmed"), "x");

    let error = req_text(json!("   "), "field").expect_err("blank rejected");
    assert_validation(&error, "field", "wajib diisi");

    let error = req_text(json!(null), "field").expect_err("null rejected");
    assert_validation(&error, "field", "harus berupa teks");
}

#[test]
fn take_removes_the_field_and_reports_missing_ones() {
    let mut map = object(json!({"a": 1, "b": 2}));
    assert_eq!(take(&mut map, "a").expect("present"), json!(1));
    assert!(map.get("a").is_none(), "field must be consumed");
    assert_eq!(map.get("b"), Some(&json!(2)));

    let error = take(&mut map, "a").expect_err("already consumed");
    assert_validation(&error, "a", "wajib diisi");
}

#[test]
fn bad_builds_validation_error_with_field_and_message() {
    let error = bad("cif", "harus 16 digit");
    assert_eq!(error.code, Code::Validation);
    assert_eq!(error.code.name(), "VALIDATION_ERROR");
    assert_eq!(error.message, "cif harus 16 digit.");
    assert_eq!(field_value(&error, "cif"), Some("harus 16 digit"));
}

// --- Pendamping parsing ---------------------------------------------------

#[test]
fn pendamping_parses_trimmed_cifs() {
    let data = parse_pendamping(
        CIF_A,
        object(json!({"pendamping_cif": format!(" {CIF_B} ")})),
    )
    .expect("valid pendamping");
    assert_eq!(data.debitur_cif, CIF_A);
    assert_eq!(data.pendamping_cif, CIF_B);
}

#[test]
fn pendamping_rejects_self_and_short_cif() {
    let error = parse_error(
        parse_pendamping(CIF_B, object(json!({"pendamping_cif": CIF_B}))),
        "self",
    );
    assert_validation(
        &error,
        "pendamping_cif",
        "tidak boleh sama dengan cif pemohon",
    );

    let error = parse_error(
        parse_pendamping(CIF_B, object(json!({"pendamping_cif": "123"}))),
        "short cif",
    );
    assert_validation(&error, "pendamping_cif", "harus 16 digit");
}

#[test]
fn pendamping_rejects_self_relation_after_trim() {
    let error = parse_error(
        parse_pendamping(
            CIF_A,
            object(json!({"pendamping_cif": format!(" {CIF_A} ")})),
        ),
        "self after trim",
    );
    assert_validation(
        &error,
        "pendamping_cif",
        "tidak boleh sama dengan cif pemohon",
    );
}

#[test]
fn pendamping_rejects_invalid_applicant_cif() {
    for cif in ["123", "", "330316070774000a"] {
        let error = parse_error(
            parse_pendamping(cif, object(json!({"pendamping_cif": CIF_B}))),
            "bad applicant cif",
        );
        assert_validation(&error, "cif", "harus 16 digit");
    }
}

#[test]
fn pendamping_requires_pendamping_cif() {
    let error = parse_error(parse_pendamping(CIF_A, Map::new()), "missing");
    assert_validation(&error, "pendamping_cif", "wajib diisi");

    let error = parse_error(
        parse_pendamping(CIF_A, object(json!({"pendamping_cif": "   "}))),
        "blank",
    );
    assert_validation(&error, "pendamping_cif", "wajib diisi");
}

// --- Penjamin parsing -----------------------------------------------------

#[test]
fn penjamin_parses_and_keeps_credit_scope() {
    let data = parse_penjamin(
        ID_KREDIT,
        object(json!({"cif_penjamin": CIF_A, "nilai_jaminan": 1000000})),
    )
    .expect("valid penjamin");
    assert_eq!(data.id_kredit, ID_KREDIT);
    assert_eq!(data.cif_penjamin, CIF_A);
    assert_eq!(data.nilai_jaminan, Decimal::from(1_000_000));

    assert!(parse_penjamin("", object(json!({"cif_penjamin": CIF_A}))).is_err());
}

#[test]
fn penjamin_requires_non_blank_credit_id() {
    for id_kredit in ["", "   "] {
        let error = parse_error(
            parse_penjamin(id_kredit, object(json!({"cif_penjamin": CIF_A}))),
            "blank credit id",
        );
        assert_validation(&error, "id_kredit", "wajib diisi");
    }
}

#[test]
fn penjamin_requires_and_validates_guarantor_cif() {
    let error = parse_error(parse_penjamin(ID_KREDIT, Map::new()), "missing cif");
    assert_validation(&error, "cif_penjamin", "wajib diisi");

    for cif in ["123", "330316070774000", "330316070774000a"] {
        let error = parse_error(
            parse_penjamin(ID_KREDIT, object(json!({"cif_penjamin": cif}))),
            "invalid cif",
        );
        assert_validation(&error, "cif_penjamin", "harus 16 digit");
    }
}

#[test]
fn penjamin_defaults_missing_or_null_nilai_to_zero() {
    let missing =
        parse_penjamin(ID_KREDIT, object(json!({"cif_penjamin": CIF_A}))).expect("missing nilai");
    assert_eq!(missing.nilai_jaminan, Decimal::ZERO);

    let explicit_null = parse_penjamin(
        ID_KREDIT,
        object(json!({"cif_penjamin": CIF_A, "nilai_jaminan": null})),
    )
    .expect("null nilai");
    assert_eq!(explicit_null.nilai_jaminan, Decimal::ZERO);
}

#[test]
fn penjamin_parses_numeric_strings_and_numbers() {
    let string = parse_penjamin(
        ID_KREDIT,
        object(json!({"cif_penjamin": CIF_A, "nilai_jaminan": " 1000000.50 "})),
    )
    .expect("numeric string");
    assert_eq!(
        string.nilai_jaminan,
        "1000000.50".parse::<Decimal>().expect("decimal")
    );

    let number = parse_penjamin(
        ID_KREDIT,
        object(json!({"cif_penjamin": CIF_A, "nilai_jaminan": 1234.56})),
    )
    .expect("json number");
    assert_eq!(
        number.nilai_jaminan,
        "1234.56".parse::<Decimal>().expect("decimal")
    );
}

#[test]
fn penjamin_rejects_negative_and_non_numeric_values() {
    let error = parse_error(
        parse_penjamin(
            ID_KREDIT,
            object(json!({"cif_penjamin": CIF_A, "nilai_jaminan": -1})),
        ),
        "negative",
    );
    assert_validation(&error, "nilai_jaminan", "tidak boleh negatif");

    for value in [json!(true), json!("abc"), json!([1]), json!({"x": 1})] {
        let error = parse_error(
            parse_penjamin(
                ID_KREDIT,
                object(json!({"cif_penjamin": CIF_A, "nilai_jaminan": value})),
            ),
            "non numeric",
        );
        assert_validation(&error, "nilai_jaminan", "harus berupa angka");
    }
}

// --- Query params and pagination -----------------------------------------

#[test]
fn list_query_deserializes_q_and_limit() {
    let query: ListQuery =
        serde_json::from_value(json!({"q": " uswatun ", "limit": 7})).expect("deserialize query");
    assert_eq!(query.q.as_deref(), Some(" uswatun "));
    assert_eq!(query.limit, Some(7));

    let empty: ListQuery = serde_json::from_value(json!({})).expect("empty query");
    assert!(empty.q.is_none());
    assert!(empty.limit.is_none());

    let ignored: ListQuery =
        serde_json::from_value(json!({"q": "x", "page": 3})).expect("unknown field ignored");
    assert_eq!(ignored.q.as_deref(), Some("x"));
}

#[test]
fn limit_params_defaults_to_fifty_and_rejects_out_of_range() {
    assert_eq!(
        LimitParams { limit: None }.resolve(50).expect("default"),
        50
    );
    assert_eq!(LimitParams { limit: Some(1) }.resolve(50).expect("min"), 1);
    assert_eq!(
        LimitParams { limit: Some(50) }.resolve(50).expect("max"),
        50
    );

    for limit in [0, 51, -1] {
        let error = LimitParams { limit: Some(limit) }
            .resolve(50)
            .expect_err("out of range");
        assert_eq!(error.code, Code::Validation);
        assert_eq!(field_value(&error, "limit"), Some("harus 1..50"));
    }
}

// --- DTO mapping ----------------------------------------------------------

#[test]
fn search_item_serializes_id_text_detail() {
    let item = SearchItem {
        id: CIF_A.into(),
        text: format!("{CIF_A} - UJI PENJAMIN"),
        detail: "Jl. Uji RT. 005".into(),
    };
    let value = serde_json::to_value(&item).expect("serialize item");
    assert_eq!(
        value,
        json!({
            "id": CIF_A,
            "text": format!("{CIF_A} - UJI PENJAMIN"),
            "detail": "Jl. Uji RT. 005",
        })
    );
}

#[test]
fn search_row_detail_joins_present_parts() {
    let row = SearchRow {
        cif: CIF_A.into(),
        nama_sesuai_id: "Uji Penjamin".into(),
        alamat: Some("Jl. Uji".into()),
        rt: "005".into(),
        rw: "013".into(),
        desa: Some("Desa Uji".into()),
        kecamatan: Some("Kec Uji".into()),
        kabupaten: Some("Kab Uji".into()),
        provinsi: Some("Prov Uji".into()),
    };
    assert_eq!(row.detail(), FULL_DETAIL);
}

#[test]
fn search_row_detail_skips_blank_optional_parts() {
    let row = SearchRow {
        cif: CIF_A.into(),
        nama_sesuai_id: "Uji Penjamin".into(),
        alamat: None,
        rt: String::new(),
        rw: String::new(),
        desa: Some("Desa Uji".into()),
        kecamatan: None,
        kabupaten: None,
        provinsi: Some("   ".into()),
    };
    assert_eq!(row.detail(), "Ds. Desa Uji");
}

#[test]
fn penjamin_row_detail_matches_spec_format() {
    assert_eq!(penjamin_row().detail(), FULL_DETAIL);
}

#[test]
fn penjamin_row_into_item_carries_all_fields() {
    let expected_time = fixed_time();
    let item = penjamin_row().into_item();
    assert_eq!(item.id_kredit, ID_KREDIT);
    assert_eq!(item.cif_penjamin, CIF_A);
    assert_eq!(
        item.nilai_jaminan,
        "1000000.00".parse::<Decimal>().expect("decimal")
    );
    assert_eq!(item.nama_sesuai_id, "Uji Penjamin");
    assert_eq!(item.detail, FULL_DETAIL);
    assert_eq!(item.created_at, expected_time);
}

#[test]
fn penjamin_item_serializes_decimal_as_json_number() {
    let mut item = penjamin_row().into_item();
    item.nilai_jaminan = "1234.56".parse().expect("decimal");
    let value = serde_json::to_value(&item).expect("serialize item");

    assert!(value["nilai_jaminan"].is_number());
    assert_eq!(value["nilai_jaminan"].as_f64(), Some(1234.56));
    assert_eq!(value["id_kredit"], ID_KREDIT);
    assert_eq!(value["cif_penjamin"], CIF_A);
    assert_eq!(value["nama_sesuai_id"], "Uji Penjamin");
    assert!(value["created_at"].is_string());
}

#[test]
fn pendamping_row_detail_skips_empty_parts() {
    let mut row = pendamping_row();
    row.alamat = None;
    row.rt = String::new();
    row.rw = String::new();
    row.desa = None;
    row.kecamatan = None;
    row.kabupaten = None;
    row.provinsi = None;
    assert_eq!(row.detail(), "");
}

#[test]
fn pendamping_row_into_item_and_serialization() {
    let item = pendamping_row().into_item();
    assert_eq!(item.debitur_cif, CIF_A);
    assert_eq!(item.pendamping_cif, CIF_B);
    assert_eq!(item.nama_sesuai_id, "Uji Pendamping");
    assert_eq!(item.detail, FULL_DETAIL);

    let value = serde_json::to_value(&item).expect("serialize item");
    assert_eq!(value["debitur_cif"], CIF_A);
    assert_eq!(value["pendamping_cif"], CIF_B);
    assert_eq!(value["nama_sesuai_id"], "Uji Pendamping");
    assert_eq!(value["detail"], FULL_DETAIL);
}

// --- Role and office scope ------------------------------------------------

#[test]
fn read_roles_admit_every_read_role_but_not_admin() {
    for role in READ_ROLES {
        assert!(
            auth_user(role, "1075")
                .require_role_exact(&READ_ROLES)
                .is_ok(),
            "{role} must read guarantors"
        );
    }

    let error = auth_user("ADMIN", "1075")
        .require_role_exact(&READ_ROLES)
        .expect_err("admin is excluded");
    assert_eq!(error.code, Code::Forbidden);
    assert_eq!(error.code.name(), "FORBIDDEN");
}

#[test]
fn write_roles_admit_only_ao() {
    assert!(
        auth_user("AO", "1075")
            .require_role_exact(&WRITE_ROLES)
            .is_ok()
    );

    for role in ["ANALIS", "ADMIN", "AUDITOR", "KEPALA_CABANG"] {
        let error = auth_user(role, "1075")
            .require_role_exact(&WRITE_ROLES)
            .expect_err("write is AO-only");
        assert_eq!(error.code, Code::Forbidden, "{role}");
    }
}

#[test]
fn office_scope_allows_own_office_and_global_roles() {
    let ao = auth_user("AO", "1075");
    assert!(ao.can_see_office("1075"));
    assert!(!ao.can_see_office("9999"));

    let kepala_cabang = auth_user("KEPALA_CABANG", "1075");
    assert!(kepala_cabang.can_see_office("1075"));
    assert!(!kepala_cabang.can_see_office("9999"));

    for role in [
        "ADMIN",
        "AUDITOR",
        "DIREKTUR_BISNIS",
        "DIREKTUR_UTAMA",
        "KEPALA_WILAYAH",
    ] {
        assert!(auth_user(role, "1075").can_see_office("9999"), "{role}");
    }
}

// --- Route contract: paths that fail before database access --------------

#[tokio::test]
async fn guarantor_search_requires_auth_and_read_role() {
    let reply = get_request("/api/v1/penjamin", None).await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert_eq!(reply.error_code(), Some("UNAUTHORIZED"));

    let admin = token("ADMIN");
    let reply = get_request("/api/v1/penjamin", Some(admin.as_str())).await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(reply.error_code(), Some("FORBIDDEN"));

    let analis = token("ANALIS");
    let reply = get_request("/api/v1/penjamin", Some(analis.as_str())).await;
    assert_eq!(reply.status, StatusCode::OK);
}

#[tokio::test]
async fn guarantor_search_without_query_returns_empty_page() {
    let read = token("AO");

    for uri in [
        "/api/v1/penjamin",
        "/api/v1/penjamin?q=",
        "/api/v1/penjamin?q=%20%20",
    ] {
        let reply = get_request(uri, Some(read.as_str())).await;
        assert_eq!(reply.status, StatusCode::OK, "{uri}");
        assert_eq!(reply.json()["items"], json!([]), "{uri}");
        assert_eq!(reply.json()["total"], 0, "{uri}");
        assert_eq!(reply.json()["page"], 1, "{uri}");
        assert_eq!(reply.json()["per_page"], 50, "{uri}");
    }

    let reply = get_request("/api/v1/penjamin?q=&limit=7", Some(read.as_str())).await;
    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.json()["per_page"], 7);
}

#[tokio::test]
async fn guarantor_search_rejects_limit_outside_range() {
    let read = token("AO");

    for limit in ["0", "51", "-1"] {
        let uri = format!("/api/v1/penjamin?q=&limit={limit}");
        let reply = get_request(&uri, Some(read.as_str())).await;
        assert_eq!(reply.status, StatusCode::BAD_REQUEST, "{uri}");
        assert_eq!(reply.error_code(), Some("VALIDATION_ERROR"), "{uri}");
        assert_eq!(
            reply.json()["error"]["fields"]["limit"],
            "harus 1..50",
            "{uri}"
        );
    }
}

#[tokio::test]
async fn pendamping_routes_reject_before_database_access() {
    let reply = get_request("/api/v1/debitur/123/pendamping", None).await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert_eq!(reply.error_code(), Some("UNAUTHORIZED"));

    let ao = token("AO");
    let analis = token("ANALIS");

    let reply = get_request("/api/v1/debitur/123/pendamping", Some(analis.as_str())).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(reply.error_code(), Some("VALIDATION_ERROR"));
    assert_eq!(reply.json()["error"]["fields"]["cif"], "harus 16 digit");

    let pendamping_path = format!("/api/v1/debitur/{CIF_A}/pendamping");
    let reply = send_request(
        Method::POST,
        &pendamping_path,
        Some(json!({"pendamping_cif": CIF_B})),
        Some(analis.as_str()),
    )
    .await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);

    let reply = send_request(
        Method::POST,
        &pendamping_path,
        Some(json!({})),
        Some(ao.as_str()),
    )
    .await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        reply.json()["error"]["fields"]["pendamping_cif"],
        "wajib diisi"
    );

    let reply = send_request(
        Method::POST,
        &pendamping_path,
        Some(json!({"pendamping_cif": CIF_A})),
        Some(ao.as_str()),
    )
    .await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        reply.json()["error"]["fields"]["pendamping_cif"],
        "tidak boleh sama dengan cif pemohon"
    );

    let delete_path = format!("/api/v1/debitur/{CIF_A}/pendamping/{CIF_B}");
    let reply = send_request(Method::DELETE, &delete_path, None, Some(analis.as_str())).await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);

    let malformed_delete = format!("/api/v1/debitur/{CIF_A}/pendamping/123");
    let reply = send_request(Method::DELETE, &malformed_delete, None, Some(ao.as_str())).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(reply.json()["error"]["fields"]["cif"], "harus 16 digit");
}

#[tokio::test]
async fn penjamin_routes_reject_before_database_access() {
    let list_path = format!("/api/v1/permohonan/{ID_KREDIT}/penjamin");

    let reply = get_request(&list_path, None).await;
    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert_eq!(reply.error_code(), Some("UNAUTHORIZED"));

    let admin = token("ADMIN");
    let reply = get_request(&list_path, Some(admin.as_str())).await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);

    let ao = token("AO");
    let analis = token("ANALIS");

    let reply = send_request(
        Method::POST,
        &list_path,
        Some(json!({"cif_penjamin": CIF_A})),
        Some(analis.as_str()),
    )
    .await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);

    let reply = send_request(Method::POST, &list_path, Some(json!({})), Some(ao.as_str())).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        reply.json()["error"]["fields"]["cif_penjamin"],
        "wajib diisi"
    );

    let reply = send_request(
        Method::POST,
        &list_path,
        Some(json!({"cif_penjamin": "123"})),
        Some(ao.as_str()),
    )
    .await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        reply.json()["error"]["fields"]["cif_penjamin"],
        "harus 16 digit"
    );

    let delete_path = format!("/api/v1/permohonan/{ID_KREDIT}/penjamin/123");
    let reply = send_request(Method::DELETE, &delete_path, None, Some(analis.as_str())).await;
    assert_eq!(reply.status, StatusCode::FORBIDDEN);

    let reply = send_request(Method::DELETE, &delete_path, None, Some(ao.as_str())).await;
    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert_eq!(
        reply.json()["error"]["fields"]["cif_penjamin"],
        "harus 16 digit"
    );
}
