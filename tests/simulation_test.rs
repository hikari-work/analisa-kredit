//! Pure coverage for the `simulation` module (SPEC/10-simulasi.md, SIM-1..SIM-4).
//!
//! Everything here runs against the calculator, parser, and serde helpers with
//! no database, S3, network, or clock access. Money assertions use `Decimal`.

mod common;

use chrono::{DateTime, NaiveDate, Utc};
use rust_decimal::Decimal;
use serde::Serialize;
use serde_json::{Value, json};
use uuid::Uuid;

use analisa_kredit::error::{ApiError, Code};
use analisa_kredit::modules::simulation::calculator::{
    annuity_installment, compute_schedule, monthly_principal,
};
use analisa_kredit::modules::simulation::parse::{
    Input, RawQuery, SYSTEM, dec_req, int_req, parse_input, raw_from_body, text_req,
};
use analisa_kredit::modules::simulation::serde_helpers::{
    dec_ser, f64v, format_money, format_rate,
};
use analisa_kredit::modules::simulation::shapes::SaveResponse;
use analisa_kredit::shared::money::{parse_percent, parse_rupiah, round_rp, round_rupiah_up};

fn dec(s: &str) -> Decimal {
    s.parse().expect("decimal literal")
}

fn date(year: i32, month: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, day).expect("valid fixed date")
}

fn sample_input(amount: Decimal, term: i32, rate: Decimal, system: &str) -> Input {
    Input {
        jumlah: amount,
        jangka: term,
        suku: rate,
        sistem: system.to_string(),
        tanggal: date(2026, 7, 11),
    }
}

fn raw_valid() -> RawQuery {
    RawQuery {
        jumlah_kredit: Some("10000000".into()),
        jangka_waktu: Some("10".into()),
        suku_bunga: Some("10".into()),
        sistem_angsuran: Some("flat".into()),
        tanggal_realisasi: Some("2026-07-11".into()),
    }
}

fn assert_validation(err: &ApiError, field: &str, message: &str) {
    assert_eq!(err.code, Code::Validation, "{field}");
    assert_eq!(err.message, message, "{field}");
    let fields = err.fields.as_ref().expect("validation carries fields");
    assert_eq!(
        fields.get(field).and_then(Value::as_str),
        Some(message),
        "{field}"
    );
}

// ---------------------------------------------------------------------------
// Flat
// ---------------------------------------------------------------------------

#[test]
fn flat_matches_page_19() {
    let schedule = compute_schedule(&sample_input(
        Decimal::from(550_000_000),
        24,
        Decimal::from(9),
        "flat",
    ));
    assert_eq!(schedule.hasil.len(), 24);
    assert_eq!(schedule.hasil[0].bunga, Decimal::from(4_125_000));
    assert_eq!(schedule.hasil[0].pokok, Decimal::from(22_916_700));
    assert_eq!(schedule.hasil[0].total, Decimal::from(27_041_700));
    assert_eq!(schedule.angsuran_per_bulan, Some(Decimal::from(27_041_700)));
    assert_eq!(schedule.hasil.last().expect("rows").saldo, Decimal::ZERO);
}

#[test]
fn flat_keeps_constant_interest_and_installment() {
    let schedule = compute_schedule(&sample_input(
        Decimal::from(10_000_000),
        10,
        Decimal::from(10),
        "flat",
    ));
    let monthly_interest = schedule.hasil[0].bunga;
    for row in &schedule.hasil {
        assert_eq!(row.bunga, monthly_interest, "row {}", row.no);
        assert_eq!(row.total, row.pokok + row.bunga, "row {}", row.no);
    }
    assert_eq!(schedule.angsuran_per_bulan, Some(schedule.hasil[0].total));
}

#[test]
fn flat_adjusts_last_principal_to_close_balance() {
    let amount = Decimal::from(550_000_000);
    let schedule = compute_schedule(&sample_input(amount, 24, Decimal::from(9), "flat"));
    let constant_principal = schedule.hasil[0].pokok;
    for row in &schedule.hasil[..23] {
        assert_eq!(row.pokok, constant_principal, "row {}", row.no);
    }
    let last = schedule.hasil.last().expect("rows");
    assert_eq!(last.pokok, amount - constant_principal * Decimal::from(23));
    assert_eq!(last.saldo, Decimal::ZERO);
}

// ---------------------------------------------------------------------------
// Anuitas
// ---------------------------------------------------------------------------

#[test]
fn annuity_rounds_each_row_up_to_rupiah() {
    let schedule = compute_schedule(&sample_input(
        Decimal::from(10_000_000),
        10,
        Decimal::from(10),
        "anuitas",
    ));
    assert_eq!(schedule.angsuran_per_bulan, Some(Decimal::from(1_046_404)));
    assert_eq!(schedule.hasil[0].pokok, Decimal::from(963_070));
    assert_eq!(schedule.hasil[0].bunga, Decimal::from(83_334));
    assert_eq!(schedule.hasil.last().expect("rows").saldo, Decimal::ZERO);
    assert_eq!(schedule.total_bunga, Decimal::from(464_044));
    assert_eq!(schedule.total_pembayaran, Decimal::from(10_464_044));
    assert_eq!(
        schedule.hasil.last().expect("rows").total,
        Decimal::from(1_046_408)
    );
}

#[test]
fn annuity_installment_matches_spec_example() {
    let monthly_rate = Decimal::from(10) / Decimal::from(1200);
    assert_eq!(
        annuity_installment(Decimal::from(10_000_000), monthly_rate, 10),
        dec("1046403.81")
    );
}

#[test]
fn annuity_installment_zero_rate_divides_principal() {
    assert_eq!(
        annuity_installment(dec("12000000"), Decimal::ZERO, 12),
        dec("1000000")
    );
}

#[test]
fn zero_rate_annuity_splits_principal_equally() {
    let schedule = compute_schedule(&sample_input(
        Decimal::from(12_000_000),
        12,
        Decimal::ZERO,
        "anuitas",
    ));
    assert_eq!(schedule.total_bunga, Decimal::ZERO);
    assert_eq!(schedule.hasil.last().expect("rows").saldo, Decimal::ZERO);
    for row in &schedule.hasil {
        assert_eq!(row.bunga, Decimal::ZERO, "row {}", row.no);
        assert_eq!(row.pokok, Decimal::from(1_000_000), "row {}", row.no);
    }
}

// ---------------------------------------------------------------------------
// Efektif / BT (declining balance)
// ---------------------------------------------------------------------------

#[test]
fn effective_schedule_rounds_interest_up() {
    let schedule = compute_schedule(&sample_input(
        Decimal::from(10_000_000),
        10,
        Decimal::from(10),
        "efektif",
    ));
    assert_eq!(schedule.hasil[0].pokok, Decimal::from(1_000_000));
    assert_eq!(schedule.hasil[0].bunga, Decimal::from(83_334));
    assert_eq!(schedule.hasil[0].total, Decimal::from(1_083_334));
    assert_eq!(schedule.hasil[0].saldo, Decimal::from(9_000_000));
    assert_eq!(schedule.hasil[9].bunga, Decimal::from(8_334));
    assert_eq!(schedule.hasil[9].saldo, Decimal::ZERO);
    assert_eq!(schedule.total_bunga, Decimal::from(458_337));
    assert_eq!(schedule.total_pembayaran, Decimal::from(10_458_337));
}

#[test]
fn effective_matches_requested_whole_rupiah_table() {
    let schedule = compute_schedule(&sample_input(
        Decimal::from(10_000_000),
        12,
        Decimal::from(20),
        "efektif",
    ));
    let first = &schedule.hasil[0];
    assert_eq!(first.no, 1);
    assert_eq!(first.pokok, Decimal::from(833_300));
    assert_eq!(first.bunga, Decimal::from(166_667));
    assert_eq!(first.total, Decimal::from(999_967));
    assert_eq!(first.saldo, Decimal::from(9_166_700));

    let last = &schedule.hasil[11];
    assert_eq!(last.no, 12);
    assert_eq!(last.pokok, Decimal::from(833_700));
    assert_eq!(last.bunga, Decimal::from(13_895));
    assert_eq!(last.total, Decimal::from(847_595));
    assert_eq!(last.saldo, Decimal::ZERO);
}

#[test]
fn effective_and_bt_produce_identical_schedules() {
    let efektif = compute_schedule(&sample_input(
        Decimal::from(10_000_000),
        10,
        Decimal::from(10),
        "efektif",
    ));
    let bt = compute_schedule(&sample_input(
        Decimal::from(10_000_000),
        10,
        Decimal::from(10),
        "bt",
    ));
    assert_eq!(efektif.total_bunga, bt.total_bunga);
    assert_eq!(efektif.total_pembayaran, bt.total_pembayaran);
    assert_eq!(efektif.hasil.len(), bt.hasil.len());
    for (left, right) in efektif.hasil.iter().zip(&bt.hasil) {
        assert_eq!(left.no, right.no);
        assert_eq!(left.tanggal, right.tanggal);
        assert_eq!(left.pokok, right.pokok);
        assert_eq!(left.bunga, right.bunga);
        assert_eq!(left.total, right.total);
        assert_eq!(left.saldo, right.saldo);
    }
}

// ---------------------------------------------------------------------------
// All five systems: invariants (SPEC §5.7)
// ---------------------------------------------------------------------------

#[test]
fn every_system_has_n_rows_and_closes_at_zero() {
    for system in SYSTEM {
        let schedule = compute_schedule(&sample_input(
            Decimal::from(10_000_000),
            10,
            Decimal::from(10),
            system,
        ));
        assert_eq!(schedule.hasil.len(), 10, "{system}");
        assert_eq!(
            schedule.hasil.last().expect("rows").saldo,
            Decimal::ZERO,
            "{system}"
        );
        let total_principal: Decimal = schedule.hasil.iter().map(|r| r.pokok).sum();
        assert_eq!(total_principal, Decimal::from(10_000_000), "{system}");
    }
}

#[test]
fn all_systems_keep_schedule_invariants() {
    let amount = Decimal::from(10_000_000);
    let term = 10;
    for system in SYSTEM {
        let schedule = compute_schedule(&sample_input(amount, term, Decimal::from(10), system));
        assert_eq!(schedule.hasil.len(), term as usize, "{system}: row count");
        let mut previous_date = date(2000, 1, 1);
        for (index, row) in schedule.hasil.iter().enumerate() {
            assert_eq!(row.no, index as i32 + 1, "{system}: nomor urut");
            assert_eq!(
                row.total,
                row.pokok + row.bunga,
                "{system}: total row {}",
                row.no
            );
            assert!(row.pokok >= Decimal::ZERO, "{system}: negative pokok");
            assert!(row.bunga >= Decimal::ZERO, "{system}: negative bunga");
            assert!(row.saldo >= Decimal::ZERO, "{system}: negative saldo");
            assert!(row.tanggal > previous_date, "{system}: tanggal must rise");
            previous_date = row.tanggal;
        }
        let total_principal: Decimal = schedule.hasil.iter().map(|r| r.pokok).sum();
        let total_interest: Decimal = schedule.hasil.iter().map(|r| r.bunga).sum();
        let total_payment: Decimal = schedule.hasil.iter().map(|r| r.total).sum();
        assert_eq!(total_principal, amount, "{system}: sum pokok");
        assert_eq!(
            schedule.total_bunga, total_interest,
            "{system}: total bunga"
        );
        assert_eq!(
            schedule.total_pembayaran, total_payment,
            "{system}: total pembayaran"
        );
        assert_eq!(
            schedule.hasil.last().expect("rows").saldo,
            Decimal::ZERO,
            "{system}: closing saldo"
        );
    }
}

#[test]
fn every_monetary_cell_is_whole_rupiah_for_all_systems() {
    for (amount, term, rate) in [
        (Decimal::from(10_000_000), 10, Decimal::from(10)),
        (Decimal::from(550_000_000), 24, Decimal::from(9)),
    ] {
        for system in SYSTEM {
            let schedule = compute_schedule(&sample_input(amount, term, rate, system));
            for row in &schedule.hasil {
                let ctx = format!("{system} {amount}/{term}/{rate} row {}", row.no);
                assert!(row.pokok.fract().is_zero(), "{ctx}: pokok {}", row.pokok);
                assert!(row.bunga.fract().is_zero(), "{ctx}: bunga {}", row.bunga);
                assert!(row.total.fract().is_zero(), "{ctx}: total {}", row.total);
                assert!(row.saldo.fract().is_zero(), "{ctx}: saldo {}", row.saldo);
                assert_eq!(row.total, row.pokok + row.bunga, "{ctx}: total");
            }
            assert_eq!(
                schedule.hasil.last().expect("rows").saldo,
                Decimal::ZERO,
                "{system}: closing saldo"
            );
        }
    }
}

#[test]
fn fractional_input_is_ceiled_to_whole_rupiah() {
    let schedule = compute_schedule(&sample_input(dec("10000000.50"), 12, dec("20"), "efektif"));
    assert_eq!(schedule.jumlah_kredit, Decimal::from(10_000_001));
    for row in &schedule.hasil {
        let ctx = format!("row {}", row.no);
        assert!(row.pokok.fract().is_zero(), "{ctx}: pokok {}", row.pokok);
        assert!(row.bunga.fract().is_zero(), "{ctx}: bunga {}", row.bunga);
        assert!(row.total.fract().is_zero(), "{ctx}: total {}", row.total);
        assert!(row.saldo.fract().is_zero(), "{ctx}: saldo {}", row.saldo);
    }
    let total_principal: Decimal = schedule.hasil.iter().map(|r| r.pokok).sum();
    assert_eq!(total_principal, Decimal::from(10_000_001));
    assert_eq!(schedule.hasil.last().expect("rows").saldo, Decimal::ZERO);
}

#[test]
fn annuity_never_has_negative_principal_on_extreme_inputs() {
    let cases: [(i64, i32, &str); 6] = [
        (9_409, 600, "99.99"),
        (1, 600, "99.99"),
        (150, 600, "0"),
        (10_000_000, 600, "99.99"),
        (10_000_000, 360, "95"),
        (999_999_999_999, 600, "99.99"),
    ];
    for (amount, term, rate) in cases {
        let input = sample_input(Decimal::from(amount), term, dec(rate), "anuitas");
        let schedule = compute_schedule(&input);
        let ctx = format!("anuitas {amount}/{term}/{rate}");
        assert_eq!(schedule.hasil.len(), term as usize, "{ctx}: row count");
        for row in &schedule.hasil {
            assert!(
                row.pokok >= Decimal::ZERO,
                "{ctx}: row {} pokok {}",
                row.no,
                row.pokok
            );
            assert!(
                row.bunga >= Decimal::ZERO,
                "{ctx}: row {} bunga {}",
                row.no,
                row.bunga
            );
            assert!(
                row.saldo >= Decimal::ZERO,
                "{ctx}: row {} saldo {}",
                row.no,
                row.saldo
            );
            assert_eq!(
                row.total,
                row.pokok + row.bunga,
                "{ctx}: row {} total",
                row.no
            );
            assert!(
                row.pokok.fract().is_zero(),
                "{ctx}: row {} pokok {}",
                row.no,
                row.pokok
            );
            assert!(
                row.bunga.fract().is_zero(),
                "{ctx}: row {} bunga {}",
                row.no,
                row.bunga
            );
            assert!(
                row.total.fract().is_zero(),
                "{ctx}: row {} total {}",
                row.no,
                row.total
            );
            assert!(
                row.saldo.fract().is_zero(),
                "{ctx}: row {} saldo {}",
                row.no,
                row.saldo
            );
        }
        assert_eq!(
            schedule.hasil.last().expect("rows").saldo,
            Decimal::ZERO,
            "{ctx}: closing saldo"
        );
        let row0 = &schedule.hasil[0];
        let installment = schedule
            .angsuran_per_bulan
            .expect("anuitas has installment");
        assert!(
            installment >= row0.bunga,
            "{ctx}: installment {installment} must cover row0 interest {}",
            row0.bunga
        );
    }
}

#[test]
fn extreme_inputs_stay_whole_and_close_for_all_systems() {
    let cases: [(i64, i32, &str); 5] = [
        (1, 1, "0"),
        (1, 600, "99.99"),
        (150, 600, "0"),
        (10_000_000, 600, "99.99"),
        (999_999_999_999, 1, "99.99"),
    ];
    for (amount, term, rate) in cases {
        let input_amount = Decimal::from(amount);
        for system in SYSTEM {
            let schedule = compute_schedule(&sample_input(input_amount, term, dec(rate), system));
            let ctx = format!("{system} {amount}/{term}/{rate}");
            assert_eq!(schedule.hasil.len(), term as usize, "{ctx}: row count");
            for row in &schedule.hasil {
                assert!(
                    row.pokok.fract().is_zero(),
                    "{ctx}: row {} pokok {}",
                    row.no,
                    row.pokok
                );
                assert!(
                    row.bunga.fract().is_zero(),
                    "{ctx}: row {} bunga {}",
                    row.no,
                    row.bunga
                );
                assert!(
                    row.total.fract().is_zero(),
                    "{ctx}: row {} total {}",
                    row.no,
                    row.total
                );
                assert!(
                    row.saldo.fract().is_zero(),
                    "{ctx}: row {} saldo {}",
                    row.no,
                    row.saldo
                );
                assert!(
                    row.pokok >= Decimal::ZERO,
                    "{ctx}: row {} negative pokok",
                    row.no
                );
                assert!(
                    row.bunga >= Decimal::ZERO,
                    "{ctx}: row {} negative bunga",
                    row.no
                );
                assert!(
                    row.saldo >= Decimal::ZERO,
                    "{ctx}: row {} negative saldo",
                    row.no
                );
                assert_eq!(
                    row.total,
                    row.pokok + row.bunga,
                    "{ctx}: row {} total",
                    row.no
                );
            }
            assert_eq!(
                schedule.hasil.last().expect("rows").saldo,
                Decimal::ZERO,
                "{ctx}: closing saldo"
            );
            let total_principal: Decimal = schedule.hasil.iter().map(|r| r.pokok).sum();
            assert_eq!(
                total_principal,
                round_rupiah_up(input_amount),
                "{ctx}: sum pokok"
            );
        }
    }
}

#[test]
fn variable_systems_have_no_fixed_installment() {
    for system in ["bt", "efektif", "rc"] {
        let schedule = compute_schedule(&sample_input(
            Decimal::from(10_000_000),
            10,
            Decimal::from(10),
            system,
        ));
        assert_eq!(schedule.angsuran_per_bulan, None, "{system}");
    }
    for system in ["anuitas", "flat"] {
        let schedule = compute_schedule(&sample_input(
            Decimal::from(10_000_000),
            10,
            Decimal::from(10),
            system,
        ));
        assert!(schedule.angsuran_per_bulan.is_some(), "{system}");
    }
}

#[test]
fn single_month_term_is_one_closing_row() {
    let amount = Decimal::from(1_000_000);
    for system in SYSTEM {
        let schedule = compute_schedule(&sample_input(amount, 1, Decimal::from(12), system));
        assert_eq!(schedule.hasil.len(), 1, "{system}");
        let row = &schedule.hasil[0];
        assert_eq!(row.no, 1, "{system}");
        assert_eq!(row.pokok, amount, "{system}");
        assert_eq!(row.saldo, Decimal::ZERO, "{system}");
        assert_eq!(row.total, row.pokok + row.bunga, "{system}");
        assert_eq!(schedule.total_pembayaran, row.total, "{system}");
    }
}

#[test]
fn zero_rate_schedules_have_no_interest() {
    let amount = Decimal::from(6_000_000);
    for system in SYSTEM {
        let schedule = compute_schedule(&sample_input(amount, 6, Decimal::ZERO, system));
        assert_eq!(schedule.total_bunga, Decimal::ZERO, "{system}");
        assert_eq!(schedule.total_pembayaran, amount, "{system}");
        for row in &schedule.hasil {
            assert_eq!(row.bunga, Decimal::ZERO, "{system}: row {}", row.no);
            assert!(row.pokok >= Decimal::ZERO, "{system}: row {}", row.no);
        }
    }
}

#[test]
fn schedule_echoes_input_parameters() {
    let input = sample_input(Decimal::from(1_000_000), 3, Decimal::from(12), "flat");
    let schedule = compute_schedule(&input);
    assert_eq!(schedule.jumlah_kredit, input.jumlah);
    assert_eq!(schedule.jangka_waktu, 3);
    assert_eq!(schedule.suku_bunga, input.suku);
    assert_eq!(schedule.sistem_angsuran, "flat");
    assert_eq!(schedule.tanggal_realisasi, input.tanggal);
}

// ---------------------------------------------------------------------------
// Due-date math
// ---------------------------------------------------------------------------

#[test]
fn dates_step_one_month() {
    let schedule = compute_schedule(&sample_input(
        Decimal::from(1_000_000),
        2,
        Decimal::ZERO,
        "efektif",
    ));
    assert_eq!(schedule.hasil[0].tanggal, date(2026, 8, 11));
    assert_eq!(schedule.hasil[1].tanggal, date(2026, 9, 11));
}

#[test]
fn due_dates_clamp_to_month_end() {
    let mut input = sample_input(Decimal::from(1_000_000), 2, Decimal::ZERO, "flat");
    input.tanggal = date(2024, 1, 31);
    let schedule = compute_schedule(&input);
    assert_eq!(schedule.hasil[0].tanggal, date(2024, 2, 29));
    assert_eq!(schedule.hasil[1].tanggal, date(2024, 3, 31));
}

#[test]
fn due_dates_use_non_leap_february() {
    let mut input = sample_input(Decimal::from(1_000_000), 1, Decimal::ZERO, "flat");
    input.tanggal = date(2026, 1, 31);
    let schedule = compute_schedule(&input);
    assert_eq!(schedule.hasil[0].tanggal, date(2026, 2, 28));
}

// ---------------------------------------------------------------------------
// Pure calculator helpers
// ---------------------------------------------------------------------------

#[test]
fn monthly_principal_rounds_like_legacy_page_19() {
    assert_eq!(
        monthly_principal(Decimal::from(550_000_000), 24),
        Decimal::from(22_916_700)
    );
    assert_eq!(
        monthly_principal(Decimal::from(10_000_000), 10),
        Decimal::from(1_000_000)
    );
}

#[test]
fn monthly_principal_leaves_the_last_row_non_negative() {
    for (amount, term) in [
        (Decimal::from(10_000_000), 10),
        (Decimal::from(150), 3),
        (Decimal::from(7_777_777), 7),
    ] {
        let principal = monthly_principal(amount, term);
        assert_eq!(
            principal % Decimal::from(100),
            Decimal::ZERO,
            "not a multiple of 100 for {amount}/{term}"
        );
        assert!(
            principal * Decimal::from(term - 1) <= amount,
            "first rows exceed balance for {amount}/{term}"
        );
    }
}

// ---------------------------------------------------------------------------
// Parsing: valid input
// ---------------------------------------------------------------------------

#[test]
fn parse_input_accepts_valid_numbers_and_normalizes_system() {
    let raw = raw_from_body(json!({
        "jumlah_kredit": 10_000_000,
        "jangka_waktu": 10,
        "suku_bunga": 10,
        "sistem_angsuran": "ANUITAS",
        "tanggal_realisasi": "2026-07-11",
    }));
    let input = parse_input(raw).expect("valid input");
    assert_eq!(input.jumlah, Decimal::from(10_000_000));
    assert_eq!(input.jangka, 10);
    assert_eq!(input.suku, Decimal::from(10));
    assert_eq!(input.sistem, "anuitas");
    assert_eq!(input.tanggal, date(2026, 7, 11));
}

#[test]
fn parse_input_accepts_every_supported_system() {
    for system in SYSTEM {
        let mut raw = raw_valid();
        raw.sistem_angsuran = Some(format!("  {system} "));
        let input = parse_input(raw).unwrap_or_else(|_| panic!("system {system} rejected"));
        assert_eq!(input.sistem, system);
    }
}

#[test]
fn parse_input_rounds_amount_to_two_decimals() {
    let mut raw = raw_valid();
    raw.jumlah_kredit = Some("10000000.999".into());
    assert_eq!(
        parse_input(raw).expect("rounded up").jumlah,
        dec("10000001.00")
    );

    let mut raw = raw_valid();
    raw.jumlah_kredit = Some("10000000.994".into());
    assert_eq!(
        parse_input(raw).expect("rounded down").jumlah,
        dec("10000000.99")
    );
}

#[test]
fn parse_input_accepts_amount_boundaries() {
    let mut raw = raw_valid();
    raw.jumlah_kredit = Some("999999999999.99".into());
    raw.jangka_waktu = Some("1".into());
    raw.suku_bunga = Some("0".into());
    raw.tanggal_realisasi = Some("2000-01-01".into());
    let input = parse_input(raw).expect("maximum amount is accepted");
    assert_eq!(input.jumlah, dec("999999999999.99"));

    let mut raw = raw_valid();
    raw.jumlah_kredit = Some("1000000000000".into());
    let err = parse_input(raw).err().expect("above maximum amount");
    assert_validation(&err, "jumlah_kredit", "Jumlah pinjaman tidak valid.");
}

#[test]
fn parse_input_enforces_term_bounds() {
    let mut raw = raw_valid();
    raw.jangka_waktu = Some("1".into());
    assert_eq!(parse_input(raw).expect("minimum term").jangka, 1);

    let mut raw = raw_valid();
    raw.jangka_waktu = Some("600".into());
    assert_eq!(parse_input(raw).expect("maximum term").jangka, 600);

    for term in ["0", "601", "-1", "1.5"] {
        let mut raw = raw_valid();
        raw.jangka_waktu = Some(term.into());
        let err = parse_input(raw)
            .err()
            .unwrap_or_else(|| panic!("term {term} must be rejected"));
        assert_validation(&err, "jangka_waktu", "Jangka waktu tidak valid.");
    }
}

#[test]
fn parse_input_enforces_rate_bounds() {
    for rate in ["0", "99.99"] {
        let mut raw = raw_valid();
        raw.suku_bunga = Some(rate.into());
        parse_input(raw).unwrap_or_else(|_| panic!("rate {rate} must be accepted"));
    }
    for rate in ["-0.01", "100"] {
        let mut raw = raw_valid();
        raw.suku_bunga = Some(rate.into());
        let err = parse_input(raw)
            .err()
            .unwrap_or_else(|| panic!("rate {rate} must be rejected"));
        assert_validation(&err, "suku_bunga", "Bunga per tahun tidak valid.");
    }
}

#[test]
fn parse_input_enforces_date_range_and_format() {
    for good in ["2000-01-01", "2100-12-31", "2026-07-11"] {
        let mut raw = raw_valid();
        raw.tanggal_realisasi = Some(good.into());
        parse_input(raw).unwrap_or_else(|_| panic!("date {good} must be accepted"));
    }
    for bad in [
        "1999-12-31",
        "2101-01-01",
        "2026-13-01",
        "2026-02-30",
        "11-07-2026",
        "bukan-tanggal",
    ] {
        let mut raw = raw_valid();
        raw.tanggal_realisasi = Some(bad.into());
        let err = parse_input(raw)
            .err()
            .unwrap_or_else(|| panic!("date {bad} must be rejected"));
        assert_validation(&err, "tanggal_realisasi", "Tgl. Realisasi tidak valid.");
    }
}

// ---------------------------------------------------------------------------
// Parsing: invalid input
// ---------------------------------------------------------------------------

#[test]
fn parse_input_rejects_non_positive_amount() {
    for amount in ["0", "-1", "0.00"] {
        let mut raw = raw_valid();
        raw.jumlah_kredit = Some(amount.into());
        let err = parse_input(raw)
            .err()
            .unwrap_or_else(|| panic!("amount {amount} must be rejected"));
        assert_validation(&err, "jumlah_kredit", "Jumlah pinjaman tidak valid.");
    }
}

#[test]
fn parse_input_rejects_non_numeric_amount() {
    let mut raw = raw_valid();
    raw.jumlah_kredit = Some("sepuluh juta".into());
    let err = parse_input(raw).err().expect("non-numeric amount");
    assert_validation(&err, "jumlah_kredit", "Jumlah pinjaman tidak valid.");
}

#[test]
fn parse_input_rejects_legacy_comma_formatted_amount() {
    let mut raw = raw_valid();
    raw.jumlah_kredit = Some("10,000,000".into());
    let err = parse_input(raw)
        .err()
        .expect("comma formatting is a UI adapter concern");
    assert_validation(&err, "jumlah_kredit", "Jumlah pinjaman tidak valid.");
}

#[test]
fn parse_input_rejects_unknown_system() {
    let mut raw = raw_valid();
    raw.sistem_angsuran = Some("tetap".into());
    let err = parse_input(raw).err().expect("unknown system");
    assert_validation(&err, "sistem_angsuran", "Sistem angsuran tidak valid.");
}

#[test]
fn parse_input_reports_each_missing_field_as_required() {
    let cases: [(&str, &str); 5] = [
        ("jumlah_kredit", "Jumlah pinjaman wajib diisi."),
        ("jangka_waktu", "Jangka waktu wajib diisi."),
        ("suku_bunga", "Bunga per tahun wajib diisi."),
        ("sistem_angsuran", "Sistem angsuran wajib diisi."),
        ("tanggal_realisasi", "Tgl. Realisasi wajib diisi."),
    ];
    for (field, message) in cases {
        let mut raw = raw_valid();
        match field {
            "jumlah_kredit" => raw.jumlah_kredit = None,
            "jangka_waktu" => raw.jangka_waktu = None,
            "suku_bunga" => raw.suku_bunga = None,
            "sistem_angsuran" => raw.sistem_angsuran = None,
            "tanggal_realisasi" => raw.tanggal_realisasi = None,
            other => panic!("unexpected field {other}"),
        }
        let err = parse_input(raw)
            .err()
            .unwrap_or_else(|| panic!("missing {field} must fail"));
        assert_validation(&err, field, message);
    }
}

#[test]
fn raw_from_body_stringifies_numbers_and_nulls() {
    let raw = raw_from_body(json!({
        "jumlah_kredit": 10_000_000,
        "jangka_waktu": 10,
        "suku_bunga": 10.5,
        "sistem_angsuran": "flat",
        "tanggal_realisasi": null,
    }));
    assert_eq!(raw.jumlah_kredit.as_deref(), Some("10000000"));
    assert_eq!(raw.jangka_waktu.as_deref(), Some("10"));
    assert_eq!(raw.suku_bunga.as_deref(), Some("10.5"));
    assert_eq!(raw.sistem_angsuran.as_deref(), Some("flat"));
    assert_eq!(raw.tanggal_realisasi.as_deref(), Some(""));
}

#[test]
fn raw_from_body_defaults_for_non_object_and_flags_unsupported_values() {
    let raw = raw_from_body(json!([1, 2, 3]));
    assert!(raw.jumlah_kredit.is_none());
    assert!(raw.tanggal_realisasi.is_none());

    let raw = raw_from_body(json!({ "jumlah_kredit": ["not", "a", "scalar"] }));
    assert_eq!(raw.jumlah_kredit.as_deref(), Some("!"));
    let err = parse_input(raw).err().expect("unsupported value type");
    assert_validation(&err, "jumlah_kredit", "Jumlah pinjaman tidak valid.");
}

#[test]
fn dec_req_trims_and_rejects_blank() {
    assert_eq!(
        dec_req(Some(" 10.5 ".into()), "field", "required", "invalid").expect("trimmed decimal"),
        dec("10.5")
    );
    let err = dec_req(Some("   ".into()), "field", "required", "invalid").expect_err("blank");
    assert_validation(&err, "field", "required");
    let err = dec_req(None, "field", "required", "invalid").expect_err("missing");
    assert_validation(&err, "field", "required");
    let err = dec_req(Some("abc".into()), "field", "required", "invalid").expect_err("malformed");
    assert_validation(&err, "field", "invalid");
}

#[test]
fn int_req_parses_integers_and_rejects_blanks() {
    assert_eq!(
        int_req(Some("600".into()), "field", "required", "invalid").expect("integer"),
        600
    );
    let err = int_req(Some("1.5".into()), "field", "required", "invalid").expect_err("not int");
    assert_validation(&err, "field", "invalid");
    let err = int_req(Some("".into()), "field", "required", "invalid").expect_err("blank");
    assert_validation(&err, "field", "required");
}

#[test]
fn text_req_trims_and_requires_content() {
    assert_eq!(
        text_req(Some("  ANUITAS ".into()), "field", "required").expect("trimmed text"),
        "ANUITAS"
    );
    let err = text_req(Some("   ".into()), "field", "required").expect_err("blank");
    assert_validation(&err, "field", "required");
    let err = text_req(None, "field", "required").expect_err("missing");
    assert_validation(&err, "field", "required");
}

// ---------------------------------------------------------------------------
// Serde shapes
// ---------------------------------------------------------------------------

#[test]
fn schedule_serializes_money_as_json_numbers_and_null_installment() {
    let schedule = compute_schedule(&sample_input(
        Decimal::from(10_000_000),
        10,
        Decimal::from(10),
        "bt",
    ));
    let value = serde_json::to_value(&schedule).expect("serialize schedule");
    assert_eq!(value["sistem_angsuran"], json!("bt"));
    assert_eq!(value["jangka_waktu"], json!(10));
    assert_eq!(value["tanggal_realisasi"], json!("2026-07-11"));
    assert_eq!(value["jumlah_kredit"].as_f64(), Some(10_000_000.0));
    assert_eq!(value["suku_bunga"].as_f64(), Some(10.0));
    assert_eq!(value["angsuran_per_bulan"], Value::Null);
    let rows = value["hasil"].as_array().expect("rows array");
    assert_eq!(rows.len(), 10);
    assert_eq!(rows[0]["no"], json!(1));
    assert_eq!(rows[0]["tanggal"], json!("2026-08-11"));
    assert_eq!(rows[0]["pokok"].as_f64(), Some(1_000_000.0));
    assert_eq!(rows[0]["bunga"].as_f64(), Some(83_334.0));
    assert_eq!(rows[0]["total"].as_f64(), Some(1_083_334.0));
}

#[test]
fn fixed_installment_serializes_as_number() {
    let schedule = compute_schedule(&sample_input(
        Decimal::from(10_000_000),
        10,
        Decimal::from(10),
        "anuitas",
    ));
    let value = serde_json::to_value(&schedule).expect("serialize schedule");
    assert_eq!(value["angsuran_per_bulan"].as_f64(), Some(1_046_404.0));
}

#[derive(Serialize)]
struct SerOption(#[serde(serialize_with = "dec_ser::serialize_option")] Option<Decimal>);

#[derive(Serialize)]
struct SerNumber(#[serde(serialize_with = "dec_ser::serialize")] Decimal);

#[test]
fn dec_ser_helpers_serialize_option_and_number() {
    assert_eq!(
        serde_json::to_value(SerOption(Some(dec("1234.50")))).expect("some"),
        json!(1234.5)
    );
    assert_eq!(
        serde_json::to_value(SerOption(None)).expect("none"),
        Value::Null
    );
    assert_eq!(
        serde_json::to_value(SerNumber(dec("83.33"))).expect("number"),
        json!(83.33)
    );
}

#[test]
fn save_response_flattens_schedule_fields() {
    let schedule = compute_schedule(&sample_input(
        Decimal::from(1_000_000),
        1,
        Decimal::ZERO,
        "flat",
    ));
    let response = SaveResponse {
        id: Uuid::nil(),
        created_at: DateTime::<Utc>::from_timestamp(0, 0).expect("epoch"),
        jadwal: schedule,
    };
    let value = serde_json::to_value(&response).expect("serialize save response");
    assert_eq!(value["id"], json!("00000000-0000-0000-0000-000000000000"));
    assert!(value.get("created_at").is_some());
    assert_eq!(value["jumlah_kredit"].as_f64(), Some(1_000_000.0));
    assert_eq!(value["sistem_angsuran"], json!("flat"));
    assert_eq!(value["hasil"].as_array().expect("rows").len(), 1);
    assert!(value.get("jadwal").is_none(), "schedule must be flattened");
}

#[test]
fn f64v_and_format_money_render_money() {
    assert_eq!(f64v(dec("1046403.81")), 1_046_403.81);
    assert_eq!(format_money(Decimal::ZERO), "0");
    assert_eq!(format_money(Decimal::from(5)), "5");
    assert_eq!(format_money(Decimal::from(1_234_568)), "1234568");
    assert_eq!(format_rate(dec("10")), "10.00");
    assert_eq!(format_rate(dec("9.5")), "9.50");
}

// ---------------------------------------------------------------------------
// Shared money parsing used by the simulation form adapter
// ---------------------------------------------------------------------------

#[test]
fn money_parse_rupiah_strips_legacy_formatting() {
    assert_eq!(
        parse_rupiah("Rp 550,000,000").expect("formatted rupiah"),
        Decimal::from(550_000_000)
    );
    assert_eq!(
        parse_rupiah("Rp 1.234.567").expect("dotted rupiah"),
        Decimal::from(1_234_567)
    );
    assert!(parse_rupiah("-").is_err());
    assert!(parse_rupiah("").is_err());
    assert!(parse_rupiah("tidak ada angka").is_err());
}

#[test]
fn money_parse_rupiah_enforces_max_money() {
    assert_eq!(
        parse_rupiah("9999999999999999").expect("MAX_MONEY is accepted"),
        Decimal::from(9_999_999_999_999_999_i64)
    );
    assert!(parse_rupiah("10000000000000000").is_err());
}

#[test]
fn money_parse_percent_rounds_and_rejects_negative() {
    assert_eq!(parse_percent("10").expect("percent"), Decimal::from(10));
    assert_eq!(parse_percent("0").expect("zero percent"), Decimal::ZERO);
    assert_eq!(
        parse_percent("10.123456").expect("rounded percent"),
        dec("10.1235")
    );
    assert!(parse_percent("-1").is_err());
    assert!(parse_percent("abc").is_err());
}

#[test]
fn money_round_rp_rounds_to_nearest_hundred() {
    assert_eq!(round_rp(dec("149")), Decimal::from(100));
    assert_eq!(round_rp(dec("240")), Decimal::from(200));
    assert_eq!(round_rp(dec("260")), Decimal::from(300));
    assert_eq!(round_rp(dec("-260")), Decimal::from(-300));
}
