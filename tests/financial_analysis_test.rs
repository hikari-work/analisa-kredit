//! Pure unit coverage for analisa keuangan + repayment capacity.
//!
//! Everything here is deterministic: no Postgres, S3, network, sleeps, or
//! wall-clock time. Money stays `Decimal` and every amount is asserted exactly.

// The frozen harness trips `unused_assignments`; suppress it at the inclusion
// site rather than editing tests/common/mod.rs.
#[allow(unused_assignments)]
mod common;

use analisa_kredit::error::{ApiError, Code};
use analisa_kredit::modules::financial_analysis::computation::{
    build_income_statement, compute_balance_sheet, compute_capacity, net_profit,
};
use analisa_kredit::modules::financial_analysis::income_statement_item::{
    check_combo, combo_ok, group_item, kind_item,
};
use analisa_kredit::modules::financial_analysis::mapping::{
    kind_code, kind_label, period_code, period_label,
};
use analisa_kredit::modules::financial_analysis::shapes::{
    AggRow, AnalysisView, BalanceSheetRow, CapacityView, Header, HeaderRow, ItemRow,
};
use analisa_kredit::modules::financial_analysis::validation::{
    cif_valid, ensure_draft, reject_negative, required_money, required_text,
};
use analisa_kredit::shared::pagination::PageParams;
use chrono::{DateTime, Utc};
use rust_decimal::Decimal;
use serde_json::json;

fn d(value: &str) -> Decimal {
    value.parse().expect("decimal literal")
}

/// Fixed timestamp so serialization never depends on the wall clock.
fn at(value: &str) -> DateTime<Utc> {
    DateTime::parse_from_rfc3339(value)
        .expect("rfc3339 timestamp")
        .with_timezone(&Utc)
}

fn field<'a>(error: &'a ApiError, name: &str) -> Option<&'a str> {
    error.fields.as_ref()?.get(name)?.as_str()
}

/// The evidence figures from SPEC/06 §2 (form 060).
fn spec_balance_sheet() -> BalanceSheetRow {
    BalanceSheetRow {
        aktiva_kas: d("100000000"),
        aktiva_simpanan_di_bank: d("506292229"),
        aktiva_piutang: d("0"),
        aktiva_persediaan: d("14300000000"),
        aktiva_lainnya: d("1000000000"),
        aktiva_aset_tetap: d("12400000000"),
        aktiva_aset_tetap_penyusutan: d("36666667"),
        pasiva_hutang_usaha: d("0"),
        pasiva_hutang_bank: d("6078631843"),
        pasiva_modal: d("19311915219"),
        pasiva_rugi_laba_tahun_sebelumnya: d("2222805200"),
    }
}

fn spec_aggregate() -> AggRow {
    AggRow {
        pendapatan_usaha: d("3250173300"),
        pendapatan_lainnya: d("0"),
        biaya_usaha: d("2541900000"),
        biaya_rumah_tangga: d("52000000"),
        pajak: d("0"),
    }
}

fn spec_header_row(jenis_repayment: &str, periode_laporan: &str) -> HeaderRow {
    HeaderRow {
        id: 12,
        cif: "3303160707740000".into(),
        nama_debitur: "Debitur Uji".into(),
        id_kredit: Some("107520261203184712".into()),
        jenis_repayment: jenis_repayment.into(),
        periode_laporan: periode_laporan.into(),
        tahun: Some(2026),
        catatan: None,
        status: "DRAFT".into(),
        finalized_at: None,
        created_at: at("2026-01-02T03:04:05Z"),
        updated_at: at("2026-01-02T03:04:05Z"),
    }
}

// ---------------------------------------------------------------------------
// Legacy wire code <-> DB enum label mapping
// ---------------------------------------------------------------------------

#[test]
fn mapping_accepts_code_and_label() {
    assert_eq!(kind_label("1"), Some("USAHA_GT_100JT"));
    assert_eq!(kind_label("usaha_lte_100jt"), Some("USAHA_LTE_100JT"));
    assert_eq!(kind_code("POTONG_GAJI"), Some("2"));
    assert_eq!(kind_label("5"), None);
    assert_eq!(period_label("1"), Some("LAPORAN_KEUANGAN_TERBARU"));
    assert_eq!(
        period_label("LAPORAN_KEUANGAN_TERBARU"),
        Some("LAPORAN_KEUANGAN_TERBARU")
    );
    assert_eq!(period_code("LAPORAN_KEUANGAN_TERBARU"), Some("1"));
}

#[test]
fn mapping_trims_input_and_ignores_label_case() {
    assert_eq!(kind_label("  usaha_gt_100jt  "), Some("USAHA_GT_100JT"));
    assert_eq!(kind_label("Back_To_Back"), Some("BACK_TO_BACK"));
    assert_eq!(kind_label(" 4 "), Some("USAHA_LTE_100JT"));
    assert_eq!(
        period_label(" laporan_keuangan_terbaru "),
        Some("LAPORAN_KEUANGAN_TERBARU")
    );
}

#[test]
fn mapping_rejects_unknown_codes_and_codes_are_case_sensitive() {
    assert_eq!(kind_label("0"), None);
    assert_eq!(kind_label(""), None);
    assert_eq!(period_label("2"), None);
    assert_eq!(kind_code("POTONG_GAJI"), Some("2"));
    assert_eq!(kind_code("potong_gaji"), None);
    assert_eq!(period_code("laporan_keuangan_terbaru"), None);
    assert_eq!(period_code("2"), None);
}

// ---------------------------------------------------------------------------
// Validation shorthands
// ---------------------------------------------------------------------------

#[test]
fn cif_must_be_sixteen_ascii_digits() {
    assert!(cif_valid("3303160707740000"));
    assert!(cif_valid("9900000100000000"));
    assert!(!cif_valid("330316070774000"));
    assert!(!cif_valid("33031607077400000"));
    assert!(!cif_valid("330316070774000A"));
    assert!(!cif_valid(""));
    assert!(!cif_valid("3303-1607-7400-00"));
}

#[test]
fn required_text_trims_and_rejects_blank_values() {
    assert_eq!(
        required_text(Some("  Totok  ".into()), "nama").expect("trimmed"),
        "Totok"
    );

    let none = required_text(None, "nama").expect_err("missing value");
    assert_eq!(none.code, Code::Validation);
    assert_eq!(none.message, "nama wajib diisi.");
    assert_eq!(field(&none, "nama"), Some("wajib diisi"));

    let blank = required_text(Some("   ".into()), "nama").expect_err("blank value");
    assert_eq!(blank.code, Code::Validation);
    assert_eq!(field(&blank, "nama"), Some("wajib diisi"));
}

#[test]
fn required_money_rejects_only_missing_values() {
    assert_eq!(
        required_money(Some(Decimal::ZERO), "nominal").expect("zero is present"),
        Decimal::ZERO
    );

    let missing = required_money(None, "nominal").expect_err("missing value");
    assert_eq!(missing.code, Code::Validation);
    assert_eq!(missing.message, "nominal wajib diisi.");
    assert_eq!(field(&missing, "nominal"), Some("wajib diisi"));
}

#[test]
fn reject_negative_flags_amounts_below_zero() {
    let negative = reject_negative(d("-0.01"), "aktiva_kas").expect_err("negative");
    assert_eq!(negative.code, Code::Unprocessable);
    assert_eq!(negative.message, "Nilai tidak boleh negatif.");
    assert_eq!(field(&negative, "aktiva_kas"), Some("tidak boleh negatif"));

    assert!(reject_negative(Decimal::ZERO, "aktiva_kas").is_ok());
    assert!(reject_negative(d("1.00"), "aktiva_kas").is_ok());
}

#[test]
fn ensure_draft_blocks_final_rows() {
    let conflict = ensure_draft("FINAL").expect_err("FINAL is locked");
    assert_eq!(conflict.code, Code::Conflict);

    assert!(ensure_draft("DRAFT").is_ok());
}

// ---------------------------------------------------------------------------
// Income statement item mapping
// ---------------------------------------------------------------------------

#[test]
fn kind_item_normalizes_case_and_rejects_unknown() {
    assert_eq!(
        kind_item("  pendapatan ").expect("uppercased"),
        "PENDAPATAN"
    );
    assert_eq!(kind_item("Biaya").expect("uppercased"), "BIAYA");

    let err = kind_item("laba").expect_err("unknown kind");
    assert_eq!(err.code, Code::Validation);
    assert_eq!(field(&err, "jenis"), Some("harus PENDAPATAN atau BIAYA"));
}

#[test]
fn group_item_normalizes_case_and_rejects_unknown() {
    assert_eq!(group_item(" usaha ").expect("uppercased"), "USAHA");
    assert_eq!(group_item("lainnya").expect("uppercased"), "LAINNYA");
    assert_eq!(
        group_item("Rumah_Tangga").expect("uppercased"),
        "RUMAH_TANGGA"
    );

    let err = group_item("modal").expect_err("unknown group");
    assert_eq!(err.code, Code::Validation);
    assert_eq!(
        field(&err, "kelompok"),
        Some("harus USAHA, LAINNYA, atau RUMAH_TANGGA")
    );
}

#[test]
fn combo_matrix_allows_only_the_four_valid_pairs() {
    let valid = [
        ("PENDAPATAN", "USAHA"),
        ("PENDAPATAN", "LAINNYA"),
        ("BIAYA", "USAHA"),
        ("BIAYA", "RUMAH_TANGGA"),
    ];
    for (kind, group) in valid {
        assert!(combo_ok(kind, group), "{kind}/{group} must be valid");
        assert!(check_combo(kind, group).is_ok(), "{kind}/{group} must pass");
    }

    for (kind, group) in [("PENDAPATAN", "RUMAH_TANGGA"), ("BIAYA", "LAINNYA")] {
        assert!(!combo_ok(kind, group), "{kind}/{group} must be invalid");
        let err = check_combo(kind, group).expect_err("invalid pair");
        assert_eq!(err.code, Code::Unprocessable);
        assert_eq!(field(&err, "kelompok"), Some("tidak cocok dengan jenis"));
    }
}

// ---------------------------------------------------------------------------
// Laba rugi computation
// ---------------------------------------------------------------------------

#[test]
fn income_statement_matches_evidence_060() {
    let agg = spec_aggregate();
    assert_eq!(net_profit(&agg), d("656273300"));

    let view = build_income_statement(12, &agg, Vec::new());
    assert_eq!(view.analisa_id, 12);
    assert_eq!(view.pendapatan_usaha, d("3250173300"));
    assert_eq!(view.pendapatan_lainnya, d("0"));
    assert_eq!(view.pendapatan_total, d("3250173300"));
    assert_eq!(view.biaya_usaha, d("2541900000"));
    assert_eq!(view.biaya_rumah_tangga, d("52000000"));
    assert_eq!(view.biaya_total, d("2593900000"));
    assert_eq!(view.laba_kotor, d("656273300"));
    assert_eq!(view.pajak, d("0"));
    assert_eq!(view.laba_bersih, d("656273300"));
    assert!(view.items.is_empty());
}

#[test]
fn net_profit_subtracts_tax_and_household_costs() {
    let agg = AggRow {
        pendapatan_usaha: d("1000"),
        pendapatan_lainnya: d("500"),
        biaya_usaha: d("200"),
        biaya_rumah_tangga: d("100"),
        pajak: d("50"),
    };
    assert_eq!(net_profit(&agg), d("1150"));

    let item = ItemRow {
        id: 7,
        jenis: "PENDAPATAN".into(),
        kelompok: "USAHA".into(),
        coa1: "PENJUALAN".into(),
        keterangan: "Penjualan tunai".into(),
        nominal: d("1000"),
    };
    let view = build_income_statement(9, &agg, vec![item]);
    assert_eq!(view.pendapatan_total, d("1500"));
    assert_eq!(view.biaya_total, d("300"));
    assert_eq!(view.laba_kotor, d("1200"));
    assert_eq!(view.laba_bersih, d("1150"));
    assert_eq!(view.items.len(), 1);
    assert_eq!(view.items[0].id, 7);
}

// ---------------------------------------------------------------------------
// Neraca (balance sheet) computation
// ---------------------------------------------------------------------------

#[test]
fn balance_sheet_matches_spec_totals() {
    let view = compute_balance_sheet(12, &spec_balance_sheet(), d("656273300"));

    assert_eq!(view.analisa_id, 12);
    assert_eq!(view.aktiva.kas, d("100000000"));
    assert_eq!(view.aktiva.simpanan_di_bank, d("506292229"));
    assert_eq!(view.aktiva.piutang, d("0"));
    assert_eq!(view.aktiva.persediaan, d("14300000000"));
    assert_eq!(view.aktiva.lainnya, d("1000000000"));
    assert_eq!(view.aktiva.lancar_total, d("15906292229"));
    assert_eq!(view.aktiva.aset_tetap, d("12400000000"));
    assert_eq!(view.aktiva.penyusutan, d("36666667"));
    assert_eq!(view.aktiva.aset_tetap_total, d("12363333333"));
    assert_eq!(view.aktiva.total, d("28269625562"));

    assert_eq!(view.pasiva.hutang_usaha, d("0"));
    assert_eq!(view.pasiva.hutang_bank, d("6078631843"));
    assert_eq!(view.pasiva.total_hutang, d("6078631843"));
    assert_eq!(view.pasiva.modal, d("19311915219"));
    assert_eq!(view.pasiva.rugi_laba_tahun_sebelumnya, d("2222805200"));
    assert_eq!(view.pasiva.laba_rugi_tahun_berjalan, d("656273300"));
    assert_eq!(view.pasiva.total_modal, d("22190993719"));
    assert_eq!(view.pasiva.total, d("28269625562"));

    assert_eq!(view.selisih, Decimal::ZERO);
    assert_eq!(view.warning, None);
}

#[test]
fn balance_sheet_reports_imbalance_with_selisih_value() {
    let mut row = spec_balance_sheet();
    row.aktiva_kas = d("98750000"); // 1.250.000 less than the evidence figure

    let view = compute_balance_sheet(12, &row, d("656273300"));

    assert_eq!(view.aktiva.total, d("28268375562"));
    assert_eq!(view.pasiva.total, d("28269625562"));
    assert_eq!(view.selisih, d("-1250000"));

    let warning = view.warning.expect("imbalance must warn");
    assert!(
        warning.starts_with("Neraca tidak seimbang: selisih "),
        "{warning}"
    );
    assert!(warning.contains("-1250000"), "{warning}");
    assert!(
        warning.ends_with("Periksa input aktiva/pasiva."),
        "{warning}"
    );
}

#[test]
fn balance_sheet_treats_negative_modal_and_retained_loss_as_equity() {
    let row = BalanceSheetRow {
        aktiva_kas: Decimal::ZERO,
        aktiva_simpanan_di_bank: Decimal::ZERO,
        aktiva_piutang: Decimal::ZERO,
        aktiva_persediaan: Decimal::ZERO,
        aktiva_lainnya: Decimal::ZERO,
        aktiva_aset_tetap: Decimal::ZERO,
        aktiva_aset_tetap_penyusutan: Decimal::ZERO,
        pasiva_hutang_usaha: Decimal::ZERO,
        pasiva_hutang_bank: Decimal::ZERO,
        pasiva_modal: d("-1000"),
        pasiva_rugi_laba_tahun_sebelumnya: d("-500"),
    };

    let view = compute_balance_sheet(3, &row, d("-200"));
    assert_eq!(view.pasiva.total_modal, d("-1700"));
    assert_eq!(view.pasiva.total, d("-1700"));
    assert_eq!(view.selisih, d("1700"));
    assert!(view.warning.is_some());
}

#[test]
fn balance_sheet_fixed_assets_net_of_depreciation() {
    let mut row = spec_balance_sheet();
    row.aktiva_aset_tetap = d("1000");
    row.aktiva_aset_tetap_penyusutan = d("250");

    let view = compute_balance_sheet(1, &row, Decimal::ZERO);
    assert_eq!(view.aktiva.aset_tetap_total, d("750"));
    assert_eq!(view.aktiva.total, view.aktiva.lancar_total + d("750"));
}

// ---------------------------------------------------------------------------
// Repayment capacity computation
// ---------------------------------------------------------------------------

#[test]
fn capacity_matches_evidence_060() {
    let c = compute_capacity(d("656273300"), d("36666667"), d("60998900"));

    assert_eq!(c.total_angsuran_bulanan, d("60998900"));
    assert_eq!(c.angsuran_tahunan, d("731986800"));
    assert_eq!(c.laba_bersih, d("656273300"));
    assert_eq!(c.penyusutan, d("36666667"));
    assert_eq!(c.kapasitas_tahunan, d("692939967"));
    assert_eq!(c.rasio, Some(d("0.9467")));
    assert_eq!(c.status, "TIDAK_MEMADAI");
}

#[test]
fn capacity_with_zero_installment_is_not_computed() {
    let c = compute_capacity(d("100"), Decimal::ZERO, Decimal::ZERO);

    assert_eq!(c.angsuran_tahunan, Decimal::ZERO);
    assert_eq!(c.kapasitas_tahunan, d("100"));
    assert_eq!(c.rasio, None);
    assert_eq!(c.status, "TIDAK_DIHITUNG");
}

#[test]
fn capacity_at_ratio_one_is_adequate() {
    let c = compute_capacity(d("1200"), Decimal::ZERO, d("100"));

    assert_eq!(c.angsuran_tahunan, d("1200"));
    assert_eq!(c.rasio, Some(Decimal::ONE));
    assert_eq!(c.status, "MEMADAI");
}

#[test]
fn capacity_rounds_annual_installment_and_ratio() {
    // 33.333 * 12 = 399.996 -> 400.00; 400 / 400 = 1.0000.
    let c = compute_capacity(d("300"), d("100"), d("33.333"));
    assert_eq!(c.total_angsuran_bulanan, d("33.333"));
    assert_eq!(c.angsuran_tahunan, d("400"));
    assert_eq!(c.kapasitas_tahunan, d("400"));
    assert_eq!(c.rasio, Some(Decimal::ONE));
    assert_eq!(c.status, "MEMADAI");

    // 100 / 36 = 2.7777... -> 2.7778 (four decimal places).
    let c = compute_capacity(d("100"), Decimal::ZERO, d("3"));
    assert_eq!(c.angsuran_tahunan, d("36"));
    assert_eq!(c.rasio, Some(d("2.7778")));
    assert_eq!(c.status, "MEMADAI");
}

#[test]
fn capacity_below_one_is_not_adequate() {
    let c = compute_capacity(d("1199.88"), Decimal::ZERO, d("100"));

    assert_eq!(c.angsuran_tahunan, d("1200"));
    assert_eq!(c.rasio, Some(d("0.9999")));
    assert_eq!(c.status, "TIDAK_MEMADAI");
}

#[test]
fn capacity_clamps_negative_ratio_to_zero() {
    let c = compute_capacity(d("-100"), Decimal::ZERO, d("10"));

    assert_eq!(c.laba_bersih, d("-100"));
    assert_eq!(c.kapasitas_tahunan, d("-100"));
    assert_eq!(c.angsuran_tahunan, d("120"));
    assert_eq!(c.rasio, Some(Decimal::ZERO));
    assert_eq!(c.status, "TIDAK_MEMADAI");
}

#[test]
fn capacity_caps_ratio_at_the_currency_column_limit() {
    let c = compute_capacity(d("1000000000000"), Decimal::ZERO, Decimal::ONE);

    assert_eq!(c.angsuran_tahunan, d("12"));
    assert_eq!(c.rasio, Some(d("999999.9999")));
    assert_eq!(c.status, "MEMADAI");
}

// ---------------------------------------------------------------------------
// DTO serde mappings (detail / by-debitur response shapes)
// ---------------------------------------------------------------------------

#[test]
fn header_maps_db_labels_to_legacy_codes() {
    let header = Header::from(spec_header_row("POTONG_GAJI", "LAPORAN_KEUANGAN_TERBARU"));

    assert_eq!(header.id, 12);
    assert_eq!(header.cif, "3303160707740000");
    assert_eq!(header.jenis_repayment, "2");
    assert_eq!(header.jenis_repayment_label, "POTONG_GAJI");
    assert_eq!(header.periode_laporan, "1");
    assert_eq!(header.periode_laporan_label, "LAPORAN_KEUANGAN_TERBARU");
    assert_eq!(header.tahun, Some(2026));
}

#[test]
fn header_unknown_db_label_yields_empty_legacy_code() {
    let header = Header::from(spec_header_row("TIDAK_DIKENAL", "PERIODE_LAIN"));

    assert_eq!(header.jenis_repayment, "");
    assert_eq!(header.jenis_repayment_label, "TIDAK_DIKENAL");
    assert_eq!(header.periode_laporan, "");
    assert_eq!(header.periode_laporan_label, "PERIODE_LAIN");
}

#[test]
fn header_serializes_both_code_and_label() {
    let header = Header::from(spec_header_row(
        "USAHA_GT_100JT",
        "LAPORAN_KEUANGAN_TERBARU",
    ));
    let value = serde_json::to_value(&header).expect("serialize header");

    assert_eq!(value["jenis_repayment"], json!("1"));
    assert_eq!(value["jenis_repayment_label"], json!("USAHA_GT_100JT"));
    assert_eq!(value["periode_laporan"], json!("1"));
    assert_eq!(
        value["periode_laporan_label"],
        json!("LAPORAN_KEUANGAN_TERBARU")
    );
    assert_eq!(value["cif"], json!("3303160707740000"));
    assert_eq!(value["tahun"], json!(2026));
    assert!(value["catatan"].is_null());
    assert!(value["finalized_at"].is_null());
}

#[test]
fn item_row_serializes_amount_as_json_number() {
    let item = ItemRow {
        id: 7,
        jenis: "PENDAPATAN".into(),
        kelompok: "USAHA".into(),
        coa1: "PENJUALAN".into(),
        keterangan: "Penjualan tunai".into(),
        nominal: d("3250173300"),
    };
    let value = serde_json::to_value(&item).expect("serialize item");

    assert!(value["nominal"].is_number());
    assert_eq!(value["nominal"].as_f64(), Some(3_250_173_300.0));
    assert_eq!(value["jenis"], json!("PENDAPATAN"));
    assert_eq!(value["kelompok"], json!("USAHA"));
}

#[test]
fn analysis_view_flattens_header_and_computed_totals() {
    let agg = spec_aggregate();
    let income = build_income_statement(12, &agg, Vec::new());
    let neraca = compute_balance_sheet(12, &spec_balance_sheet(), income.laba_bersih);
    let aktiva_total = neraca.aktiva.total;
    let pasiva_total = neraca.pasiva.total;
    let selisih = neraca.selisih;

    let capacity = CapacityView {
        analisa_id: 12,
        total_angsuran_bulanan: d("60998900"),
        angsuran_tahunan: d("731986800"),
        laba_bersih: income.laba_bersih,
        penyusutan: d("36666667"),
        kapasitas_tahunan: d("692939967"),
        rasio: Some(d("0.9467")),
        status: "TIDAK_MEMADAI".into(),
        dihitung_at: at("2026-01-02T03:04:05Z"),
    };
    let view = AnalysisView {
        header: Header::from(spec_header_row("POTONG_GAJI", "LAPORAN_KEUANGAN_TERBARU")),
        neraca: Some(neraca),
        laba_rugi: income,
        repayment_capacity: Some(capacity),
        aktiva_total,
        pasiva_total,
        selisih,
        laba_bersih: d("656273300"),
    };
    let value = serde_json::to_value(&view).expect("serialize analysis");

    // #[serde(flatten)] puts the header fields at the top level.
    assert_eq!(value["id"], json!(12));
    assert_eq!(value["cif"], json!("3303160707740000"));
    assert_eq!(value["jenis_repayment"], json!("2"));
    assert_eq!(value["status"], json!("DRAFT"));

    assert_eq!(value["aktiva_total"].as_f64(), Some(28_269_625_562.0));
    assert_eq!(value["pasiva_total"].as_f64(), Some(28_269_625_562.0));
    assert_eq!(value["selisih"].as_f64(), Some(0.0));
    assert_eq!(value["laba_bersih"].as_f64(), Some(656_273_300.0));

    assert_eq!(
        value["neraca"]["aktiva"]["total"].as_f64(),
        Some(28_269_625_562.0)
    );
    assert_eq!(
        value["neraca"]["pasiva"]["total"].as_f64(),
        Some(28_269_625_562.0)
    );
    assert!(value["neraca"]["warning"].is_null());
    assert_eq!(
        value["laba_rugi"]["laba_bersih"].as_f64(),
        Some(656_273_300.0)
    );
    assert_eq!(
        value["repayment_capacity"]["status"],
        json!("TIDAK_MEMADAI")
    );
    assert_eq!(value["repayment_capacity"]["rasio"].as_f64(), Some(0.9467));
}

// ---------------------------------------------------------------------------
// List query pagination
// ---------------------------------------------------------------------------

#[test]
fn pagination_defaults_to_first_page_of_twenty_five() {
    let page = PageParams {
        page: None,
        per_page: None,
    }
    .resolve()
    .expect("defaults");

    assert_eq!(page.page, 1);
    assert_eq!(page.per_page, 25);
    assert_eq!(page.offset, 0);
}

#[test]
fn pagination_rejects_page_below_one() {
    let err = PageParams {
        page: Some(0),
        per_page: None,
    }
    .resolve()
    .err()
    .expect("page 0 must fail");

    assert_eq!(err.code, Code::Validation);
    assert_eq!(field(&err, "page"), Some("minimal 1"));
}

#[test]
fn pagination_rejects_per_page_outside_one_to_two_hundred() {
    for per_page in [0_i64, 201] {
        let err = PageParams {
            page: Some(1),
            per_page: Some(per_page),
        }
        .resolve()
        .err()
        .expect("per_page out of range");

        assert_eq!(err.code, Code::Validation, "per_page={per_page}");
        assert_eq!(field(&err, "per_page"), Some("harus 1..200"));
    }
}

#[test]
fn pagination_offset_supports_inner_pages() {
    let page = PageParams {
        page: Some(3),
        per_page: Some(10),
    }
    .resolve()
    .expect("valid page");

    assert_eq!(page.page, 3);
    assert_eq!(page.per_page, 10);
    assert_eq!(page.offset, 20);

    for per_page in [1_i64, 200] {
        let page = PageParams {
            page: Some(1),
            per_page: Some(per_page),
        }
        .resolve()
        .expect("boundary per_page");
        assert_eq!(page.per_page, per_page);
    }
}
