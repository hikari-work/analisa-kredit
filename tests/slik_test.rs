//! Unit coverage for the `slik` module, SPEC 08 / API §3.10 SLK-1..SLK-6.
//!
//! Everything here is pure: CSV parsing, legacy enum normalization, validation at
//! the JSON/CSV trust boundary, and the wire DTO shape. No Postgres, S3, clock, or
//! network. The SQL handlers (list, ringkasan, create, update, delete, import) are
//! not exercised because they need a live database.

// The frozen harness has a dead `has_body` assignment; this file cannot edit it.
#[allow(unused_assignments)]
mod common;

use analisa_kredit::error::Code;
use analisa_kredit::modules::slik::csv::{csv_split, row_err, row_input};
use analisa_kredit::modules::slik::enums::{
    APPLICATION_STATUS, CSV_HEADER, INSTALLMENT_SYSTEM, OWNERSHIP_STATUS, QUALITY, USAGE_KIND, bad,
    bool_str, is_npl, norm_enum,
};
use analisa_kredit::modules::slik::input::{
    SlikInput, create_body, dec_field, money, obj, opt_bool, opt_enum, opt_i16, opt_text,
    reject_unknown, req_enum, update_body, validate,
};
use analisa_kredit::modules::slik::list::{ListQuery, non_empty};
use analisa_kredit::modules::slik::queries::{SlikItem, audit_payload};
use analisa_kredit::modules::slik::summary::{IdQuery, Summary};
use analisa_kredit::shared::money::MAX_MONEY;
use analisa_kredit::shared::pagination::PageParams;
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde_json::{Map, Value, json};

fn d(s: &str) -> Decimal {
    s.parse().expect("decimal literal")
}

fn fixed_time() -> DateTime<Utc> {
    DateTime::parse_from_rfc3339("2026-11-26T08:24:48Z")
        .expect("timestamp")
        .with_timezone(&Utc)
}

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

fn base_row() -> Vec<String> {
    csv_split("1,Asif,002,123,flat,53,1,10,\"1,000,000\",0,0,0,100,1,y,ok")
}

fn valid_payload() -> Value {
    json!({
        "status_milik": "1",
        "nama_pemilik": "Asif",
        "kode_ljk": "002",
        "nomor_pinjaman": "123",
        "sistem_angsuran": "flat",
        "jangka_waktu": "53",
        "kualitas": "1",
        "jenis_penggunaan": "10",
        "plafon": "1,000,000",
        "bakidebet": 0,
        "tunggakan_bunga": 0,
        "tunggakan_pokok": 0,
        "total_angsuran": 100,
        "status_permohonan": "1",
        "digabung": "y",
        "keterangan": null
    })
}

fn create_payload() -> Value {
    let mut body = valid_payload();
    body.as_object_mut()
        .expect("payload object")
        .insert("id_kredit".into(), json!("107520260715165802"));
    body
}

fn map_with(key: &str, value: Value) -> Map<String, Value> {
    let mut map = Map::new();
    map.insert(key.to_string(), value);
    map
}

fn field_of<'a>(err: &'a analisa_kredit::error::ApiError, name: &str) -> Option<&'a str> {
    err.fields
        .as_ref()
        .and_then(|f| f.get(name))
        .and_then(Value::as_str)
}

type AmountMutator = fn(&mut SlikInput);
type AmountSetter = fn(&mut SlikInput, Decimal);

// ---------------------------------------------------------------------------
// CSV splitting
// ---------------------------------------------------------------------------

#[test]
fn csv_split_keeps_commas_inside_quotes() {
    let f = csv_split(r#"a,"b,c","d""e",f"#);
    assert_eq!(f, vec!["a", "b,c", "d\"e", "f"]);
}

#[test]
fn csv_split_keeps_empty_cells_and_trailing_separator() {
    assert_eq!(csv_split("1,2,"), vec!["1", "2", ""]);
    assert_eq!(csv_split("a,,c"), vec!["a", "", "c"]);
    assert_eq!(csv_split(""), vec![""]);
}

#[test]
fn csv_split_handles_a_quoted_first_and_whole_field() {
    assert_eq!(csv_split(r#""x,y",z"#), vec!["x,y", "z"]);
    assert_eq!(csv_split(r#""quoted""#), vec!["quoted"]);
}

#[test]
fn csv_header_matches_the_import_wire_contract() {
    assert_eq!(
        CSV_HEADER,
        [
            "status_milik",
            "nama_pemilik",
            "kode_ljk",
            "nomor_pinjaman",
            "sistem_angsuran",
            "jangka_waktu",
            "kualitas",
            "jenis_penggunaan",
            "plafon",
            "bakidebet",
            "tunggakan_bunga",
            "tunggakan_pokok",
            "total_angsuran",
            "status_permohonan",
            "digabung",
            "keterangan",
        ]
    );
}

// ---------------------------------------------------------------------------
// CSV row mapping
// ---------------------------------------------------------------------------

#[test]
fn row_input_maps_legacy_codes_and_formatted_money() {
    let f = base_row();
    assert_eq!(f.len(), 16);
    let i = row_input(&f).expect("row");

    assert_eq!(i.status_milik, "DEBITUR");
    assert_eq!(i.nama_pemilik, "Asif");
    assert_eq!(i.kode_ljk, "002");
    assert_eq!(i.nomor_pinjaman.as_deref(), Some("123"));
    assert_eq!(i.sistem_angsuran, Some("FLAT"));
    assert_eq!(i.jangka_waktu, Some(53));
    assert_eq!(i.kualitas, "LANCAR");
    assert_eq!(i.jenis_penggunaan, Some("MODAL_KERJA"));
    assert_eq!(i.plafon, d("1000000"));
    assert_eq!(i.bakidebet, Decimal::ZERO);
    assert_eq!(i.tunggakan_bunga, Decimal::ZERO);
    assert_eq!(i.tunggakan_pokok, Decimal::ZERO);
    assert_eq!(i.total_angsuran, d("100"));
    assert_eq!(i.status_permohonan, "TETAP_JALAN");
    assert!(i.digabung);
    assert_eq!(i.keterangan.as_deref(), Some("ok"));
}

#[test]
fn row_input_maps_empty_optional_cells_to_none_and_zero() {
    let f: Vec<String> = [
        "1", "Asif", "002", "", "", "   ", "1", "", "", "", "", "", "", "1", "", "  ",
    ]
    .iter()
    .map(|s| (*s).to_string())
    .collect();

    let i = row_input(&f).expect("row");
    assert_eq!(i.nomor_pinjaman, None);
    assert_eq!(i.sistem_angsuran, None);
    assert_eq!(i.jangka_waktu, None);
    assert_eq!(i.jenis_penggunaan, None);
    assert_eq!(i.plafon, Decimal::ZERO);
    assert_eq!(i.bakidebet, Decimal::ZERO);
    assert_eq!(i.tunggakan_bunga, Decimal::ZERO);
    assert_eq!(i.tunggakan_pokok, Decimal::ZERO);
    assert_eq!(i.total_angsuran, Decimal::ZERO);
    assert!(!i.digabung);
    assert_eq!(i.keterangan, None);
}

#[test]
fn row_input_rejects_each_missing_required_cell() {
    for (idx, expected) in [
        (0, "status_milik wajib diisi"),
        (1, "nama_pemilik wajib diisi"),
        (2, "kode_ljk wajib diisi"),
        (6, "kualitas wajib diisi"),
        (13, "status_permohonan wajib diisi"),
    ] {
        let mut f = base_row();
        f[idx].clear();
        let err = row_input(&f).expect_err("expected error");
        assert_eq!(err, expected, "cell {idx}");
    }
}

#[test]
fn row_input_rejects_unknown_legacy_enum_values() {
    for (idx, value, expected) in [
        (0, "9", "status_milik tidak dikenal"),
        (4, "cicilan", "sistem_angsuran tidak dikenal"),
        (6, "9", "kualitas tidak dikenal"),
        (7, "99", "jenis_penggunaan tidak dikenal"),
        (13, "9", "status_permohonan tidak dikenal"),
    ] {
        let mut f = base_row();
        f[idx] = value.into();
        let err = row_input(&f).expect_err("expected error");
        assert_eq!(err, expected, "cell {idx}");
    }
}

#[test]
fn row_input_rejects_non_numeric_money_cells() {
    for (idx, field) in [
        (8, "plafon"),
        (9, "bakidebet"),
        (10, "tunggakan_bunga"),
        (11, "tunggakan_pokok"),
        (12, "total_angsuran"),
    ] {
        let mut f = base_row();
        f[idx] = "abc".into();
        let err = row_input(&f).expect_err("expected error");
        assert_eq!(err, format!("{field} harus angka"), "cell {idx}");
    }
}

#[test]
fn row_input_rejects_bad_term_and_merged_flag() {
    let mut f = base_row();
    f[5] = "abc".into();
    assert_eq!(
        row_input(&f).expect_err("error"),
        "jangka_waktu harus bilangan bulat"
    );

    let mut f = base_row();
    f[5] = "-1".into();
    assert_eq!(
        row_input(&f).expect_err("error"),
        "jangka_waktu tidak boleh negatif"
    );

    let mut f = base_row();
    f[14] = "mungkin".into();
    assert_eq!(row_input(&f).expect_err("error"), "digabung harus y/n");

    let mut f = base_row();
    f[14].clear();
    assert!(!row_input(&f).expect("row").digabung);

    let mut f = base_row();
    f[14] = "N".into();
    assert!(!row_input(&f).expect("row").digabung);
}

// ---------------------------------------------------------------------------
// Money and enum primitives
// ---------------------------------------------------------------------------

#[test]
fn dec_field_accepts_plain_and_rupiah_formats() {
    assert_eq!(dec_field(""), Some(Decimal::ZERO));
    assert_eq!(dec_field("   "), Some(Decimal::ZERO));
    assert_eq!(dec_field("2500000000"), Some(d("2500000000")));
    assert_eq!(dec_field("1234.56"), Some(d("1234.56")));
    assert_eq!(dec_field("1,145,833,342"), Some(d("1145833342")));
    assert_eq!(dec_field("Rp 550,000,000"), Some(d("550000000")));
    assert_eq!(dec_field("1.234.567"), Some(d("1234567")));
    assert_eq!(dec_field("-5"), Some(d("-5")));
    assert_eq!(dec_field("abc"), None);
    assert_eq!(dec_field("."), None);
}

#[test]
fn enum_tables_map_every_legacy_code() {
    for (key, label) in [
        ("1", "DEBITUR"),
        ("2", "PENDAMPING"),
        ("3", "PENJAMIN"),
        ("4", "PEMILIK_PENGURUS"),
    ] {
        assert_eq!(norm_enum(key, OWNERSHIP_STATUS), Some(label));
    }
    for (key, label) in [
        ("1", "LANCAR"),
        ("2", "DPK"),
        ("3", "KURANG_LANCAR"),
        ("4", "DIRAGUKAN"),
        ("5", "MACET"),
    ] {
        assert_eq!(norm_enum(key, QUALITY), Some(label));
    }
    for (key, label) in [
        ("10", "MODAL_KERJA"),
        ("20", "INVESTASI"),
        ("35", "KONSUMSI_KENDARAAN"),
        ("39", "KONSUMSI_LAINNYA"),
    ] {
        assert_eq!(norm_enum(key, USAGE_KIND), Some(label));
    }
    for (key, label) in [
        ("1", "TETAP_JALAN"),
        ("2", "DIGABUNG"),
        ("3", "DILUNASI"),
        ("4", "TAKE_OVER"),
    ] {
        assert_eq!(norm_enum(key, APPLICATION_STATUS), Some(label));
    }
    for (key, label) in [
        ("ANUITAS", "ANUITAS"),
        ("BT", "BT"),
        ("EFEKTIF", "EFEKTIF"),
        ("FLAT", "FLAT"),
        ("RC", "RC"),
    ] {
        assert_eq!(norm_enum(key, INSTALLMENT_SYSTEM), Some(label));
    }
}

#[test]
fn norm_enum_accepts_labels_case_insensitively_and_trims() {
    assert_eq!(
        norm_enum(" pemilik_pengurus ", OWNERSHIP_STATUS),
        Some("PEMILIK_PENGURUS")
    );
    assert_eq!(norm_enum("Lancar", QUALITY), Some("LANCAR"));
    assert_eq!(norm_enum("macet", QUALITY), Some("MACET"));
    assert_eq!(norm_enum("anuitas", INSTALLMENT_SYSTEM), Some("ANUITAS"));
    assert_eq!(
        norm_enum("take_over", APPLICATION_STATUS),
        Some("TAKE_OVER")
    );
}

#[test]
fn norm_enum_rejects_unknown_and_out_of_range_values() {
    assert_eq!(norm_enum("5", OWNERSHIP_STATUS), None);
    assert_eq!(norm_enum("33", QUALITY), None);
    assert_eq!(norm_enum("99", USAGE_KIND), None);
    assert_eq!(norm_enum("5", APPLICATION_STATUS), None);
    assert_eq!(norm_enum("", QUALITY), None);
}

#[test]
fn bool_str_accepts_the_documented_tokens() {
    for token in ["y", "Y", "ya", "iya", "true", "TRUE", "t", "1", " y "] {
        assert_eq!(bool_str(token), Some(true), "token {token:?}");
    }
    for token in ["n", "N", "tidak", "false", "F", "0", "", "  "] {
        assert_eq!(bool_str(token), Some(false), "token {token:?}");
    }
    assert_eq!(bool_str("mungkin"), None);
    assert_eq!(bool_str("2"), None);
}

#[test]
fn is_npl_classifies_only_the_bad_quality_values() {
    assert!(!is_npl("LANCAR"));
    assert!(!is_npl("DPK"));
    assert!(is_npl("KURANG_LANCAR"));
    assert!(is_npl("DIRAGUKAN"));
    assert!(is_npl("MACET"));
    assert!(!is_npl("lancar"));
    assert!(!is_npl(""));
}

// ---------------------------------------------------------------------------
// Validation
// ---------------------------------------------------------------------------

#[test]
fn validate_accepts_a_clean_row() {
    assert!(validate(&sample(), true).is_ok());
}

#[test]
fn validate_requires_a_description_for_every_npl_quality() {
    for quality in ["KURANG_LANCAR", "DIRAGUKAN", "MACET"] {
        let mut i = sample();
        i.kualitas = quality;

        let err = validate(&i, true).expect_err("expected error");
        assert_eq!(err.code, Code::Validation);
        assert_eq!(
            field_of(&err, "keterangan"),
            Some("wajib diisi untuk Kurang Lancar/Diragukan/Macet"),
            "quality {quality}"
        );

        i.keterangan = Some("  ".into());
        assert!(validate(&i, true).is_err(), "blank quality {quality}");

        i.keterangan = Some("restrukturisasi".into());
        assert!(validate(&i, true).is_ok(), "filled quality {quality}");
    }
}

#[test]
fn validate_requires_credit_for_a_merged_row() {
    let mut i = sample();
    i.digabung = true;

    let err = validate(&i, false).expect_err("expected error");
    assert_eq!(err.code, Code::Validation);
    assert_eq!(field_of(&err, "digabung"), Some("butuh id_kredit"));

    assert!(validate(&i, true).is_ok());

    i.digabung = false;
    assert!(validate(&i, false).is_ok());
}

#[test]
fn validate_rejects_negative_amounts_in_every_money_field() {
    let cases: [(&str, AmountMutator); 5] = [
        ("plafon", |i| i.plafon = Decimal::NEGATIVE_ONE),
        ("bakidebet", |i| i.bakidebet = Decimal::NEGATIVE_ONE),
        ("tunggakan_bunga", |i| {
            i.tunggakan_bunga = Decimal::NEGATIVE_ONE;
        }),
        ("tunggakan_pokok", |i| {
            i.tunggakan_pokok = Decimal::NEGATIVE_ONE;
        }),
        ("total_angsuran", |i| {
            i.total_angsuran = Decimal::NEGATIVE_ONE;
        }),
    ];
    for (field, mutate) in cases {
        let mut i = sample();
        mutate(&mut i);
        let err = validate(&i, true).expect_err("expected error");
        assert_eq!(err.code, Code::Validation);
        assert_eq!(err.message, format!("{field}: tidak boleh negatif"));
    }
}

#[test]
fn validate_rejects_amounts_above_max_money() {
    let max = Decimal::from(MAX_MONEY);
    let cases: [(&str, AmountSetter); 5] = [
        ("plafon", |i, v| i.plafon = v),
        ("bakidebet", |i, v| i.bakidebet = v),
        ("tunggakan_bunga", |i, v| i.tunggakan_bunga = v),
        ("tunggakan_pokok", |i, v| i.tunggakan_pokok = v),
        ("total_angsuran", |i, v| i.total_angsuran = v),
    ];
    for (field, set) in cases {
        let mut i = sample();
        set(&mut i, max);
        assert!(validate(&i, true).is_ok(), "{field} at MAX_MONEY");

        set(&mut i, max + Decimal::ONE);
        let err = validate(&i, true).expect_err("expected error");
        assert_eq!(err.message, format!("{field}: di luar batas"));
    }
}

#[test]
fn validate_enforces_the_nama_pemilik_length_boundary() {
    let mut i = sample();
    i.nama_pemilik = String::new();
    assert_eq!(
        validate(&i, true).expect_err("empty name").message,
        "nama_pemilik: panjang 1..200 karakter"
    );

    i.nama_pemilik = "a".repeat(200);
    assert!(validate(&i, true).is_ok());

    i.nama_pemilik = "é".repeat(200);
    assert!(validate(&i, true).is_ok(), "200 unicode chars count as 200");

    i.nama_pemilik = "a".repeat(201);
    assert!(validate(&i, true).is_err());
}

#[test]
fn validate_rejects_a_negative_term() {
    let mut i = sample();
    i.jangka_waktu = Some(-1);
    assert_eq!(
        validate(&i, true).expect_err("negative term").message,
        "jangka_waktu: tidak boleh negatif"
    );

    i.jangka_waktu = Some(0);
    assert!(validate(&i, true).is_ok());
    i.jangka_waktu = None;
    assert!(validate(&i, true).is_ok());
}

// ---------------------------------------------------------------------------
// JSON trust boundary
// ---------------------------------------------------------------------------

#[test]
fn create_body_parses_the_full_payload() {
    let (credit_id, input) = create_body(&create_payload()).expect("create body");

    assert_eq!(credit_id, "107520260715165802");
    assert_eq!(input.status_milik, "DEBITUR");
    assert_eq!(input.nama_pemilik, "Asif");
    assert_eq!(input.kode_ljk, "002");
    assert_eq!(input.nomor_pinjaman.as_deref(), Some("123"));
    assert_eq!(input.sistem_angsuran, Some("FLAT"));
    assert_eq!(input.jangka_waktu, Some(53));
    assert_eq!(input.kualitas, "LANCAR");
    assert_eq!(input.jenis_penggunaan, Some("MODAL_KERJA"));
    assert_eq!(input.plafon, d("1000000"));
    assert_eq!(input.bakidebet, Decimal::ZERO);
    assert_eq!(input.total_angsuran, d("100"));
    assert_eq!(input.status_permohonan, "TETAP_JALAN");
    assert!(input.digabung);
    assert_eq!(input.keterangan, None);
}

#[test]
fn create_body_requires_id_kredit() {
    let mut body = create_payload();
    body.as_object_mut().expect("object").remove("id_kredit");
    let err = create_body(&body).expect_err("expected error");
    assert_eq!(err.code, Code::Validation);
    assert_eq!(err.message, "id_kredit: wajib diisi");
    assert_eq!(field_of(&err, "id_kredit"), Some("wajib diisi"));
}

#[test]
fn create_body_rejects_unknown_fields() {
    let mut body = create_payload();
    body.as_object_mut()
        .expect("object")
        .insert("foo".into(), json!(1));
    let err = create_body(&body).expect_err("expected error");
    assert_eq!(err.message, "foo: field tidak dikenal");
    assert_eq!(field_of(&err, "foo"), Some("field tidak dikenal"));
}

#[test]
fn update_body_rejects_identity_fields() {
    for key in ["id_kredit", "id_debitur", "cif"] {
        let mut body = valid_payload();
        body.as_object_mut()
            .expect("object")
            .insert(key.into(), json!("x"));
        let err = update_body(&body).expect_err("expected error");
        assert_eq!(err.message, format!("{key}: tidak dapat diubah"));
        assert_eq!(field_of(&err, key), Some("tidak dapat diubah"));
    }
}

#[test]
fn update_body_parses_without_identity_fields() {
    let input = update_body(&valid_payload()).expect("update body");
    assert_eq!(input.status_milik, "DEBITUR");
    assert_eq!(input.kualitas, "LANCAR");
    assert_eq!(input.plafon, d("1000000"));
}

#[test]
fn update_body_rejects_unknown_fields() {
    let mut body = valid_payload();
    body.as_object_mut()
        .expect("object")
        .insert("foo".into(), json!(1));
    let err = update_body(&body).expect_err("expected error");
    assert_eq!(field_of(&err, "foo"), Some("field tidak dikenal"));
}

#[test]
fn obj_rejects_a_non_object_body() {
    let err = obj(&json!([1, 2])).expect_err("array body");
    assert_eq!(err.message, "body: harus objek");
    assert_eq!(field_of(&err, "body"), Some("harus objek"));

    assert!(obj(&json!("text")).is_err());
    assert!(obj(&json!({"a": 1})).is_ok());
}

#[test]
fn opt_text_trims_and_normalizes_absent_values() {
    let mut missing = Map::new();
    assert_eq!(opt_text(&mut missing, "x").expect("missing"), None);

    let mut null = map_with("x", Value::Null);
    assert_eq!(opt_text(&mut null, "x").expect("null"), None);

    let mut blank = map_with("x", json!("   "));
    assert_eq!(opt_text(&mut blank, "x").expect("blank"), None);

    let mut padded = map_with("x", json!(" Asif "));
    assert_eq!(
        opt_text(&mut padded, "x").expect("padded"),
        Some("Asif".into())
    );

    let mut number = map_with("x", json!(123));
    assert_eq!(
        opt_text(&mut number, "x").expect("number"),
        Some("123".into())
    );

    let mut array = map_with("x", json!([1]));
    let err = opt_text(&mut array, "x").expect_err("array");
    assert_eq!(err.message, "x: harus teks");
}

#[test]
fn opt_i16_parses_numbers_and_strings_with_bounds() {
    let mut missing = Map::new();
    assert_eq!(
        opt_i16(&mut missing, "jangka_waktu").expect("missing"),
        None
    );

    let mut null = map_with("jangka_waktu", Value::Null);
    assert_eq!(opt_i16(&mut null, "jangka_waktu").expect("null"), None);

    let mut number = map_with("jangka_waktu", json!(53));
    assert_eq!(
        opt_i16(&mut number, "jangka_waktu").expect("number"),
        Some(53)
    );

    let mut text = map_with("jangka_waktu", json!(" 53 "));
    assert_eq!(opt_i16(&mut text, "jangka_waktu").expect("text"), Some(53));

    let mut blank = map_with("jangka_waktu", json!(""));
    assert_eq!(opt_i16(&mut blank, "jangka_waktu").expect("blank"), None);

    for bad in [json!(40000), json!(1.5), json!("abc"), json!(true)] {
        let mut m = map_with("jangka_waktu", bad.clone());
        let err = opt_i16(&mut m, "jangka_waktu").expect_err("bad i16");
        assert_eq!(err.message, "jangka_waktu: harus bilangan bulat", "{bad}");
    }
}

#[test]
fn money_defaults_to_zero_and_accepts_formats() {
    let mut missing = Map::new();
    assert_eq!(
        money(&mut missing, "plafon").expect("missing"),
        Decimal::ZERO
    );

    let mut null = map_with("plafon", Value::Null);
    assert_eq!(money(&mut null, "plafon").expect("null"), Decimal::ZERO);

    let mut integer = map_with("plafon", json!(2500000000i64));
    assert_eq!(money(&mut integer, "plafon").expect("int"), d("2500000000"));

    let mut decimal = map_with("plafon", json!(1145833342.5));
    assert_eq!(
        money(&mut decimal, "plafon").expect("decimal"),
        d("1145833342.5")
    );

    let mut formatted = map_with("plafon", json!("1,145,833,342"));
    assert_eq!(
        money(&mut formatted, "plafon").expect("formatted"),
        d("1145833342")
    );

    let mut blank = map_with("plafon", json!(""));
    assert_eq!(money(&mut blank, "plafon").expect("blank"), Decimal::ZERO);

    let mut negative = map_with("plafon", json!("-5"));
    assert_eq!(money(&mut negative, "plafon").expect("negative"), d("-5"));

    let mut invalid = map_with("plafon", json!("abc"));
    let err = money(&mut invalid, "plafon").expect_err("invalid");
    assert_eq!(err.message, "plafon: harus angka");

    let mut boolean = map_with("plafon", json!(true));
    assert!(money(&mut boolean, "plafon").is_err());
}

#[test]
fn opt_bool_reads_the_documented_flags() {
    let mut missing = Map::new();
    assert!(!opt_bool(&mut missing, "digabung").expect("missing"));

    let mut null = map_with("digabung", Value::Null);
    assert!(!opt_bool(&mut null, "digabung").expect("null"));

    let mut yes = map_with("digabung", json!("y"));
    assert!(opt_bool(&mut yes, "digabung").expect("y"));

    let mut one = map_with("digabung", json!("1"));
    assert!(opt_bool(&mut one, "digabung").expect("1"));

    let mut no = map_with("digabung", json!("n"));
    assert!(!opt_bool(&mut no, "digabung").expect("n"));

    let mut boolean = map_with("digabung", json!(true));
    assert!(opt_bool(&mut boolean, "digabung").expect("bool"));

    let mut invalid = map_with("digabung", json!("mungkin"));
    let err = opt_bool(&mut invalid, "digabung").expect_err("invalid");
    assert_eq!(err.message, "digabung: harus boolean (y/n)");

    let mut number = map_with("digabung", json!(1));
    assert!(opt_bool(&mut number, "digabung").is_err());
}

#[test]
fn opt_enum_and_req_enum_normalize_and_require_values() {
    let mut missing = Map::new();
    assert_eq!(
        opt_enum(&mut missing, "status_milik", OWNERSHIP_STATUS).expect("missing"),
        None
    );

    let mut code = map_with("status_milik", json!("1"));
    assert_eq!(
        opt_enum(&mut code, "status_milik", OWNERSHIP_STATUS).expect("code"),
        Some("DEBITUR")
    );

    let mut label = map_with("status_milik", json!("debitur"));
    assert_eq!(
        opt_enum(&mut label, "status_milik", OWNERSHIP_STATUS).expect("label"),
        Some("DEBITUR")
    );

    let mut unknown = map_with("status_milik", json!("9"));
    let err = opt_enum(&mut unknown, "status_milik", OWNERSHIP_STATUS).expect_err("unknown");
    assert_eq!(err.message, "status_milik: nilai tidak dikenal");

    let mut absent = Map::new();
    let err = req_enum(&mut absent, "kualitas", QUALITY).expect_err("required");
    assert_eq!(err.message, "kualitas: wajib diisi");

    let mut present = map_with("kualitas", json!("5"));
    assert_eq!(
        req_enum(&mut present, "kualitas", QUALITY).expect("present"),
        "MACET"
    );
}

#[test]
fn reject_unknown_flags_an_extra_key() {
    let empty = Map::new();
    assert!(reject_unknown(&empty).is_ok());

    let mut extra = Map::new();
    extra.insert("foo".into(), json!(1));
    let err = reject_unknown(&extra).expect_err("extra key");
    assert_eq!(err.message, "foo: field tidak dikenal");
    assert_eq!(field_of(&err, "foo"), Some("field tidak dikenal"));
}

// ---------------------------------------------------------------------------
// Error envelopes
// ---------------------------------------------------------------------------

#[test]
fn bad_builds_a_field_scoped_validation_error() {
    let err = bad("plafon", "tidak boleh negatif");
    assert_eq!(err.code, Code::Validation);
    assert_eq!(err.message, "plafon: tidak boleh negatif");
    assert_eq!(field_of(&err, "plafon"), Some("tidak boleh negatif"));
}

#[test]
fn row_err_builds_a_line_scoped_validation_error() {
    let err = row_err(7, "kualitas tidak dikenal");
    assert_eq!(err.code, Code::Validation);
    assert_eq!(err.message, "Baris 7: kualitas tidak dikenal");
    assert_eq!(field_of(&err, "baris"), Some("7"));
    assert_eq!(field_of(&err, "pesan"), Some("kualitas tidak dikenal"));
}

// ---------------------------------------------------------------------------
// DTO serialization
// ---------------------------------------------------------------------------

#[test]
fn slik_item_serializes_the_spec_wire_shape() {
    let item = SlikItem {
        id: 33781,
        cif: "3303160707740009".into(),
        id_kredit: Some("107520260715165802".into()),
        status_milik: "DEBITUR".into(),
        nama_pemilik: "Asif Nurkhafid Sutarno".into(),
        kode_ljk: "002".into(),
        ljk_nama: "BANK RAKYAT INDONESIA".into(),
        nomor_pinjaman: None,
        sistem_angsuran: None,
        jangka_waktu: Some(53),
        kualitas: "LANCAR".into(),
        jenis_penggunaan: None,
        plafon: d("2500000000"),
        bakidebet: d("1145833342"),
        tunggakan_bunga: Decimal::ZERO,
        tunggakan_pokok: Decimal::ZERO,
        total_angsuran: d("60998900"),
        status_permohonan: "TETAP_JALAN".into(),
        digabung: false,
        keterangan: None,
        created_at: fixed_time(),
        updated_at: fixed_time(),
    };

    let value = serde_json::to_value(&item).expect("serialize item");
    let obj = value.as_object().expect("object");
    assert_eq!(obj.len(), 22);

    assert_eq!(value["id"], json!(33781));
    assert_eq!(value["cif"], json!("3303160707740009"));
    assert_eq!(value["id_kredit"], json!("107520260715165802"));
    assert_eq!(value["status_milik"], json!("DEBITUR"));
    assert_eq!(value["nama_pemilik"], json!("Asif Nurkhafid Sutarno"));
    assert_eq!(value["kode_ljk"], json!("002"));
    assert_eq!(value["ljk_nama"], json!("BANK RAKYAT INDONESIA"));
    assert_eq!(value["nomor_pinjaman"], Value::Null);
    assert_eq!(value["sistem_angsuran"], Value::Null);
    assert_eq!(value["jangka_waktu"], json!(53));
    assert_eq!(value["kualitas"], json!("LANCAR"));
    assert_eq!(value["jenis_penggunaan"], Value::Null);
    assert_eq!(value["plafon"], json!(2500000000.0));
    assert_eq!(value["bakidebet"], json!(1145833342.0));
    assert_eq!(value["tunggakan_bunga"], json!(0.0));
    assert_eq!(value["tunggakan_pokok"], json!(0.0));
    assert_eq!(value["total_angsuran"], json!(60998900.0));
    assert_eq!(value["status_permohonan"], json!("TETAP_JALAN"));
    assert_eq!(value["digabung"], json!(false));
    assert_eq!(value["keterangan"], Value::Null);
    assert_eq!(value["created_at"], json!("2026-11-26T08:24:48Z"));
    assert_eq!(value["updated_at"], json!("2026-11-26T08:24:48Z"));

    for field in [
        "plafon",
        "bakidebet",
        "tunggakan_bunga",
        "tunggakan_pokok",
        "total_angsuran",
    ] {
        assert!(value[field].is_number(), "{field} must be a JSON number");
    }
}

#[test]
fn summary_serializes_aggregates_as_numbers() {
    let summary = Summary {
        jumlah_fasilitas: 13,
        jumlah_aktif: 13,
        total_plafon: d("2500000000"),
        total_bakidebet: d("6911965175"),
        total_tunggakan: Decimal::ZERO,
        total_angsuran: d("412949800"),
        kualitas_terburuk: Some("LANCAR".into()),
    };

    let value = serde_json::to_value(&summary).expect("serialize summary");
    assert_eq!(value["jumlah_fasilitas"], json!(13));
    assert_eq!(value["jumlah_aktif"], json!(13));
    assert_eq!(value["total_plafon"], json!(2500000000.0));
    assert_eq!(value["total_bakidebet"], json!(6911965175.0));
    assert_eq!(value["total_tunggakan"], json!(0.0));
    assert_eq!(value["total_angsuran"], json!(412949800.0));
    assert_eq!(value["kualitas_terburuk"], json!("LANCAR"));
    assert!(value["total_bakidebet"].is_number());
}

#[test]
fn summary_serializes_an_empty_snapshot_as_zero_and_null() {
    let summary = Summary {
        jumlah_fasilitas: 0,
        jumlah_aktif: 0,
        total_plafon: Decimal::ZERO,
        total_bakidebet: Decimal::ZERO,
        total_tunggakan: Decimal::ZERO,
        total_angsuran: Decimal::ZERO,
        kualitas_terburuk: None,
    };

    let value = serde_json::to_value(&summary).expect("serialize summary");
    assert_eq!(value["jumlah_fasilitas"], json!(0));
    assert_eq!(value["total_bakidebet"], json!(0.0));
    assert_eq!(value["kualitas_terburuk"], Value::Null);
}

#[test]
fn audit_payload_carries_every_input_field() {
    let mut input = sample();
    input.nomor_pinjaman = Some("123".into());
    input.sistem_angsuran = Some("FLAT");
    input.jangka_waktu = Some(53);
    input.jenis_penggunaan = Some("MODAL_KERJA");
    input.plafon = d("1000000");
    input.digabung = true;
    input.keterangan = Some("restrukturisasi".into());

    let payload = audit_payload(&input);
    let obj = payload.as_object().expect("object");
    assert_eq!(obj.len(), 16);

    assert_eq!(payload["status_milik"], json!("DEBITUR"));
    assert_eq!(payload["nomor_pinjaman"], json!("123"));
    assert_eq!(payload["sistem_angsuran"], json!("FLAT"));
    assert_eq!(payload["jangka_waktu"], json!(53));
    assert_eq!(payload["jenis_penggunaan"], json!("MODAL_KERJA"));
    assert_eq!(payload["plafon"], json!(1000000.0));
    assert_eq!(payload["digabung"], json!(true));
    assert_eq!(payload["keterangan"], json!("restrukturisasi"));

    let empty = audit_payload(&sample());
    assert_eq!(empty["keterangan"], Value::Null);
    assert_eq!(empty["plafon"], json!(0.0));
}

// ---------------------------------------------------------------------------
// List query params and pagination
// ---------------------------------------------------------------------------

#[test]
fn non_empty_trims_and_discards_blank_filters() {
    assert_eq!(non_empty(None), None);
    assert_eq!(non_empty(Some(String::new())), None);
    assert_eq!(non_empty(Some("   ".into())), None);
    assert_eq!(non_empty(Some(" x ".into())), Some("x".into()));
}

#[test]
fn list_query_deserializes_optional_filters() {
    let q: ListQuery = serde_json::from_value(json!({
        "id_kredit": "107520260715165802",
        "id_debitur": "3303160707740000",
        "page": 2,
        "per_page": 50
    }))
    .expect("list query");
    assert_eq!(q.id_kredit.as_deref(), Some("107520260715165802"));
    assert_eq!(q.id_debitur.as_deref(), Some("3303160707740000"));
    assert_eq!(q.page, Some(2));
    assert_eq!(q.per_page, Some(50));

    let empty: ListQuery = serde_json::from_value(json!({})).expect("empty query");
    assert_eq!(empty.id_kredit, None);
    assert_eq!(empty.id_debitur, None);
    assert_eq!(empty.page, None);
    assert_eq!(empty.per_page, None);

    assert!(serde_json::from_value::<ListQuery>(json!({"page": "two"})).is_err());
}

#[test]
fn summary_query_deserializes_the_optional_id_kredit() {
    let q: IdQuery =
        serde_json::from_value(json!({"id_kredit": "107520260715165802"})).expect("id query");
    assert_eq!(q.id_kredit.as_deref(), Some("107520260715165802"));

    let empty: IdQuery = serde_json::from_value(json!({})).expect("empty query");
    assert_eq!(empty.id_kredit, None);
}

#[test]
fn list_pagination_rejects_bounds_and_computes_offset() {
    let page = PageParams {
        page: Some(3),
        per_page: Some(10),
    }
    .resolve()
    .expect("explicit page");
    assert_eq!((page.page, page.per_page, page.offset), (3, 10, 20));

    let err = match (PageParams {
        page: Some(0),
        per_page: Some(10),
    }
    .resolve())
    {
        Ok(_) => panic!("page 0 must be rejected"),
        Err(err) => err,
    };
    assert_eq!(err.code, Code::Validation);
    assert_eq!(err.message, "page minimal 1.");

    for per_page in [0, 201] {
        let err = match (PageParams {
            page: Some(1),
            per_page: Some(per_page),
        }
        .resolve())
        {
            Ok(_) => panic!("per_page {per_page} must be rejected"),
            Err(err) => err,
        };
        assert_eq!(err.code, Code::Validation);
        assert_eq!(err.message, "per_page harus 1..200.");
    }

    assert!(
        PageParams {
            page: Some(1),
            per_page: Some(200)
        }
        .resolve()
        .is_ok()
    );
}
