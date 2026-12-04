//! Unit coverage for the `collateral` (agunan) module, exercised through the
//! pure helpers and DTOs it re-exports. No database, S3, clock or network.

// `tests/common` is a frozen harness; this only silences its pre-existing
// unused-assignment warning so `-D warnings` can gate this target.
#[allow(unused_assignments)]
mod common;

use analisa_kredit::error::{ApiError, Code};
use analisa_kredit::modules::collateral::{
    CollateralRow, DATE_FIELDS, Field, KindOut, ListOut, ListRow, OptionItem, PhotoOut,
    RelationInput, RelationOut, Section, Totals, body_str, child_table, dec_value, detail_dec,
    detail_payload, f64v, field_err, format_summary, non_empty, object_field, or_default,
    parent_values, parse_relation, relation_payload, require_detail, sections_for, shape_of,
    validate_detail, validate_relation,
};
use analisa_kredit::shared::pagination::PageParams;
use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde_json::{Map, Value, json};

fn dec(s: &str) -> Decimal {
    s.parse().expect("valid decimal literal")
}

fn obj(value: Value) -> Map<String, Value> {
    value.as_object().expect("json object").clone()
}

fn date(y: i32, m: u32, d: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, d).expect("valid date")
}

fn field_of<'a>(err: &'a ApiError, key: &str) -> Option<&'a Value> {
    err.fields.as_ref().and_then(|fields| fields.get(key))
}

fn find_field<'a>(section: &'a Section, name: &str) -> &'a Field {
    section
        .fields
        .iter()
        .find(|field| field.name == name)
        .unwrap_or_else(|| panic!("field {name} missing from {}", section.judul))
}

fn option_codes(options: &[OptionItem]) -> Vec<&str> {
    options.iter().map(|option| option.kode).collect()
}

fn rel(
    binding: &str,
    rank: Option<i16>,
    binding_value: Option<Decimal>,
    notary: Option<&str>,
    guarantor_id: Option<&str>,
) -> RelationInput {
    RelationInput {
        nilai_diagunkan: Some(dec("100")),
        pengikatan: Some(binding.to_string()),
        peringkat: rank,
        nilai_pengikatan: binding_value,
        notaris: notary.map(str::to_string),
        id_penjamin: guarantor_id.map(str::to_string),
    }
}

fn assert_detail_error(shape: &str, detail: &Map<String, Value>, key: &str, message: &str) {
    let err = validate_detail(shape, detail).expect_err("expected detail validation error");
    assert_eq!(err.code, Code::Validation, "code for {key}");
    assert_eq!(field_of(&err, key), Some(&json!(message)), "field {key}");
}

fn blank_row() -> ListRow {
    ListRow {
        id_agunan: "AGN-SYN-001".into(),
        legacy_id_agunan: None,
        kode_jenis: "602".into(),
        nama_jenis: "SHM Bangunan".into(),
        kelompok: "TANAH_BANGUNAN".into(),
        nilai_pasar: dec("552500000"),
        nilai_bank: dec("442000000"),
        nilai_appraisal_pasar: Decimal::ZERO,
        nilai_appraisal_likuidasi: Decimal::ZERO,
        nilai_diagunkan: dec("442000000"),
        jumlah_kredit: 1,
        jumlah_foto: 0,
        nomor_sertifikat: None,
        luas_tanah: None,
        alamat: None,
        rt: None,
        rw: None,
        tanah_atas_nama: None,
        desa: None,
        kecamatan: None,
        kabupaten: None,
        provinsi: None,
        nomor_polisi: None,
        merk: None,
        tipe: None,
        tahun_pembuatan: None,
        kendaraan_atas_nama: None,
        kios_nomor: None,
        kios_lokasi: None,
        kios_atas_nama: None,
        sk_nomor: None,
        sk_tanggal: None,
        golongan_jabatan: None,
        sk_atas_nama: None,
        nomor_rekening: None,
        cc_atas_nama: None,
    }
}

fn collateral_row(legacy: Option<&str>) -> CollateralRow {
    CollateralRow {
        id_agunan: "AGN-990020260101000001-001".into(),
        legacy_id_agunan: legacy.map(str::to_string),
        kode_jenis: "602".into(),
        nama_jenis: "SHM Bangunan".into(),
        bentuk: shape_of("TANAH_BANGUNAN", "602"),
        ringkasan: "SHM Bangunan No. SYN-SHM-001".into(),
        nilai_pasar: dec("552500000.00"),
        nilai_bank: dec("442000000.00"),
        nilai_appraisal_pasar: Decimal::ZERO,
        nilai_appraisal_likuidasi: Decimal::ZERO,
        nilai_diagunkan: dec("442000000.00"),
        paripasu: true,
        status: "DIAGUNKAN",
        jumlah_foto: 5,
    }
}

// ---------------------------------------------------------------- shape/kind
#[test]
fn shape_mapping_follows_group_and_code() {
    assert_eq!(shape_of("TABUNGAN", "201"), "TABUNGAN_DEPOSITO");
    assert_eq!(shape_of("DEPOSITO", "202"), "TABUNGAN_DEPOSITO");
    assert_eq!(shape_of("KENDARAAN", "501"), "KENDARAAN");
    assert_eq!(shape_of("TANAH_BANGUNAN", "602"), "TANAH_BANGUNAN");
    assert_eq!(shape_of("KIOS", "608"), "KIOS");
    assert_eq!(shape_of("SK", "802"), "SK");
    assert_eq!(shape_of("SK", "812"), "IJAZAH");
    assert_eq!(shape_of("SPH", "821"), "SK");
}

#[test]
fn seed_kind_codes_select_their_form_shape_and_detail_table() {
    let cases = [
        (
            "201",
            "TABUNGAN",
            "TABUNGAN_DEPOSITO",
            "agunan_cash_collateral",
        ),
        (
            "202",
            "DEPOSITO",
            "TABUNGAN_DEPOSITO",
            "agunan_cash_collateral",
        ),
        ("501", "KENDARAAN", "KENDARAAN", "agunan_kendaraan"),
        ("514", "KENDARAAN", "KENDARAAN", "agunan_kendaraan"),
        ("601", "TANAH_BANGUNAN", "TANAH_BANGUNAN", "agunan_tanah"),
        ("602", "TANAH_BANGUNAN", "TANAH_BANGUNAN", "agunan_tanah"),
        ("608", "KIOS", "KIOS", "agunan_kios"),
        ("611", "TANAH_BANGUNAN", "TANAH_BANGUNAN", "agunan_tanah"),
        ("621", "TANAH_BANGUNAN", "TANAH_BANGUNAN", "agunan_tanah"),
        ("627", "TANAH_BANGUNAN", "TANAH_BANGUNAN", "agunan_tanah"),
        ("801", "SK", "SK", "agunan_sk"),
        ("802", "SK", "SK", "agunan_sk"),
        ("811", "SK", "SK", "agunan_sk"),
        ("812", "SK", "IJAZAH", "agunan_sk"),
        ("816", "SK", "SK", "agunan_sk"),
        ("817", "SK", "SK", "agunan_sk"),
        ("819", "SK", "SK", "agunan_sk"),
        ("821", "SPH", "SK", "agunan_sk"),
    ];
    for (code, group, shape, table) in cases {
        assert_eq!(shape_of(group, code), shape, "shape for {code}");
        assert_eq!(child_table(shape), table, "table for {code}");
    }
}

#[test]
fn child_table_falls_back_to_sk_for_unknown_shapes() {
    assert_eq!(child_table("SK"), "agunan_sk");
    assert_eq!(child_table("IJAZAH"), "agunan_sk");
    assert_eq!(child_table("SPH"), "agunan_sk");
    assert_eq!(child_table("TIDAK_DIKENAL"), "agunan_sk");
}

#[test]
fn kind_out_serializes_the_agn1_row_shape() {
    let out = KindOut {
        kode: "602".into(),
        nama: "SHM Bangunan".into(),
        bentuk: shape_of("TANAH_BANGUNAN", "602"),
    };
    assert_eq!(
        serde_json::to_value(&out).unwrap(),
        json!({"kode": "602", "nama": "SHM Bangunan", "bentuk": "TANAH_BANGUNAN"})
    );
}

// ------------------------------------------------------------------- decimal
#[test]
fn dec_value_parses_json_numbers_and_numeric_strings() {
    assert_eq!(dec_value(&json!(552500000)), Some(dec("552500000")));
    assert_eq!(dec_value(&json!("442000000")), Some(dec("442000000")));
    assert_eq!(dec_value(&json!(" 0.75 ")), Some(dec("0.75")));
    assert_eq!(dec_value(&json!(-1.5)), Some(dec("-1.5")));
}

#[test]
fn dec_value_rejects_formatted_rupiah_and_non_numbers() {
    assert_eq!(dec_value(&json!("550,000,000")), None);
    assert_eq!(dec_value(&json!("Rp 550000000")), None);
    assert_eq!(dec_value(&json!(true)), None);
    assert_eq!(dec_value(&Value::Null), None);
    assert_eq!(dec_value(&json!({"nilai": 1})), None);
}

#[test]
fn detail_dec_reads_present_numeric_keys_only() {
    let detail = obj(json!({
        "nilai_pasar": 300000000,
        "nilai_bank": "240000000",
        "luas_tanah": "12.5",
        "tahun_pembuatan": 2020,
    }));
    assert_eq!(detail_dec(&detail, "nilai_pasar"), Some(dec("300000000")));
    assert_eq!(detail_dec(&detail, "nilai_bank"), Some(dec("240000000")));
    assert_eq!(detail_dec(&detail, "luas_tanah"), Some(dec("12.5")));
    assert_eq!(detail_dec(&detail, "tahun_pembuatan"), Some(dec("2020")));
    assert_eq!(detail_dec(&detail, "nominal_blokir"), None);
}

#[test]
fn f64v_keeps_cent_precision_for_money_output() {
    assert_eq!(f64v(dec("442000000.25")), 442000000.25);
    assert_eq!(f64v(dec("0.75")), 0.75);
}

#[test]
fn field_err_builds_a_validation_error_with_the_field_map() {
    let err = field_err("luas_tanah", "wajib dan harus lebih dari 0");
    assert_eq!(err.code, Code::Validation);
    assert_eq!(err.message, "luas_tanah: wajib dan harus lebih dari 0");
    assert_eq!(
        field_of(&err, "luas_tanah"),
        Some(&json!("wajib dan harus lebih dari 0"))
    );
}

#[test]
fn non_empty_trims_and_discards_blank_options() {
    assert_eq!(non_empty(&None), None);
    assert_eq!(non_empty(&Some("   ".into())), None);
    assert_eq!(non_empty(&Some(" 99000001 ".into())), Some("99000001"));
}

// ---------------------------------------------------------------- relasi rules
#[test]
fn relation_rules_1_to_4() {
    let d = |v: i64| Decimal::from(v);
    assert!(validate_relation(&rel("01", None, Some(d(1)), Some("N"), Some("P"))).is_err());
    assert!(validate_relation(&rel("02", Some(1), None, None, Some("P"))).is_err());
    assert!(validate_relation(&rel("01", Some(1), None, Some("N"), Some("P"))).is_err());
    assert!(validate_relation(&rel("03", None, Some(d(1)), None, Some("P"))).is_err());
    assert!(validate_relation(&rel("02", None, None, None, None)).is_err());
    assert!(validate_relation(&rel("01", Some(1), Some(d(1)), Some("N"), Some("P"))).is_ok());
    assert!(validate_relation(&rel("02", None, None, None, Some("P"))).is_ok());
}

#[test]
fn relation_requires_positive_nilai_diagunkan() {
    let mut input = rel("02", None, None, None, Some("99000001"));
    input.nilai_diagunkan = None;
    let err = validate_relation(&input).unwrap_err();
    assert_eq!(err.code, Code::Validation);
    assert_eq!(
        field_of(&err, "nilai_diagunkan"),
        Some(&json!("wajib diisi"))
    );

    for bad in ["0", "-1"] {
        input.nilai_diagunkan = Some(dec(bad));
        let err = validate_relation(&input).unwrap_err();
        assert_eq!(
            field_of(&err, "nilai_diagunkan"),
            Some(&json!("harus lebih dari 0")),
            "nilai_diagunkan={bad}"
        );
    }
}

#[test]
fn relation_binding_01_requires_rank_binding_value_and_notary() {
    let mut input = rel(
        "01",
        None,
        Some(dec("1")),
        Some("Notaris Contoh"),
        Some("99000001"),
    );
    let err = validate_relation(&input).unwrap_err();
    assert_eq!(
        field_of(&err, "peringkat"),
        Some(&json!("wajib untuk pengikatan 01"))
    );

    input.peringkat = Some(1);
    input.nilai_pengikatan = None;
    let err = validate_relation(&input).unwrap_err();
    assert_eq!(
        field_of(&err, "nilai_pengikatan"),
        Some(&json!("wajib diisi"))
    );

    input.nilai_pengikatan = Some(dec("1"));
    input.notaris = None;
    let err = validate_relation(&input).unwrap_err();
    assert_eq!(field_of(&err, "notaris"), Some(&json!("wajib diisi")));

    input.notaris = Some("Notaris Contoh".into());
    assert!(validate_relation(&input).is_ok());
}

#[test]
fn relation_non_01_forbids_rank() {
    let input = rel("02", Some(1), None, None, Some("99000001"));
    let err = validate_relation(&input).unwrap_err();
    assert_eq!(
        field_of(&err, "peringkat"),
        Some(&json!("harus kosong bila pengikatan bukan 01"))
    );
}

#[test]
fn relation_bindings_03_04_05_require_binding_value_and_notary() {
    for binding in ["03", "04", "05"] {
        let mut input = rel(binding, None, None, None, Some("99000001"));
        let err = validate_relation(&input).unwrap_err();
        assert_eq!(
            field_of(&err, "nilai_pengikatan"),
            Some(&json!("wajib diisi")),
            "binding {binding}"
        );

        input.nilai_pengikatan = Some(dec("1"));
        let err = validate_relation(&input).unwrap_err();
        assert_eq!(
            field_of(&err, "notaris"),
            Some(&json!("wajib diisi")),
            "binding {binding}"
        );

        input.notaris = Some("Notaris Contoh".into());
        assert!(validate_relation(&input).is_ok(), "binding {binding}");
    }
}

#[test]
fn relation_other_bindings_keep_secured_fields_optional() {
    assert!(validate_relation(&rel("02", None, None, None, Some("99000001"))).is_ok());
    assert!(validate_relation(&rel("99", None, None, None, Some("99000001"))).is_ok());
    assert!(validate_relation(&rel("99", Some(2), None, None, Some("99000001"))).is_err());
}

#[test]
fn relation_requires_a_non_blank_guarantor_id() {
    for bad in [None, Some(""), Some("   ")] {
        let err = validate_relation(&rel("02", None, None, None, bad)).unwrap_err();
        assert_eq!(
            field_of(&err, "id_penjamin"),
            Some(&json!("wajib diisi")),
            "guarantor {bad:?}"
        );
    }
}

#[test]
fn relation_trims_binding_and_rejects_blank_notary_or_guarantor() {
    let mut input = rel(
        " 01 ",
        Some(1),
        Some(dec("1")),
        Some("  Notaris Contoh  "),
        Some(" 99000001 "),
    );
    assert!(validate_relation(&input).is_ok());

    input.notaris = Some("   ".into());
    let err = validate_relation(&input).unwrap_err();
    assert_eq!(field_of(&err, "notaris"), Some(&json!("wajib diisi")));

    input.notaris = Some("Notaris Contoh".into());
    input.id_penjamin = Some("\t ".into());
    let err = validate_relation(&input).unwrap_err();
    assert_eq!(field_of(&err, "id_penjamin"), Some(&json!("wajib diisi")));
}

// --------------------------------------------------------------- detail rules
fn tanah_detail() -> Map<String, Value> {
    obj(json!({
        "nomor_sertifikat": "SYN-SHM-001",
        "atas_nama": "Pemilik Contoh",
        "luas_tanah": 100,
    }))
}

fn kendaraan_detail() -> Map<String, Value> {
    obj(json!({
        "nomor_polisi": "B 1234 SYN",
        "merk": "Merk Contoh",
        "tipe": "Tipe Contoh",
        "atas_nama": "Pemilik Contoh",
        "nomor_mesin": "MESIN-SYN-001",
        "tahun_pembuatan": 2020,
    }))
}

fn sk_detail() -> Map<String, Value> {
    obj(json!({
        "nomor": "SK-SYN-001",
        "tanggal": "2026-08-17",
        "atas_nama": "Pemilik Contoh",
    }))
}

#[test]
fn detail_tanah_requires_certificate_owner_and_positive_area() {
    assert!(validate_detail("TANAH_BANGUNAN", &tanah_detail()).is_ok());

    for key in ["nomor_sertifikat", "atas_nama"] {
        let mut detail = tanah_detail();
        detail.remove(key);
        assert_detail_error("TANAH_BANGUNAN", &detail, key, "wajib diisi");
    }

    for bad in [json!(0), json!(-1), json!(null)] {
        let mut detail = tanah_detail();
        detail.insert("luas_tanah".into(), bad.clone());
        assert_detail_error(
            "TANAH_BANGUNAN",
            &detail,
            "luas_tanah",
            "wajib dan harus lebih dari 0",
        );
    }

    let mut detail = tanah_detail();
    detail.insert("luas_tanah".into(), json!("12.5"));
    assert!(validate_detail("TANAH_BANGUNAN", &detail).is_ok());
}

#[test]
fn detail_kendaraan_requires_identity_and_a_year_between_1900_and_2100() {
    assert!(validate_detail("KENDARAAN", &kendaraan_detail()).is_ok());

    for key in ["nomor_polisi", "merk", "tipe", "atas_nama", "nomor_mesin"] {
        let mut detail = kendaraan_detail();
        detail.remove(key);
        assert_detail_error("KENDARAAN", &detail, key, "wajib diisi");
    }

    for bad in [json!(1899), json!(2101), json!(null)] {
        let mut detail = kendaraan_detail();
        detail.insert("tahun_pembuatan".into(), bad.clone());
        assert_detail_error("KENDARAAN", &detail, "tahun_pembuatan", "harus 1900..2100");
    }

    for good in [1900, 2100] {
        let mut detail = kendaraan_detail();
        detail.insert("tahun_pembuatan".into(), json!(good));
        assert!(validate_detail("KENDARAAN", &detail).is_ok(), "year {good}");
    }
}

#[test]
fn detail_kios_requires_number_location_and_owner() {
    let mut detail = obj(json!({
        "nomor": "K-01",
        "lokasi": "Blok A",
        "atas_nama": "Pemilik Contoh",
    }));
    assert!(validate_detail("KIOS", &detail).is_ok());
    for key in ["nomor", "lokasi", "atas_nama"] {
        let mut broken = detail.clone();
        broken.remove(key);
        assert_detail_error("KIOS", &broken, key, "wajib diisi");
    }
    detail.insert("nomor".into(), json!("   "));
    assert_detail_error("KIOS", &detail, "nomor", "wajib diisi");
}

#[test]
fn detail_tabungan_requires_account_identity_and_positive_block_amount() {
    let mut detail = obj(json!({
        "jenis_rekening": "211",
        "nomor_rekening": "SYN-REK-001",
        "atas_nama": "Pemilik Contoh",
        "nominal_blokir": 1000000,
    }));
    assert!(validate_detail("TABUNGAN_DEPOSITO", &detail).is_ok());

    for key in ["jenis_rekening", "nomor_rekening", "atas_nama"] {
        let mut broken = detail.clone();
        broken.remove(key);
        assert_detail_error("TABUNGAN_DEPOSITO", &broken, key, "wajib diisi");
    }

    for bad in [json!(0), json!(-1), json!(null)] {
        detail.insert("nominal_blokir".into(), bad);
        assert_detail_error(
            "TABUNGAN_DEPOSITO",
            &detail,
            "nominal_blokir",
            "wajib dan harus lebih dari 0",
        );
    }
}

#[test]
fn detail_ijazah_requires_all_six_identity_fields() {
    let mut detail = obj(json!({
        "nomor": "IJ-SYN-001",
        "tanggal": "2026-08-17",
        "kelulusan": "2026",
        "atas_nama": "Pemilik Contoh",
        "dikeluarkan_oleh": "Sekolah Contoh",
        "disahkan_oleh": "Dinas Contoh",
    }));
    assert!(validate_detail("IJAZAH", &detail).is_ok());

    for key in [
        "nomor",
        "tanggal",
        "kelulusan",
        "atas_nama",
        "dikeluarkan_oleh",
        "disahkan_oleh",
    ] {
        let mut broken = detail.clone();
        broken.remove(key);
        assert_detail_error("IJAZAH", &broken, key, "wajib diisi");
    }

    detail.insert("tanggal".into(), json!("17-08-2026"));
    assert_detail_error("IJAZAH", &detail, "tanggal", "harus tanggal YYYY-MM-DD");
}

#[test]
fn detail_sk_is_the_default_shape_and_requires_number_date_and_owner() {
    assert!(validate_detail("SK", &sk_detail()).is_ok());
    assert!(validate_detail("TIDAK_DIKENAL", &sk_detail()).is_ok());

    for key in ["nomor", "tanggal", "atas_nama"] {
        let mut broken = sk_detail();
        broken.remove(key);
        assert_detail_error("SK", &broken, key, "wajib diisi");
    }

    let mut broken = sk_detail();
    broken.insert("tanggal".into(), json!("2026-13-01"));
    assert_detail_error("SK", &broken, "tanggal", "harus tanggal YYYY-MM-DD");
}

#[test]
fn detail_rejects_every_optional_date_field_when_malformed() {
    for key in DATE_FIELDS {
        let mut detail = sk_detail();
        detail.insert(key.to_string(), json!("17-08-2026"));
        assert_detail_error("SK", &detail, key, "harus tanggal YYYY-MM-DD");
    }

    let mut numeric = sk_detail();
    numeric.insert("tanggal_sertifikat".into(), json!(20260817));
    assert_detail_error(
        "SK",
        &numeric,
        "tanggal_sertifikat",
        "harus tanggal YYYY-MM-DD",
    );

    let mut nulled = sk_detail();
    nulled.insert("tanggal_sertifikat".into(), Value::Null);
    assert!(validate_detail("SK", &nulled).is_ok());

    let mut valid = sk_detail();
    valid.insert("tanggal_sertifikat".into(), json!("2026-08-17"));
    assert!(validate_detail("SK", &valid).is_ok());
}

#[test]
fn require_detail_trims_text_and_rejects_blank_or_non_text_values() {
    let mut detail = Map::new();
    assert!(require_detail(&detail, "nomor").is_err());

    detail.insert("nomor".into(), json!("  SYN-1  "));
    assert!(require_detail(&detail, "nomor").is_ok());

    detail.insert("nomor".into(), json!("   "));
    assert!(require_detail(&detail, "nomor").is_err());

    detail.insert("nomor".into(), json!(5));
    assert!(require_detail(&detail, "nomor").is_err());
}

// -------------------------------------------------------------- parent values
#[test]
fn tanah_parent_values_sum_market_and_set_bank_to_eighty_percent() {
    let detail = obj(json!({
        "nilai_pasar_tanah": 252500000,
        "nilai_bank_tanah": 111,
        "ada_bangunan": true,
        "nilai_pasar_bangunan": 300000000,
        "nilai_bank_bangunan": 222,
        "nilai_appraisal_pasar_tanah": 202000000,
        "nilai_appraisal_pasar_bangunan": 240000000,
        "nilai_appraisal_likuidasi_tanah": 150000000,
        "nilai_appraisal_likuidasi_bangunan": 200000000,
    }));
    let (market, bank, appraisal_pasar, appraisal_likuidasi) =
        parent_values("TANAH_BANGUNAN", &detail).unwrap();

    assert_eq!(market, dec("552500000"));
    assert_eq!(bank, dec("442000000"));
    assert_eq!(appraisal_pasar, dec("442000000"));
    assert_eq!(appraisal_likuidasi, dec("350000000"));
}

#[test]
fn tanah_without_building_ignores_building_values() {
    let detail = obj(json!({
        "nilai_pasar_tanah": 100000000,
        "nilai_pasar_bangunan": 999999999,
        "nilai_appraisal_pasar_tanah": 10000000,
        "nilai_appraisal_pasar_bangunan": 888888888,
        "nilai_appraisal_likuidasi_tanah": 5000000,
        "nilai_appraisal_likuidasi_bangunan": 777777777,
    }));
    let (market, bank, appraisal_pasar, appraisal_likuidasi) =
        parent_values("TANAH_BANGUNAN", &detail).unwrap();

    assert_eq!(market, dec("100000000"));
    assert_eq!(bank, dec("80000000"));
    assert_eq!(appraisal_pasar, dec("10000000"));
    assert_eq!(appraisal_likuidasi, dec("5000000"));
}

#[test]
fn tanah_bank_is_rounded_to_two_decimal_places() {
    let detail = obj(json!({"nilai_pasar_tanah": "123456789.01"}));
    let (market, bank, _, _) = parent_values("TANAH_BANGUNAN", &detail).unwrap();
    assert_eq!(market, dec("123456789.01"));
    assert_eq!(bank, dec("98765431.21"));
}

#[test]
fn non_tanah_parent_values_use_explicit_market_and_bank() {
    let detail = obj(json!({
        "nilai_pasar": 300000000,
        "nilai_bank": 200000000,
        "nilai_appraisal_pasar": 250000000,
        "nilai_appraisal_likuidasi": 180000000,
    }));
    let (market, bank, appraisal_pasar, appraisal_likuidasi) =
        parent_values("KENDARAAN", &detail).unwrap();

    assert_eq!(market, dec("300000000"));
    assert_eq!(bank, dec("200000000"));
    assert_eq!(appraisal_pasar, dec("250000000"));
    assert_eq!(appraisal_likuidasi, dec("180000000"));

    let minimal = obj(json!({"nilai_pasar": 1, "nilai_bank": 1}));
    let (_, _, appraisal_pasar, appraisal_likuidasi) =
        parent_values("KENDARAAN", &minimal).unwrap();
    assert_eq!(appraisal_pasar, Decimal::ZERO);
    assert_eq!(appraisal_likuidasi, Decimal::ZERO);
}

#[test]
fn non_tanah_parent_values_require_explicit_market_and_bank() {
    let err = parent_values("KENDARAAN", &obj(json!({"nilai_bank": 1}))).unwrap_err();
    assert_eq!(field_of(&err, "nilai_pasar"), Some(&json!("wajib diisi")));

    let err = parent_values("KENDARAAN", &obj(json!({"nilai_pasar": 1}))).unwrap_err();
    assert_eq!(field_of(&err, "nilai_bank"), Some(&json!("wajib diisi")));
}

#[test]
fn non_tanah_parent_values_reject_negative_money() {
    let err = parent_values(
        "KENDARAAN",
        &obj(json!({"nilai_pasar": -1, "nilai_bank": 1})),
    )
    .unwrap_err();
    assert_eq!(err.code, Code::Validation);
    assert_eq!(
        field_of(&err, "nilai_pasar"),
        Some(&json!("tidak boleh negatif"))
    );

    let err = parent_values(
        "KENDARAAN",
        &obj(json!({"nilai_pasar": 1, "nilai_bank": -1})),
    )
    .unwrap_err();
    assert_eq!(err.code, Code::Validation);
}

// --------------------------------------------------------------- detail payload
#[test]
fn detail_payload_tanah_adds_id_and_fills_only_missing_defaults() {
    let detail = obj(json!({
        "nomor_sertifikat": "SYN-SHM-001",
        "ada_bangunan": true,
        "nib": true,
        "fasilitas": ["listrik"],
    }));
    let payload = detail_payload("AGN-SYN-001", "TANAH_BANGUNAN", &detail);

    assert_eq!(payload["id_agunan"], json!("AGN-SYN-001"));
    assert_eq!(payload["ada_bangunan"], json!(true));
    assert_eq!(payload["nib"], json!(true));
    assert_eq!(payload["fasilitas"], json!(["listrik"]));
    assert_eq!(payload["luas_tanah_toleransi"], json!(false));
    assert_eq!(payload["luas_bangunan_toleransi"], json!(false));
    assert_eq!(payload["nilai_pasar_tanah"], json!(0));
    assert_eq!(payload["nilai_bank_tanah"], json!(0));
}

#[test]
fn detail_payload_non_tanah_adds_only_the_collateral_id() {
    let detail = obj(json!({"nomor_polisi": "B 1234 SYN"}));
    let payload = detail_payload("AGN-SYN-002", "KENDARAAN", &detail);

    assert_eq!(payload.len(), detail.len() + 1);
    assert_eq!(payload["id_agunan"], json!("AGN-SYN-002"));
    assert!(!payload.contains_key("nib"));
    assert!(!payload.contains_key("nilai_pasar_tanah"));
}

#[test]
fn or_default_replaces_only_absent_or_null_values() {
    let mut map = obj(json!({"ada_bangunan": false, "nib": null}));
    or_default(&mut map, "ada_bangunan", json!(true));
    or_default(&mut map, "nib", json!(true));
    or_default(&mut map, "fasilitas", json!([]));

    assert_eq!(map["ada_bangunan"], json!(false));
    assert_eq!(map["nib"], json!(true));
    assert_eq!(map["fasilitas"], json!([]));
}

// ------------------------------------------------------------ relation payload
#[test]
fn relation_payload_writes_money_as_numbers_and_keeps_nulls() {
    let full = rel(
        "01",
        Some(1),
        Some(dec("442000000")),
        Some("Notaris Contoh"),
        Some("99000001"),
    );
    let payload = relation_payload(&full);
    assert_eq!(payload["nilai_diagunkan"].as_f64(), Some(100.0));
    assert!(payload["nilai_diagunkan"].is_number());
    assert_eq!(payload["nilai_pengikatan"].as_f64(), Some(442000000.0));
    assert_eq!(payload["peringkat"], json!(1));
    assert_eq!(payload["pengikatan"], json!("01"));
    assert_eq!(payload["notaris"], json!("Notaris Contoh"));
    assert_eq!(payload["id_penjamin"], json!("99000001"));

    let empty = rel("02", None, None, None, Some("99000001"));
    let payload = relation_payload(&empty);
    assert_eq!(payload["peringkat"], Value::Null);
    assert_eq!(payload["nilai_pengikatan"], Value::Null);
    assert_eq!(payload["notaris"], Value::Null);
}

#[test]
fn parse_relation_treats_null_as_an_empty_relation() {
    let input = parse_relation(Value::Null).unwrap();
    assert!(input.nilai_diagunkan.is_none());
    assert!(input.pengikatan.is_none());
    assert!(input.peringkat.is_none());
    assert!(input.nilai_pengikatan.is_none());
    assert!(input.notaris.is_none());
    assert!(input.id_penjamin.is_none());
}

#[test]
fn parse_relation_accepts_numbers_and_numeric_strings_but_rejects_formatted_money() {
    let input = parse_relation(json!({
        "nilai_diagunkan": 442000000,
        "pengikatan": "01",
        "peringkat": 1,
        "nilai_pengikatan": "442000000",
        "notaris": "Notaris Contoh",
        "id_penjamin": "99000001",
    }))
    .unwrap();
    assert_eq!(input.nilai_diagunkan, Some(dec("442000000")));
    assert_eq!(input.nilai_pengikatan, Some(dec("442000000")));
    assert_eq!(input.peringkat, Some(1));

    let err = parse_relation(json!({"nilai_diagunkan": "550,000,000"})).unwrap_err();
    assert_eq!(err.code, Code::Validation);
    assert!(
        err.fields
            .as_ref()
            .is_some_and(|f| f.contains_key("relasi"))
    );

    let err = parse_relation(json!({"peringkat": 40000})).unwrap_err();
    assert_eq!(err.code, Code::Validation);

    let err = parse_relation(json!({"pengikatan": 5})).unwrap_err();
    assert_eq!(err.code, Code::Validation);
}

// -------------------------------------------------------------- create parsing
#[test]
fn body_str_trims_text_and_rejects_non_text_or_blank_values() {
    let map = obj(json!({"id_kredit": "  990020260101000001  ", "kode_jenis": 602}));

    assert_eq!(body_str(&map, "id_kredit").unwrap(), "990020260101000001");

    let err = body_str(&map, "kode_jenis").unwrap_err();
    assert_eq!(field_of(&err, "kode_jenis"), Some(&json!("wajib diisi")));

    assert!(body_str(&obj(json!({"x": "   "})), "x").is_err());
    assert!(body_str(&obj(json!({})), "id_kredit").is_err());
}

#[test]
fn object_field_defaults_to_empty_and_rejects_non_objects() {
    let map = obj(json!({"detail": {"luas_tanah": 100}, "relasi": "bukan objek"}));

    assert_eq!(
        object_field(&map, "detail").unwrap(),
        obj(json!({"luas_tanah": 100}))
    );
    assert!(object_field(&map, "absen").unwrap().is_empty());

    let err = object_field(&map, "relasi").unwrap_err();
    assert_eq!(field_of(&err, "relasi"), Some(&json!("harus objek")));
}

// --------------------------------------------------------------- form schema
#[test]
fn tanah_schema_pins_sections_required_fields_limits_and_sources() {
    let sections = sections_for("TANAH_BANGUNAN");
    let titles: Vec<&str> = sections.iter().map(|section| section.judul).collect();
    assert_eq!(
        titles,
        [
            "Identitas Sertifikat",
            "Karakteristik Tanah",
            "Lokasi Agunan",
            "Nilai Tanah",
            "Bangunan",
            "Penilaian & Asuransi",
        ]
    );
    assert!(!titles.contains(&"Nilai Agunan"));

    let nomor = find_field(&sections[0], "nomor_sertifikat");
    assert!(nomor.wajib);
    assert_eq!(nomor.tipe, "text");

    let luas = find_field(&sections[0], "luas_tanah");
    assert!(luas.wajib);
    assert_eq!(luas.tipe, "number");
    assert_eq!(luas.min, Some(0.01));

    let provinsi = find_field(&sections[2], "kode_provinsi");
    assert!(provinsi.wajib);
    assert_eq!(provinsi.tipe, "wilayah");
    assert_eq!(provinsi.sumber, Some("/ref/wilayah/provinsi"));
}

#[test]
fn non_tanah_schema_appends_a_required_nilai_agunan_section() {
    for shape in ["KENDARAAN", "KIOS", "TABUNGAN_DEPOSITO", "IJAZAH", "SK"] {
        let sections = sections_for(shape);
        let last = sections.last().expect("at least one section");
        assert_eq!(last.judul, "Nilai Agunan", "shape {shape}");

        let pasar = find_field(last, "nilai_pasar");
        assert!(pasar.wajib, "shape {shape}");
        assert_eq!(pasar.tipe, "money", "shape {shape}");
        assert_eq!(pasar.min, Some(0.0), "shape {shape}");

        let bank = find_field(last, "nilai_bank");
        assert!(bank.wajib, "shape {shape}");
        assert_eq!(bank.tipe, "money", "shape {shape}");
    }
}

#[test]
fn kios_schema_has_three_required_identity_fields() {
    let sections = sections_for("KIOS");
    assert_eq!(sections.len(), 2);
    assert_eq!(sections[0].judul, "Identitas Kios");
    assert_eq!(sections[0].fields.len(), 3);
    for field in &sections[0].fields {
        assert!(field.wajib, "field {}", field.name);
    }
}

#[test]
fn tabungan_schema_offers_the_eight_account_kinds_and_requires_block_amount() {
    let sections = sections_for("TABUNGAN_DEPOSITO");
    let rekening = find_field(&sections[0], "jenis_rekening");
    assert_eq!(rekening.tipe, "select");
    assert!(rekening.wajib);
    let options = rekening.opsi.expect("inline account options");
    assert_eq!(
        option_codes(options),
        ["211", "212", "213", "214", "215", "216", "217", "999"]
    );

    let blokir = find_field(&sections[0], "nominal_blokir");
    assert_eq!(blokir.tipe, "money");
    assert!(blokir.wajib);
    assert_eq!(blokir.min, Some(0.01));

    let jatuh_tempo = find_field(&sections[0], "jatuh_tempo");
    assert_eq!(jatuh_tempo.tipe, "date");
    assert!(!jatuh_tempo.wajib);
}

#[test]
fn ijazah_and_sk_schemas_have_distinct_required_identity_fields() {
    let ijazah = sections_for("IJAZAH");
    assert_eq!(ijazah[0].judul, "Identitas Ijazah");
    let required: Vec<&str> = ijazah[0]
        .fields
        .iter()
        .filter(|field| field.wajib)
        .map(|field| field.name)
        .collect();
    assert_eq!(
        required,
        [
            "nomor",
            "tanggal",
            "kelulusan",
            "atas_nama",
            "dikeluarkan_oleh",
            "disahkan_oleh",
        ]
    );

    let sk = sections_for("SK");
    assert_eq!(sk[0].judul, "Identitas SK");
    assert_eq!(sk.len(), 3);

    let fallback = sections_for("TIDAK_DIKENAL");
    assert_eq!(fallback.len(), sk.len());
    assert_eq!(fallback[0].judul, "Identitas SK");
}

#[test]
fn optional_field_attributes_are_omitted_from_schema_json() {
    let kios = sections_for("KIOS");
    let nomor = serde_json::to_value(find_field(&kios[0], "nomor")).unwrap();
    assert_eq!(nomor["name"], json!("nomor"));
    assert_eq!(nomor["wajib"], json!(true));
    assert!(nomor.get("min").is_none());
    assert!(nomor.get("max").is_none());
    assert!(nomor.get("sumber").is_none());
    assert!(nomor.get("opsi_domain").is_none());
    assert!(nomor.get("opsi").is_none());

    let tabungan = sections_for("TABUNGAN_DEPOSITO");
    let rekening = serde_json::to_value(find_field(&tabungan[0], "jenis_rekening")).unwrap();
    assert!(rekening.get("opsi").is_some());

    let tanah = sections_for("TANAH_BANGUNAN");
    let provinsi = serde_json::to_value(find_field(&tanah[2], "kode_provinsi")).unwrap();
    assert_eq!(provinsi["sumber"], json!("/ref/wilayah/provinsi"));
}

// ---------------------------------------------------------------- list/summary
#[test]
fn tanah_summary_joins_identity_area_owner_and_full_location() {
    let mut row = blank_row();
    row.nomor_sertifikat = Some("SYN-SHM-001".into());
    row.luas_tanah = Some(dec("1426.00"));
    row.tanah_atas_nama = Some("Pemilik Contoh".into());
    row.alamat = Some("  Jalan Contoh  ".into());
    row.rt = Some("005".into());
    row.rw = Some("013".into());
    row.desa = Some("Desa Contoh".into());
    row.kecamatan = Some("Kecamatan Contoh".into());
    row.kabupaten = Some("Kabupaten Contoh".into());
    row.provinsi = Some("Propinsi Contoh".into());

    assert_eq!(
        format_summary("TANAH_BANGUNAN", &row),
        "SHM Bangunan No. SYN-SHM-001 Luas 1426 M2 Atas Nama Pemilik Contoh Lokasi di Jalan Contoh RT.005 RW.013 Ds. Desa Contoh Kec. Kecamatan Contoh Kab. Kabupaten Contoh Prop. Propinsi Contoh"
    );
}

#[test]
fn tanah_summary_skips_blank_location_parts() {
    let mut row = blank_row();
    row.nomor_sertifikat = Some("SYN-SHM-002".into());
    row.luas_tanah = Some(dec("100"));
    row.tanah_atas_nama = Some("Pemilik Contoh".into());
    row.alamat = Some("Jalan Contoh".into());
    row.rt = Some("   ".into());
    row.rw = Some("013".into());

    assert_eq!(
        format_summary("TANAH_BANGUNAN", &row),
        "SHM Bangunan No. SYN-SHM-002 Luas 100 M2 Atas Nama Pemilik Contoh Lokasi di Jalan Contoh RW.013"
    );
}

#[test]
fn kendaraan_summary_includes_police_number_marque_model_year_and_owner() {
    let mut row = blank_row();
    row.nama_jenis = "Sepeda Motor".into();
    row.nomor_polisi = Some("B 1234 SYN".into());
    row.merk = Some("Merk Contoh".into());
    row.tipe = Some("Tipe Contoh".into());
    row.tahun_pembuatan = Some(2020);
    row.kendaraan_atas_nama = Some("Pemilik Contoh".into());

    assert_eq!(
        format_summary("KENDARAAN", &row),
        "Sepeda Motor No. Polisi B 1234 SYN Merk Merk Contoh Tipe Tipe Contoh Tahun 2020 Atas Nama Pemilik Contoh"
    );
}

#[test]
fn kios_summary_includes_number_location_and_owner() {
    let mut row = blank_row();
    row.nama_jenis = "Kios Contoh".into();
    row.kios_nomor = Some("K-01".into());
    row.kios_lokasi = Some("Blok A".into());
    row.kios_atas_nama = Some("Pemilik Contoh".into());

    assert_eq!(
        format_summary("KIOS", &row),
        "Kios Contoh No. K-01 Lokasi Blok A Atas Nama Pemilik Contoh"
    );
}

#[test]
fn tabungan_summary_includes_account_and_owner() {
    let mut row = blank_row();
    row.nama_jenis = "Deposito di BSY".into();
    row.nomor_rekening = Some("SYN-REK-001".into());
    row.cc_atas_nama = Some("Pemilik Contoh".into());

    assert_eq!(
        format_summary("TABUNGAN_DEPOSITO", &row),
        "Deposito di BSY No. Rekening SYN-REK-001 Atas Nama Pemilik Contoh"
    );
}

#[test]
fn sk_and_ijazah_summaries_use_the_general_letter_format() {
    let mut row = blank_row();
    row.nama_jenis = "SK PNS".into();
    row.sk_nomor = Some("SK-SYN-001".into());
    row.sk_tanggal = Some(date(2026, 8, 17));
    row.golongan_jabatan = Some("III/a".into());
    row.sk_atas_nama = Some("Pemilik Contoh".into());

    let expected = "SK PNS No. SK-SYN-001 Tanggal 2026-08-17 III/a Atas Nama Pemilik Contoh";
    assert_eq!(format_summary("SK", &row), expected);
    assert_eq!(format_summary("IJAZAH", &row), expected);
}

#[test]
fn legacy_agunan_id_is_opaque_and_preserved_verbatim() {
    for legacy in ["A9900/602/2026715113839", "A9900/602/20260817113839"] {
        let value = serde_json::to_value(collateral_row(Some(legacy))).unwrap();
        assert_eq!(value["legacy_id_agunan"], json!(legacy));
    }

    let value = serde_json::to_value(collateral_row(None)).unwrap();
    assert_eq!(value["legacy_id_agunan"], Value::Null);
}

#[test]
fn collateral_row_serializes_paripasu_status_and_money_as_numbers() {
    let value = serde_json::to_value(collateral_row(Some("A9900/602/2026715113839"))).unwrap();

    assert_eq!(value["bentuk"], json!("TANAH_BANGUNAN"));
    assert_eq!(value["paripasu"], json!(true));
    assert_eq!(value["status"], json!("DIAGUNKAN"));
    assert_eq!(value["jumlah_foto"], json!(5));
    assert!(value["nilai_pasar"].is_number());
    assert_eq!(value["nilai_pasar"].as_f64(), Some(552500000.0));
    assert_eq!(value["nilai_bank"].as_f64(), Some(442000000.0));
    assert_eq!(value["nilai_diagunkan"].as_f64(), Some(442000000.0));
}

#[test]
fn list_out_flattens_totals_and_keeps_the_ltv_deviation_flag() {
    let totals = Totals {
        total: 2,
        total_nilai_pasar: dec("927500000.00"),
        total_nilai_bank: dec("742000000.00"),
        total_nilai_diagunkan: dec("742000000.00"),
        plafon: dec("550000000.00"),
        ltv: dec("74.12"),
        ltv_max: dec("75.00"),
        deviasi_ltv: false,
    };
    let out = ListOut {
        items: vec![collateral_row(Some("A9900/602/2026715113839"))],
        totals,
    };
    let value = serde_json::to_value(&out).unwrap();

    assert!(value.get("items").is_some());
    assert!(value.get("totals").is_none());
    assert_eq!(value["total"], json!(2));
    assert_eq!(value["total_nilai_pasar"].as_f64(), Some(927500000.0));
    assert_eq!(value["total_nilai_bank"].as_f64(), Some(742000000.0));
    assert_eq!(value["ltv"].as_f64(), Some(74.12));
    assert_eq!(value["ltv_max"].as_f64(), Some(75.0));
    assert_eq!(value["deviasi_ltv"], json!(false));
}

#[test]
fn relation_out_serializes_money_as_numbers_and_nulls_optionals() {
    let full = RelationOut {
        id_kredit: "990020260101000001".into(),
        nilai_diagunkan: dec("442000000.00"),
        pengikatan: "01".into(),
        peringkat: Some(1),
        nilai_pengikatan: Some(dec("442000000.00")),
        notaris: Some("Notaris Contoh".into()),
        id_penjamin: Some("99000001".into()),
    };
    let value = serde_json::to_value(&full).unwrap();
    assert!(value["nilai_diagunkan"].is_number());
    assert_eq!(value["nilai_diagunkan"].as_f64(), Some(442000000.0));
    assert_eq!(value["nilai_pengikatan"].as_f64(), Some(442000000.0));
    assert_eq!(value["peringkat"], json!(1));

    let partial = RelationOut {
        id_kredit: "990020260101000001".into(),
        nilai_diagunkan: dec("1"),
        pengikatan: "02".into(),
        peringkat: None,
        nilai_pengikatan: None,
        notaris: None,
        id_penjamin: None,
    };
    let value = serde_json::to_value(&partial).unwrap();
    assert_eq!(value["peringkat"], Value::Null);
    assert_eq!(value["nilai_pengikatan"], Value::Null);
    assert_eq!(value["notaris"], Value::Null);
    assert_eq!(value["id_penjamin"], Value::Null);
}

#[test]
fn photo_out_serializes_a_fixed_timestamp_and_sizes() {
    let created_at = DateTime::parse_from_rfc3339("2026-11-26T08:24:48Z")
        .unwrap()
        .with_timezone(&Utc);
    let photo = PhotoOut {
        id: 7,
        entitas: "AGUNAN".into(),
        entitas_id: "AGN-SYN-001".into(),
        kategori: "AGUNAN".into(),
        keterangan: "Tampak depan".into(),
        mime: "image/jpeg".into(),
        size_bytes: 123456,
        urutan: 1,
        created_at,
    };
    let value = serde_json::to_value(&photo).unwrap();

    assert_eq!(value["created_at"], json!("2026-11-26T08:24:48Z"));
    assert_eq!(value["entitas"], json!("AGUNAN"));
    assert_eq!(value["size_bytes"], json!(123456));
    assert_eq!(value["urutan"], json!(1));
}

// ----------------------------------------------------------------- pagination
#[test]
fn page_params_default_to_first_page_and_twenty_five_rows() {
    let page = PageParams::default().resolve().unwrap();
    assert_eq!((page.page, page.per_page, page.offset), (1, 25, 0));
}

#[test]
fn page_params_reject_page_zero_and_per_page_out_of_range() {
    for bad in [0, -1] {
        let err = PageParams {
            page: Some(bad),
            per_page: None,
        }
        .resolve()
        .err()
        .expect("page should be rejected");
        assert_eq!(err.code, Code::Validation);
        assert_eq!(field_of(&err, "page"), Some(&json!("minimal 1")));
    }

    for bad in [0, -1, 201] {
        let err = PageParams {
            page: None,
            per_page: Some(bad),
        }
        .resolve()
        .err()
        .expect("per_page should be rejected");
        assert_eq!(err.code, Code::Validation);
        assert_eq!(field_of(&err, "per_page"), Some(&json!("harus 1..200")));
    }
}

#[test]
fn page_params_compute_the_offset_for_later_pages() {
    let page = PageParams {
        page: Some(3),
        per_page: Some(50),
    }
    .resolve()
    .unwrap();
    assert_eq!((page.page, page.per_page, page.offset), (3, 50, 100));

    let page = PageParams {
        page: Some(2),
        per_page: Some(200),
    }
    .resolve()
    .unwrap();
    assert_eq!(page.offset, 200);
}
