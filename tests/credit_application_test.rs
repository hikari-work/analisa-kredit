//! Unit and route-level coverage for the credit_application (permohonan kredit)
//! module. No Postgres, S3, or network is touched: the pure helpers are called
//! directly and the calculation/list routes are exercised through the router,
//! whose validation runs before any database access.

// `common` is a frozen shared harness that initializes a flag it never reads;
// scope the allow here so `-D warnings` still guards the rest of this crate.
#[allow(unused_assignments)]
mod common;

use axum::http::{Method, StatusCode};
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde_json::{Map, Value, json};
use uuid::Uuid;

use analisa_kredit::error::{ApiError, Code};
use analisa_kredit::modules::auth::{AuthUser, UserSummary, issue_access};
use analisa_kredit::modules::credit_application::{
    CreditApplication, Deviation, InstallmentResponse, PERCENT_MAX, STATUSES, Summary, apply_body,
    bad, blank, date_of, diff, ensure_scope, is_legal_transition, money, money_ok, new_id,
    opt_date, opt_money, opt_small, opt_text, optional, parse_deviation, query_int, query_money,
    recompute, req_text, small, take, valid_status, validate,
};
use analisa_kredit::shared::money::{
    MAX_MONEY, compute_installment, compute_provision, due_date, parse_percent, parse_rupiah,
    round_rp,
};
use analisa_kredit::shared::pagination::PageParams;

fn dec(s: &str) -> Decimal {
    s.parse().expect("decimal literal")
}

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).expect("valid date")
}

fn ts(s: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(s)
        .expect("valid rfc3339")
        .with_timezone(&Utc)
}

fn obj(v: Value) -> Map<String, Value> {
    v.as_object().cloned().expect("json object")
}

fn has_field(err: &ApiError, name: &str) -> bool {
    err.fields
        .as_ref()
        .is_some_and(|fields| fields.contains_key(name))
}

fn user(role: &str, office: &str) -> AuthUser {
    AuthUser {
        id: Uuid::nil(),
        username: "tester".into(),
        role: role.into(),
        kode_kantor: office.into(),
        kode_wilayah: None,
        must_change_password: false,
    }
}

fn valid_application() -> CreditApplication {
    let mut p = blank();
    p.status_pinjaman = 1;
    p.kredit_ke = 1;
    p.fasilitas_ke = 1;
    p.sistem_angsuran = "flat".into();
    p.nominal_ajuan = dec("550000000");
    p.tipe_kredit = 1;
    p.harga_pertanggungan = None;
    p.jenis_penggunaan = 10;
    p.tujuan_penggunaan = "Menambah modal usaha".into();
    p.plafon = dec("550000000");
    p.jangka_waktu = 24;
    p.suku_bunga = dec("9");
    p.provisi = dec("0.75");
    p.biaya_administrasi = Decimal::ZERO;
    p.asuransi_jiwa = 0;
    p.angsuran_via = 1;
    p.nomor_rekening = None;
    p.nomor_unit = None;
    p.tanggal_pensiun = None;
    p.sumber_dana_pelunasan = None;
    p.agunan_ltv = None;
    p.ao = "DENI_N".into();
    p.kewenangan = 50;
    p
}

fn assert_invalid(p: &CreditApplication, field: &str) {
    let err = validate(p, true).expect_err("expected a validation error");
    assert_eq!(err.code, Code::Validation);
    assert!(
        has_field(&err, field),
        "expected field {field}, got {:?}",
        err.fields
    );
}

fn deviation_fixture() -> Deviation {
    Deviation {
        id: 7,
        id_kredit: "107520260715165802".into(),
        penyimpangan: "LTV di atas batas".into(),
        ketentuan: "Maksimal 75%".into(),
        dasar_pertimbangan: "Agunan memadai".into(),
        urut: 2,
        created_at: ts("2026-07-15T09:58:02Z"),
        updated_at: ts("2026-07-15T09:58:02Z"),
    }
}

fn full_body() -> Map<String, Value> {
    obj(json!({
        "id_debitur": "3303160707740009",
        "status_pinjaman": 1,
        "kredit_ke": 1,
        "fasilitas_ke": 1,
        "sistem_angsuran": "flat",
        "nominal_ajuan": 550000000,
        "tipe_kredit": 1,
        "harga_pertanggungan": null,
        "jenis_penggunaan": 10,
        "tujuan_penggunaan": "Menambah modal usaha",
        "plafon": 550000000,
        "jangka_waktu": 24,
        "suku_bunga": 9,
        "provisi": 0.75,
        "realisasi": "2026-09-16",
        "biaya_administrasi": null,
        "ao": "DENI_N",
        "angsuran_via": 1,
        "nomor_rekening": null,
        "nomor_unit": null,
        "tanggal_pensiun": null,
        "kode_linkage": null,
        "kode_obligor": null,
        "agunan_ltv": null,
        "sumber_dana_pelunasan": null,
        "asuransi_jiwa": 0,
        "pengadilan_negeri": null,
        "kewenangan": 50,
        "nomor_persetujuan_kredit": null,
        "tanggal_persetujuan_kredit": null
    }))
}

fn token_for(role: &str) -> String {
    let t = UserSummary {
        id: Uuid::nil(),
        username: "tester".into(),
        nama: "Tester".into(),
        role: role.into(),
        kode_kantor: "1075".into(),
        kode_wilayah: None,
        must_change_password: false,
    };
    issue_access(common::TEST_JWT_SECRET, &t).expect("issue access token")
}

async fn send_as(
    app: &axum::Router,
    method: Method,
    uri: &str,
    body: Option<Value>,
    role: &str,
) -> common::Reply {
    let request = common::json_request(method, uri, body, Some(&token_for(role)), None);
    common::send(app, request).await
}

async fn get_with_token(app: &axum::Router, uri: &str) -> common::Reply {
    send_as(app, Method::GET, uri, None, "AO").await
}

// --- shared money calculations ------------------------------------------------

#[test]
fn provision_matches_reference_evidence() {
    assert_eq!(
        compute_provision(dec("550000000"), dec("0.75")),
        dec("4125000")
    );
}

#[test]
fn flat_installment_matches_reference_evidence() {
    let a = compute_installment(dec("550000000"), 24, dec("9"), "flat");
    assert_eq!(a.angsuran_bunga, dec("4125000"));
    assert_eq!(a.angsuran_pokok, dec("22916700"));
    assert_eq!(a.jumlah_angsuran, dec("27041700"));
}

#[test]
fn bt_installment_uses_the_fixed_installment_formula() {
    let flat = compute_installment(dec("550000000"), 24, dec("9"), "flat");
    let bt = compute_installment(dec("550000000"), 24, dec("9"), "bt");
    assert_eq!(bt.angsuran_bunga, flat.angsuran_bunga);
    assert_eq!(bt.angsuran_pokok, flat.angsuran_pokok);
    assert_eq!(bt.jumlah_angsuran, flat.jumlah_angsuran);
}

#[test]
fn zero_interest_installment_carries_no_interest() {
    let a = compute_installment(dec("1200000"), 12, Decimal::ZERO, "anuitas");
    assert_eq!(a.angsuran_bunga, Decimal::ZERO);
    assert_eq!(a.angsuran_pokok, dec("100000"));
    assert_eq!(a.jumlah_angsuran, dec("100000"));
}

#[test]
fn due_date_matches_reference_evidence() {
    assert_eq!(due_date(date(2026, 9, 16), 24), date(2028, 9, 16));
}

#[test]
fn due_date_clamps_to_end_of_short_month() {
    assert_eq!(due_date(date(2026, 1, 31), 1), date(2026, 2, 28));
    assert_eq!(due_date(date(2024, 1, 31), 1), date(2024, 2, 29));
}

#[test]
fn provision_rounds_to_two_decimals() {
    assert_eq!(compute_provision(dec("1000"), dec("0.1234")), dec("1.23"));
}

#[test]
fn provision_rounds_half_up_at_a_midpoint() {
    // SPEC 03 §5.2 requires half-up rounding at two decimals.
    assert_eq!(compute_provision(dec("1000"), dec("0.1225")), dec("1.23"));
}

#[test]
fn money_limit_accepts_zero_and_max_and_rejects_outside() {
    assert!(money_ok(Decimal::ZERO));
    assert!(money_ok(Decimal::from(MAX_MONEY)));
    assert!(!money_ok(Decimal::from(MAX_MONEY) + Decimal::ONE));
    assert!(!money_ok(Decimal::from(-1)));
}

#[test]
fn percent_max_is_99_9999() {
    assert_eq!(PERCENT_MAX, dec("99.9999"));
    assert!(money_ok(PERCENT_MAX));
}

#[test]
fn round_rp_rounds_to_nearest_hundred_rupiah() {
    assert_eq!(round_rp(dec("12349")), dec("12300"));
    assert_eq!(round_rp(dec("12351")), dec("12400"));
}

#[test]
fn parse_rupiah_strips_currency_formatting() {
    assert_eq!(parse_rupiah("Rp 550,000,000").unwrap(), dec("550000000"));
    assert_eq!(parse_rupiah("550.000.000").unwrap(), dec("550000000"));
    assert_eq!(
        parse_rupiah("9999999999999999").unwrap(),
        dec("9999999999999999")
    );
}

#[test]
fn parse_rupiah_rejects_empty_and_out_of_range() {
    assert!(parse_rupiah("").is_err());
    assert!(parse_rupiah("-").is_err());
    assert!(parse_rupiah("abc").is_err());
    assert!(parse_rupiah("10000000000000000").is_err());
}

#[test]
fn parse_percent_accepts_non_negative_decimals() {
    assert_eq!(parse_percent("0.75").unwrap(), dec("0.75"));
    assert_eq!(parse_percent("9").unwrap(), dec("9"));
    assert_eq!(parse_percent("0.1234").unwrap(), dec("0.1234"));
}

#[test]
fn parse_percent_rejects_negative_and_garbage() {
    assert!(parse_percent("-1").is_err());
    assert!(parse_percent("abc").is_err());
}

// --- application number -------------------------------------------------------

#[test]
fn credit_id_is_18_digit_office_datetime() {
    let at = DateTime::parse_from_rfc3339("2026-07-15T16:58:02+07:00").unwrap();
    let id = new_id("1075", &at);
    assert_eq!(id, "107520260715165802");
    assert_eq!(id.len(), 18);
    assert!(id.bytes().all(|b| b.is_ascii_digit()));
}

#[test]
fn credit_id_zero_pads_each_datetime_component() {
    let at = DateTime::parse_from_rfc3339("2026-01-05T04:03:02+07:00").unwrap();
    assert_eq!(new_id("1075", &at), "107520260105040302");
}

// --- status machine and scope -------------------------------------------------

#[test]
fn status_transitions_match_spec() {
    assert!(is_legal_transition("DIAJUKAN", "PERSETUJUAN_KOMITE"));
    assert!(is_legal_transition("DIAJUKAN", "DITOLAK"));
    assert!(is_legal_transition("PERSETUJUAN_KOMITE", "REALISASI"));
    assert!(is_legal_transition("DRAFT", "BATAL"));
    assert!(is_legal_transition("DIAJUKAN", "BATAL"));

    assert!(!is_legal_transition("DRAFT", "DIAJUKAN"));
    assert!(!is_legal_transition("DRAFT", "REALISASI"));
    assert!(!is_legal_transition("PERSETUJUAN_KOMITE", "DITOLAK"));
    assert!(!is_legal_transition("DITOLAK", "DIAJUKAN"));
    assert!(!is_legal_transition("REALISASI", "BATAL"));
    assert!(!is_legal_transition("DIAJUKAN", "DRAFT"));
}

#[test]
fn only_the_five_documented_transitions_are_legal() {
    let legal = [
        ("DIAJUKAN", "PERSETUJUAN_KOMITE"),
        ("DIAJUKAN", "DITOLAK"),
        ("PERSETUJUAN_KOMITE", "REALISASI"),
        ("DRAFT", "BATAL"),
        ("DIAJUKAN", "BATAL"),
    ];
    for from in STATUSES {
        for to in STATUSES {
            assert_eq!(
                is_legal_transition(from, to),
                legal.contains(&(from, to)),
                "{from} -> {to}"
            );
        }
    }
}

#[test]
fn terminal_statuses_have_no_outgoing_transitions() {
    for from in ["REALISASI", "DITOLAK", "BATAL"] {
        for to in STATUSES {
            assert!(!is_legal_transition(from, to), "{from} -> {to}");
        }
    }
}

#[test]
fn valid_status_accepts_exactly_the_six_workflow_states() {
    assert_eq!(STATUSES.len(), 6);
    for status in STATUSES {
        assert!(valid_status(status), "{status}");
    }
    assert!(!valid_status("draft"));
    assert!(!valid_status("SELESAI"));
    assert!(!valid_status(""));
}

#[test]
fn office_scope_allows_own_office_and_privileged_roles() {
    assert!(ensure_scope(&user("AO", "1075"), "1075").is_ok());
    assert!(ensure_scope(&user("ADMIN", "1075"), "9999").is_ok());
    assert!(ensure_scope(&user("KEPALA_WILAYAH", "1075"), "9999").is_ok());
    assert!(ensure_scope(&user("AUDITOR", "1075"), "9999").is_ok());
}

#[test]
fn office_scope_rejects_other_offices_for_branch_roles() {
    let err = ensure_scope(&user("AO", "1075"), "1076").expect_err("out of scope");
    assert_eq!(err.code, Code::Forbidden);
}

// --- request parsing primitives ----------------------------------------------

#[test]
fn optional_trims_and_drops_blank_values() {
    assert_eq!(optional(Some("  1075  ".into())), Some("1075".into()));
    assert_eq!(optional(Some("   ".into())), None);
    assert_eq!(optional(None), None);
}

#[test]
fn req_text_trims_required_text_and_rejects_blank_or_non_text() {
    assert_eq!(req_text(&json!("  DENI_N "), "ao").unwrap(), "DENI_N");

    let blank = req_text(&json!("   "), "ao").expect_err("blank text");
    assert_eq!(blank.code, Code::Validation);
    assert!(has_field(&blank, "ao"));

    let not_text = req_text(&json!(5), "ao").expect_err("not a string");
    assert!(has_field(&not_text, "ao"));
}

#[test]
fn opt_text_maps_null_to_none() {
    assert_eq!(opt_text(&Value::Null, "nomor_rekening").unwrap(), None);
    assert_eq!(
        opt_text(&json!("1075"), "nomor_rekening").unwrap(),
        Some("1075".into())
    );
}

#[test]
fn small_accepts_i16_range_only() {
    assert_eq!(small(&json!(1), "status_pinjaman").unwrap(), 1);
    assert_eq!(
        small(&json!(i16::MAX), "status_pinjaman").unwrap(),
        i16::MAX
    );
    assert!(small(&json!(i64::from(i16::MAX) + 1), "status_pinjaman").is_err());
    assert!(small(&json!(1.5), "status_pinjaman").is_err());
    assert!(small(&json!("1"), "status_pinjaman").is_err());
}

#[test]
fn opt_small_maps_null_to_none() {
    assert_eq!(opt_small(&Value::Null, "agunan_ltv").unwrap(), None);
    assert_eq!(opt_small(&json!(3), "agunan_ltv").unwrap(), Some(3));
}

#[test]
fn money_accepts_json_numbers_only() {
    assert_eq!(
        money(&json!(550000000), "plafon").unwrap(),
        dec("550000000")
    );
    assert_eq!(money(&json!(0.75), "provisi").unwrap(), dec("0.75"));
    assert!(money(&json!("550000000"), "plafon").is_err());
    assert!(money(&Value::Null, "plafon").is_err());
}

#[test]
fn opt_money_maps_null_to_none() {
    assert_eq!(opt_money(&Value::Null, "biaya_administrasi").unwrap(), None);
    assert_eq!(
        opt_money(&json!(1000000), "biaya_administrasi").unwrap(),
        Some(dec("1000000"))
    );
}

#[test]
fn date_of_parses_iso_dates_only() {
    assert_eq!(
        date_of(&json!("2026-09-16"), "realisasi").unwrap(),
        date(2026, 9, 16)
    );
    assert!(date_of(&json!("2026-13-01"), "realisasi").is_err());
    assert!(date_of(&json!("16-09-2026"), "realisasi").is_err());
    assert!(date_of(&json!(20260916), "realisasi").is_err());
}

#[test]
fn opt_date_treats_null_and_blank_as_absent() {
    assert_eq!(opt_date(&Value::Null, "tanggal_pensiun").unwrap(), None);
    assert_eq!(opt_date(&json!("  "), "tanggal_pensiun").unwrap(), None);
    assert_eq!(
        opt_date(&json!("2026-09-16"), "tanggal_pensiun").unwrap(),
        Some(date(2026, 9, 16))
    );
}

#[test]
fn take_requires_fields_unless_partial() {
    let m = obj(json!({"plafon": 1000}));
    let present = take(&m, false, "plafon").unwrap().expect("present");
    assert_eq!(present.as_i64(), Some(1000));
    assert!(take(&m, true, "ao").unwrap().is_none());
    assert!(take(&m, false, "ao").is_err());
}

#[test]
fn bad_builds_a_validation_error_with_its_field() {
    let err = bad("plafon", "wajib diisi");
    assert_eq!(err.code, Code::Validation);
    assert_eq!(err.message, "plafon wajib diisi.");
    assert!(has_field(&err, "plafon"));
}

// --- model: blank, diff, DTO serialization -----------------------------------

#[test]
fn blank_application_starts_as_draft_with_zero_money() {
    let p = blank();
    assert_eq!(p.status, "DRAFT");
    assert_eq!(p.plafon, Decimal::ZERO);
    assert_eq!(p.nominal_provisi, Decimal::ZERO);
    assert!(p.harga_pertanggungan.is_none());
}

#[test]
fn diff_reports_only_the_changed_field() {
    let before = valid_application();
    let mut after = before.clone();
    after.plafon = dec("500000000");

    let d = diff(&before, &after);
    let map = d.as_object().expect("object diff");
    assert_eq!(map.len(), 1, "only plafon changed: {map:?}");
    let entry = map.get("plafon").expect("plafon entry");
    assert_eq!(entry["dari"].as_f64(), Some(550000000.0));
    assert_eq!(entry["ke"].as_f64(), Some(500000000.0));
}

#[test]
fn diff_is_empty_when_nothing_changed() {
    let p = valid_application();
    assert_eq!(diff(&p, &p.clone()), json!({}));
}

#[test]
fn credit_application_serializes_money_as_json_numbers() {
    let mut p = valid_application();
    p.nominal_provisi = dec("4125000");
    p.harga_pertanggungan = Some(dec("1000000"));
    p.realisasi = Some(date(2026, 9, 16));

    let v = serde_json::to_value(&p).expect("serialize");
    assert_eq!(v["nominal_ajuan"].as_f64(), Some(550000000.0));
    assert_eq!(v["nominal_provisi"].as_f64(), Some(4125000.0));
    assert_eq!(v["harga_pertanggungan"].as_f64(), Some(1000000.0));
    assert_eq!(v["realisasi"], json!("2026-09-16"));
    assert_eq!(v["jatuh_tempo"], Value::Null);
    assert_eq!(v["status"], json!("DRAFT"));
}

#[test]
fn credit_application_serializes_absent_optional_values_as_null() {
    let v = serde_json::to_value(valid_application()).expect("serialize");
    assert!(v["harga_pertanggungan"].is_null());
    assert!(v["nomor_rekening"].is_null());
    assert!(v["jatuh_tempo"].is_null());
}

#[test]
fn summary_serializes_the_reference_shape() {
    let s = Summary {
        id_kredit: "107520260715165802".into(),
        cif: "3303160707740009".into(),
        kode_kantor: "1075".into(),
        status: "PERSETUJUAN_KOMITE".into(),
        status_pinjaman: 1,
        sistem_angsuran: "flat".into(),
        nominal_ajuan: dec("550000000"),
        plafon: dec("550000000"),
        jangka_waktu: 24,
        suku_bunga: dec("9"),
        provisi: dec("0.75"),
        nominal_provisi: dec("4125000"),
        kewenangan: 50,
        tanggal_ajuan: date(2026, 7, 15),
        realisasi: Some(date(2026, 9, 16)),
        jatuh_tempo: Some(date(2028, 9, 16)),
    };
    let v = serde_json::to_value(&s).expect("serialize");
    assert_eq!(v["id_kredit"], json!("107520260715165802"));
    assert_eq!(v["nominal_ajuan"].as_f64(), Some(550000000.0));
    assert_eq!(v["provisi"].as_f64(), Some(0.75));
    assert_eq!(v["tanggal_ajuan"], json!("2026-07-15"));
    assert_eq!(v["realisasi"], json!("2026-09-16"));
    assert_eq!(v["jatuh_tempo"], json!("2028-09-16"));
}

#[test]
fn deviation_serializes_all_columns() {
    let v = serde_json::to_value(deviation_fixture()).expect("serialize");
    assert_eq!(v["id"], json!(7));
    assert_eq!(v["urut"], json!(2));
    assert_eq!(v["penyimpangan"], json!("LTV di atas batas"));
    assert_eq!(v["created_at"], json!("2026-07-15T09:58:02Z"));
}

#[test]
fn installment_response_serializes_decimal_fields_as_numbers() {
    let r = InstallmentResponse {
        angsuran_bunga: dec("4125000"),
        angsuran_pokok: dec("22916700"),
        jumlah_angsuran: dec("27041700"),
        sistem_angsuran: "flat".into(),
    };
    let v = serde_json::to_value(&r).expect("serialize");
    assert_eq!(v["angsuran_bunga"].as_f64(), Some(4125000.0));
    assert_eq!(v["angsuran_pokok"].as_f64(), Some(22916700.0));
    assert_eq!(v["jumlah_angsuran"].as_f64(), Some(27041700.0));
    assert_eq!(v["sistem_angsuran"], json!("flat"));
}

// --- validation rules (§5.7) --------------------------------------------------

#[test]
fn valid_application_passes_validation() {
    assert!(validate(&valid_application(), true).is_ok());
}

#[test]
fn status_pinjaman_must_be_one_of_the_enum_values() {
    let mut p = valid_application();
    p.status_pinjaman = 4;
    assert_invalid(&p, "status_pinjaman");
}

#[test]
fn credit_and_facility_counters_start_at_one() {
    let mut p = valid_application();
    p.kredit_ke = 0;
    assert_invalid(&p, "kredit_ke");

    let mut p = valid_application();
    p.fasilitas_ke = 0;
    assert_invalid(&p, "fasilitas_ke");
}

#[test]
fn unknown_installment_system_is_rejected() {
    let mut p = valid_application();
    p.sistem_angsuran = "mingguan".into();
    assert_invalid(&p, "sistem_angsuran");
}

#[test]
fn nominal_ajuan_must_be_positive_and_within_limit() {
    let mut p = valid_application();
    p.nominal_ajuan = Decimal::ZERO;
    assert_invalid(&p, "nominal_ajuan");

    let mut p = valid_application();
    p.nominal_ajuan = Decimal::from(MAX_MONEY) + Decimal::ONE;
    assert_invalid(&p, "nominal_ajuan");
}

#[test]
fn credit_type_must_be_one_to_nine() {
    let mut p = valid_application();
    p.tipe_kredit = 10;
    assert_invalid(&p, "tipe_kredit");
}

#[test]
fn usage_type_must_be_one_of_the_enum_values() {
    let mut p = valid_application();
    p.jenis_penggunaan = 11;
    assert_invalid(&p, "jenis_penggunaan");
}

#[test]
fn purpose_must_not_be_blank() {
    let mut p = valid_application();
    p.tujuan_penggunaan = "   ".into();
    assert_invalid(&p, "tujuan_penggunaan");
}

#[test]
fn credit_limit_cannot_exceed_requested_nominal() {
    let mut p = valid_application();
    p.plafon = dec("550000001");
    assert_invalid(&p, "plafon");
}

#[test]
fn credit_limit_must_be_positive_before_submission() {
    let mut p = valid_application();
    p.plafon = Decimal::ZERO;
    assert_invalid(&p, "plafon");
    assert!(validate(&p, false).is_ok());
}

#[test]
fn term_must_be_one_to_600_months() {
    let mut p = valid_application();
    p.jangka_waktu = 0;
    assert_invalid(&p, "jangka_waktu");

    let mut p = valid_application();
    p.jangka_waktu = 601;
    assert_invalid(&p, "jangka_waktu");
}

#[test]
fn interest_and_provision_must_be_within_percent_max() {
    let mut p = valid_application();
    p.suku_bunga = dec("100");
    assert_invalid(&p, "suku_bunga");

    let mut p = valid_application();
    p.provisi = dec("-0.01");
    assert_invalid(&p, "provisi");
}

#[test]
fn administrative_cost_and_insurance_cannot_be_negative() {
    let mut p = valid_application();
    p.biaya_administrasi = dec("-1");
    assert_invalid(&p, "biaya_administrasi");

    let mut p = valid_application();
    p.asuransi_jiwa = -1;
    assert_invalid(&p, "asuransi_jiwa");
}

#[test]
fn coverage_price_must_not_be_negative() {
    let mut p = valid_application();
    p.tipe_kredit = 4;
    p.harga_pertanggungan = Some(dec("-1"));
    assert_invalid(&p, "harga_pertanggungan");
}

#[test]
fn coverage_price_is_required_for_vehicle_credit() {
    let mut p = valid_application();
    p.tipe_kredit = 4;
    p.harga_pertanggungan = None;
    assert_invalid(&p, "harga_pertanggungan");

    p.harga_pertanggungan = Some(dec("1000000"));
    assert!(validate(&p, true).is_ok());
}

#[test]
fn coverage_price_must_be_absent_for_other_credit_types() {
    let mut p = valid_application();
    p.harga_pertanggungan = Some(dec("1000000"));
    assert_invalid(&p, "harga_pertanggungan");
}

#[test]
fn employee_credit_hides_coverage_price_for_new_and_facility_loans() {
    let mut p = valid_application();
    p.tipe_kredit = 7;
    p.status_pinjaman = 1;
    p.harga_pertanggungan = Some(dec("1000000"));
    assert_invalid(&p, "harga_pertanggungan");

    p.status_pinjaman = 2;
    assert!(validate(&p, true).is_ok());
}

#[test]
fn installment_channel_must_be_one_to_four() {
    let mut p = valid_application();
    p.angsuran_via = 0;
    assert_invalid(&p, "angsuran_via");
}

#[test]
fn account_debit_channel_requires_account_number() {
    let mut p = valid_application();
    p.angsuran_via = 2;
    p.nomor_rekening = None;
    assert_invalid(&p, "nomor_rekening");

    p.nomor_rekening = Some("1075000123".into());
    assert!(validate(&p, true).is_ok());
}

#[test]
fn payroll_channel_requires_unit_and_retirement_date() {
    let mut p = valid_application();
    p.angsuran_via = 3;
    p.nomor_unit = None;
    p.tanggal_pensiun = None;
    assert_invalid(&p, "nomor_unit");

    p.nomor_unit = Some("Dinas Pendidikan".into());
    p.tanggal_pensiun = Some(date(2030, 1, 1));
    assert!(validate(&p, true).is_ok());
}

#[test]
fn fixed_and_revolving_systems_require_repayment_source() {
    for system in ["bt", "rc"] {
        let mut p = valid_application();
        p.sistem_angsuran = system.into();
        assert_invalid(&p, "sumber_dana_pelunasan");

        p.sumber_dana_pelunasan = Some("Gaji bulanan".into());
        assert!(validate(&p, true).is_ok(), "{system}");
    }
}

#[test]
fn flat_system_forbids_repayment_source() {
    let mut p = valid_application();
    p.sumber_dana_pelunasan = Some("Gaji bulanan".into());
    assert_invalid(&p, "sumber_dana_pelunasan");

    p.sumber_dana_pelunasan = Some("   ".into());
    assert!(validate(&p, true).is_ok());
}

#[test]
fn collateral_ltv_must_be_one_to_four() {
    let mut p = valid_application();
    p.agunan_ltv = Some(0);
    assert_invalid(&p, "agunan_ltv");
}

#[test]
fn public_employee_credit_rejects_private_employee_collateral_codes() {
    let mut p = valid_application();
    p.tipe_kredit = 2;
    p.agunan_ltv = Some(3);
    assert_invalid(&p, "agunan_ltv");

    p.agunan_ltv = Some(2);
    assert!(validate(&p, true).is_ok());
}

#[test]
fn private_employee_credit_only_accepts_its_collateral_code() {
    let mut p = valid_application();
    p.tipe_kredit = 3;
    for ltv in [1, 2, 4] {
        p.agunan_ltv = Some(ltv);
        assert_invalid(&p, "agunan_ltv");
    }

    p.agunan_ltv = Some(3);
    assert!(validate(&p, true).is_ok());
}

#[test]
fn employee_loans_reject_sk_collateral_codes() {
    let mut p = valid_application();
    p.tipe_kredit = 7;
    for ltv in [1, 2, 3] {
        p.agunan_ltv = Some(ltv);
        assert_invalid(&p, "agunan_ltv");
    }

    p.agunan_ltv = Some(4);
    assert!(validate(&p, true).is_ok());
}

#[test]
fn account_officer_must_be_present() {
    let mut p = valid_application();
    p.ao = "  ".into();
    assert_invalid(&p, "ao");
}

#[test]
fn authority_level_must_be_one_of_the_enum_values() {
    let mut p = valid_application();
    p.kewenangan = 30;
    assert_invalid(&p, "kewenangan");

    for level in [10, 20, 40, 50] {
        p.kewenangan = level;
        assert!(validate(&p, true).is_ok(), "{level}");
    }
}

// --- body application and recompute ------------------------------------------

#[test]
fn apply_body_parses_a_full_create_request() {
    let mut p = blank();
    apply_body(&full_body(), &mut p, false).expect("apply body");

    assert_eq!(p.cif, "3303160707740009");
    assert_eq!(p.status_pinjaman, 1);
    assert_eq!(p.sistem_angsuran, "flat");
    assert_eq!(p.nominal_ajuan, dec("550000000"));
    assert_eq!(p.plafon, dec("550000000"));
    assert_eq!(p.suku_bunga, dec("9"));
    assert_eq!(p.provisi, dec("0.75"));
    assert_eq!(p.realisasi, Some(date(2026, 9, 16)));
    assert_eq!(p.biaya_administrasi, Decimal::ZERO);
    assert!(p.harga_pertanggungan.is_none());
    assert_eq!(p.kewenangan, 50);
}

#[test]
fn apply_body_partial_leaves_missing_fields_untouched() {
    let mut p = blank();
    p.ao = "OLD".into();
    apply_body(&obj(json!({"plafon": 1000})), &mut p, true).expect("apply body");

    assert_eq!(p.plafon, dec("1000"));
    assert_eq!(p.ao, "OLD");
    assert_eq!(p.nominal_ajuan, Decimal::ZERO);
}

#[test]
fn apply_body_full_requires_every_mandatory_field() {
    let mut p = blank();
    let err = apply_body(&obj(json!({})), &mut p, false).expect_err("missing field");
    assert!(has_field(&err, "id_debitur"));
}

#[test]
fn apply_body_rejects_non_16_digit_debtor_id() {
    let mut p = blank();
    let err =
        apply_body(&obj(json!({"id_debitur": "123"})), &mut p, true).expect_err("short debtor id");
    assert!(has_field(&err, "id_debitur"));

    let mut p = blank();
    apply_body(
        &obj(json!({"id_debitur": "3303160707740009"})),
        &mut p,
        true,
    )
    .expect("16 digit debtor id");
    assert_eq!(p.cif, "3303160707740009");
}

#[test]
fn apply_body_rejects_wrong_json_types() {
    let mut p = blank();
    let err = apply_body(&obj(json!({"nominal_ajuan": "550000000"})), &mut p, true)
        .expect_err("string money");
    assert!(has_field(&err, "nominal_ajuan"));

    let mut p = blank();
    let err =
        apply_body(&obj(json!({"realisasi": "16-09-2026"})), &mut p, true).expect_err("bad date");
    assert!(has_field(&err, "realisasi"));
}

#[test]
fn apply_body_clears_nullable_fields_on_explicit_null() {
    let mut p = blank();
    p.nomor_rekening = Some("x".into());
    p.harga_pertanggungan = Some(dec("1"));
    apply_body(
        &obj(json!({"nomor_rekening": null, "harga_pertanggungan": null})),
        &mut p,
        true,
    )
    .expect("apply body");

    assert!(p.nomor_rekening.is_none());
    assert!(p.harga_pertanggungan.is_none());
}

#[test]
fn recompute_derives_provision_installment_and_due_date() {
    let mut p = valid_application();
    p.realisasi = Some(date(2026, 9, 16));
    recompute(&mut p);

    assert_eq!(p.nominal_provisi, dec("4125000"));
    assert_eq!(p.angsuran_bunga, dec("4125000"));
    assert_eq!(p.angsuran_pokok, dec("22916700"));
    assert_eq!(p.jumlah_angsuran, dec("27041700"));
    assert_eq!(p.jatuh_tempo, Some(date(2028, 9, 16)));
}

#[test]
fn recompute_clears_due_date_without_disbursement() {
    let mut p = valid_application();
    p.realisasi = None;
    p.jatuh_tempo = Some(date(2028, 9, 16));
    recompute(&mut p);

    assert_eq!(p.jatuh_tempo, None);
}

// --- deviation parsing --------------------------------------------------------

#[test]
fn parse_deviation_requires_all_three_text_fields() {
    let m = obj(json!({
        "penyimpangan": "LTV di atas batas",
        "ketentuan": "Maksimal 75%",
        "dasar_pertimbangan": "Agunan memadai"
    }));
    let d = parse_deviation(&m, false, None).expect("create deviation");

    assert_eq!(d.penyimpangan, "LTV di atas batas");
    assert_eq!(d.ketentuan, "Maksimal 75%");
    assert_eq!(d.dasar_pertimbangan, "Agunan memadai");
    assert_eq!(d.urut, 0);
}

#[test]
fn parse_deviation_rejects_missing_or_blank_fields() {
    let m = obj(json!({"ketentuan": "x", "dasar_pertimbangan": "y"}));
    let err = parse_deviation(&m, false, None)
        .err()
        .expect("missing penyimpangan");
    assert!(has_field(&err, "penyimpangan"));

    let m = obj(json!({
        "penyimpangan": "  ",
        "ketentuan": "x",
        "dasar_pertimbangan": "y"
    }));
    let err = parse_deviation(&m, false, None).err().expect("blank field");
    assert!(has_field(&err, "penyimpangan"));
}

#[test]
fn parse_deviation_partial_update_keeps_existing_values() {
    let existing = deviation_fixture();
    let m = obj(json!({"ketentuan": "Maksimal 80%"}));
    let d = parse_deviation(&m, true, Some(&existing)).expect("update deviation");

    assert_eq!(d.ketentuan, "Maksimal 80%");
    assert_eq!(d.penyimpangan, existing.penyimpangan);
    assert_eq!(d.dasar_pertimbangan, existing.dasar_pertimbangan);
    assert_eq!(d.urut, existing.urut);
}

#[test]
fn parse_deviation_partial_update_without_current_requires_fields() {
    let m = obj(json!({"ketentuan": "x"}));
    let err = parse_deviation(&m, true, None)
        .err()
        .expect("no current row");
    assert!(has_field(&err, "penyimpangan"));
}

#[test]
fn parse_deviation_reads_and_rejects_order() {
    let m = obj(json!({
        "penyimpangan": "a",
        "ketentuan": "b",
        "dasar_pertimbangan": "c",
        "urut": 3
    }));
    assert_eq!(parse_deviation(&m, false, None).unwrap().urut, 3);

    let m = obj(json!({
        "penyimpangan": "a",
        "ketentuan": "b",
        "dasar_pertimbangan": "c",
        "urut": "3"
    }));
    assert!(parse_deviation(&m, false, None).is_err());
}

// --- calculation query helpers ------------------------------------------------

#[test]
fn query_money_trims_and_parses() {
    assert_eq!(
        query_money(Some(" 550000000 ".into()), "plafon").unwrap(),
        dec("550000000")
    );
    assert_eq!(
        query_money(Some("0.75".into()), "provisi").unwrap(),
        dec("0.75")
    );
}

#[test]
fn query_money_rejects_missing_blank_and_non_numeric() {
    let missing = query_money(None, "plafon").expect_err("missing plafon");
    assert!(has_field(&missing, "plafon"));

    let blank = query_money(Some("  ".into()), "plafon").expect_err("blank plafon");
    assert!(has_field(&blank, "plafon"));

    let text = query_money(Some("abc".into()), "provisi").expect_err("non numeric");
    assert!(has_field(&text, "provisi"));
}

#[test]
fn query_int_parses_whole_numbers_only() {
    assert_eq!(query_int(Some("24".into()), "jangka_waktu").unwrap(), 24);
    let decimal = query_int(Some("24.5".into()), "jangka_waktu").expect_err("decimal term");
    assert!(has_field(&decimal, "jangka_waktu"));
    assert!(query_int(None, "jangka_waktu").is_err());
}

// --- pagination ---------------------------------------------------------------

#[test]
fn page_params_resolve_defaults_and_offset() {
    let p = PageParams::default().resolve().expect("defaults");
    assert_eq!((p.page, p.per_page, p.offset), (1, 25, 0));

    let p = PageParams {
        page: Some(3),
        per_page: Some(10),
    }
    .resolve()
    .expect("explicit");
    assert_eq!((p.page, p.per_page, p.offset), (3, 10, 20));
}

#[test]
fn page_params_reject_zero_and_out_of_range() {
    assert!(
        PageParams {
            page: Some(0),
            per_page: None
        }
        .resolve()
        .is_err()
    );
    assert!(
        PageParams {
            page: None,
            per_page: Some(0)
        }
        .resolve()
        .is_err()
    );
    assert!(
        PageParams {
            page: None,
            per_page: Some(201)
        }
        .resolve()
        .is_err()
    );
    assert!(
        PageParams {
            page: None,
            per_page: Some(200)
        }
        .resolve()
        .is_ok()
    );
}

// --- routes (validation runs before any database access) ---------------------

#[tokio::test]
async fn provision_endpoint_returns_reference_value() {
    let app = common::lazy_app();
    let reply = get_with_token(
        &app,
        "/api/v1/permohonan/kalkulasi/provisi?plafon=550000000&provisi=0.75",
    )
    .await;

    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.json()["nominal_provisi"].as_f64(), Some(4125000.0));
}

#[tokio::test]
async fn provision_endpoint_rejects_missing_and_out_of_range() {
    let app = common::lazy_app();

    let missing = get_with_token(&app, "/api/v1/permohonan/kalkulasi/provisi?provisi=0.75").await;
    assert_eq!(missing.status, StatusCode::BAD_REQUEST);
    assert_eq!(missing.error_code(), Some("VALIDATION_ERROR"));
    assert!(missing.json()["error"]["fields"].get("plafon").is_some());

    let negative = get_with_token(
        &app,
        "/api/v1/permohonan/kalkulasi/provisi?plafon=-1&provisi=0.75",
    )
    .await;
    assert_eq!(negative.status, StatusCode::BAD_REQUEST);
    assert!(negative.json()["error"]["fields"].get("plafon").is_some());

    let too_high = get_with_token(
        &app,
        "/api/v1/permohonan/kalkulasi/provisi?plafon=1000&provisi=100",
    )
    .await;
    assert_eq!(too_high.status, StatusCode::BAD_REQUEST);
    assert!(too_high.json()["error"]["fields"].get("provisi").is_some());
}

#[tokio::test]
async fn installment_endpoint_returns_reference_values() {
    let app = common::lazy_app();
    let reply = get_with_token(
        &app,
        "/api/v1/permohonan/kalkulasi/angsuran?plafon=550000000&jangka_waktu=24&suku_bunga=9&sistem_angsuran=flat",
    )
    .await;

    assert_eq!(reply.status, StatusCode::OK);
    let body = reply.json();
    assert_eq!(body["angsuran_bunga"].as_f64(), Some(4125000.0));
    assert_eq!(body["angsuran_pokok"].as_f64(), Some(22916700.0));
    assert_eq!(body["jumlah_angsuran"].as_f64(), Some(27041700.0));
    assert_eq!(body["sistem_angsuran"], json!("flat"));
}

#[tokio::test]
async fn installment_endpoint_validates_term_rate_and_system() {
    let app = common::lazy_app();

    let term = get_with_token(
        &app,
        "/api/v1/permohonan/kalkulasi/angsuran?plafon=1000&jangka_waktu=601&suku_bunga=9&sistem_angsuran=flat",
    )
    .await;
    assert_eq!(term.status, StatusCode::BAD_REQUEST);
    assert!(term.json()["error"]["fields"].get("jangka_waktu").is_some());

    let rate = get_with_token(
        &app,
        "/api/v1/permohonan/kalkulasi/angsuran?plafon=1000&jangka_waktu=12&suku_bunga=100&sistem_angsuran=flat",
    )
    .await;
    assert_eq!(rate.status, StatusCode::BAD_REQUEST);
    assert!(rate.json()["error"]["fields"].get("suku_bunga").is_some());

    let system = get_with_token(
        &app,
        "/api/v1/permohonan/kalkulasi/angsuran?plafon=1000&jangka_waktu=12&suku_bunga=9&sistem_angsuran=mingguan",
    )
    .await;
    assert_eq!(system.status, StatusCode::BAD_REQUEST);
    assert!(
        system.json()["error"]["fields"]
            .get("sistem_angsuran")
            .is_some()
    );

    let missing = get_with_token(
        &app,
        "/api/v1/permohonan/kalkulasi/angsuran?plafon=1000&jangka_waktu=12&suku_bunga=9",
    )
    .await;
    assert_eq!(missing.status, StatusCode::BAD_REQUEST);
    assert!(
        missing.json()["error"]["fields"]
            .get("sistem_angsuran")
            .is_some()
    );
}

#[tokio::test]
async fn due_date_endpoint_returns_reference_value() {
    let app = common::lazy_app();
    let reply = get_with_token(
        &app,
        "/api/v1/permohonan/kalkulasi/jatuh-tempo?realisasi=2026-09-16&jangka_waktu=24",
    )
    .await;

    assert_eq!(reply.status, StatusCode::OK);
    assert_eq!(reply.json()["jatuh_tempo"], json!("2028-09-16"));
}

#[tokio::test]
async fn due_date_endpoint_validates_realization_date_and_term() {
    let app = common::lazy_app();

    let bad_date = get_with_token(
        &app,
        "/api/v1/permohonan/kalkulasi/jatuh-tempo?realisasi=16-09-2026&jangka_waktu=24",
    )
    .await;
    assert_eq!(bad_date.status, StatusCode::BAD_REQUEST);
    assert!(
        bad_date.json()["error"]["fields"]
            .get("realisasi")
            .is_some()
    );

    let bad_term = get_with_token(
        &app,
        "/api/v1/permohonan/kalkulasi/jatuh-tempo?realisasi=2026-09-16&jangka_waktu=0",
    )
    .await;
    assert_eq!(bad_term.status, StatusCode::BAD_REQUEST);
    assert!(
        bad_term.json()["error"]["fields"]
            .get("jangka_waktu")
            .is_some()
    );
}

#[tokio::test]
async fn list_endpoint_validates_pagination_before_querying() {
    let app = common::lazy_app();

    let page = get_with_token(&app, "/api/v1/permohonan?page=0").await;
    assert_eq!(page.status, StatusCode::BAD_REQUEST);
    assert!(page.json()["error"]["fields"].get("page").is_some());

    let per_page = get_with_token(&app, "/api/v1/permohonan?per_page=0").await;
    assert_eq!(per_page.status, StatusCode::BAD_REQUEST);
    assert!(per_page.json()["error"]["fields"].get("per_page").is_some());
}

#[tokio::test]
async fn list_endpoint_validates_status_and_authority_filters() {
    let app = common::lazy_app();

    let status = get_with_token(&app, "/api/v1/permohonan?status=SELESAI").await;
    assert_eq!(status.status, StatusCode::BAD_REQUEST);
    assert!(status.json()["error"]["fields"].get("status").is_some());

    let authority = get_with_token(&app, "/api/v1/permohonan?kewenangan=30").await;
    assert_eq!(authority.status, StatusCode::BAD_REQUEST);
    assert!(
        authority.json()["error"]["fields"]
            .get("kewenangan")
            .is_some()
    );
}

#[tokio::test]
async fn calculation_endpoint_requires_auth() {
    let app = common::lazy_app();
    let reply = common::get(
        &app,
        "/api/v1/permohonan/kalkulasi/provisi?plafon=1000&provisi=1",
    )
    .await;

    assert_eq!(reply.status, StatusCode::UNAUTHORIZED);
    assert_eq!(reply.error_code(), Some("UNAUTHORIZED"));
}

const STATUS_PATH: &str = "/api/v1/permohonan/107520260715165802/status";

#[tokio::test]
async fn status_update_validates_target_before_loading() {
    let app = common::lazy_app();

    let missing = send_as(&app, Method::POST, STATUS_PATH, Some(json!({})), "AO").await;
    assert_eq!(missing.status, StatusCode::BAD_REQUEST);
    assert!(missing.json()["error"]["fields"].get("status").is_some());

    let unknown = send_as(
        &app,
        Method::POST,
        STATUS_PATH,
        Some(json!({"status": "SELESAI"})),
        "AO",
    )
    .await;
    assert_eq!(unknown.status, StatusCode::BAD_REQUEST);
    assert!(unknown.json()["error"]["fields"].get("status").is_some());
}

#[tokio::test]
async fn status_approval_requires_a_privileged_role() {
    let app = common::lazy_app();
    let reply = send_as(
        &app,
        Method::POST,
        STATUS_PATH,
        Some(json!({"status": "PERSETUJUAN_KOMITE"})),
        "AO",
    )
    .await;

    assert_eq!(reply.status, StatusCode::FORBIDDEN);
    assert_eq!(reply.error_code(), Some("FORBIDDEN"));
}

#[tokio::test]
async fn status_rejection_and_cancellation_require_ao() {
    let app = common::lazy_app();
    let rejected = send_as(
        &app,
        Method::POST,
        STATUS_PATH,
        Some(json!({"status": "DITOLAK", "alasan": "Agunan kurang"})),
        "KOMITE",
    )
    .await;
    assert_eq!(rejected.status, StatusCode::FORBIDDEN);

    let cancelled = send_as(
        &app,
        Method::POST,
        STATUS_PATH,
        Some(json!({"status": "BATAL", "alasan": "Debitur membatalkan"})),
        "KOMITE",
    )
    .await;
    assert_eq!(cancelled.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn submit_requires_ao_or_kepala_cabang() {
    let app = common::lazy_app();
    let reply = send_as(
        &app,
        Method::POST,
        "/api/v1/permohonan/107520260715165802/ajukan",
        Some(json!({})),
        "KOMITE",
    )
    .await;

    assert_eq!(reply.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn delete_requires_admin_exactly() {
    let app = common::lazy_app();
    let reply = send_as(
        &app,
        Method::DELETE,
        "/api/v1/permohonan/107520260715165802",
        None,
        "AO",
    )
    .await;

    assert_eq!(reply.status, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn create_requires_a_creating_role_and_an_office_for_admin() {
    let app = common::lazy_app();

    let denied = send_as(
        &app,
        Method::POST,
        "/api/v1/permohonan",
        Some(json!({})),
        "KOMITE",
    )
    .await;
    assert_eq!(denied.status, StatusCode::FORBIDDEN);

    let admin_without_office = send_as(
        &app,
        Method::POST,
        "/api/v1/permohonan",
        Some(json!({})),
        "ADMIN",
    )
    .await;
    assert_eq!(admin_without_office.status, StatusCode::BAD_REQUEST);
    assert!(
        admin_without_office.json()["error"]["fields"]
            .get("kode_kantor")
            .is_some()
    );
}

#[tokio::test]
async fn patch_rejects_computed_fields_before_loading() {
    let app = common::lazy_app();
    let reply = send_as(
        &app,
        Method::PATCH,
        "/api/v1/permohonan/107520260715165802",
        Some(json!({"nominal_provisi": 1})),
        "AO",
    )
    .await;

    assert_eq!(reply.status, StatusCode::BAD_REQUEST);
    assert!(
        reply.json()["error"]["fields"]
            .get("nominal_provisi")
            .is_some()
    );
}

#[tokio::test]
async fn deviation_mutations_require_ao_or_kepala_cabang() {
    let app = common::lazy_app();

    let create = send_as(
        &app,
        Method::POST,
        "/api/v1/permohonan/107520260715165802/deviasi",
        Some(json!({})),
        "KOMITE",
    )
    .await;
    assert_eq!(create.status, StatusCode::FORBIDDEN);

    let update = send_as(
        &app,
        Method::PATCH,
        "/api/v1/deviasi/7",
        Some(json!({"ketentuan": "Maksimal 75%"})),
        "KOMITE",
    )
    .await;
    assert_eq!(update.status, StatusCode::FORBIDDEN);

    let delete = send_as(&app, Method::DELETE, "/api/v1/deviasi/7", None, "KOMITE").await;
    assert_eq!(delete.status, StatusCode::FORBIDDEN);
}
